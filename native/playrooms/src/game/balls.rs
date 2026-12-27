//! Ball rains and bursts, and cleaning balls into the pits, all spread over frames.

use super::{busy, jumpscare, not_now, Done};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ptr::null_mut;
use tokio_mod_core::log;
use tokio_mod_core::notice::{self, Left, COUNTER};
use tokio_mod_core::protocol::Reply;
use tokio_mod_core::runtime::{arg, class, field, method, unbox, unbox_bool, Method, Obj, Pin};
use tokio_mod_core::unity::{self, Vec3, UP};

#[derive(PartialEq)]
enum Kind {
    Plain,
    Golden,
    Rainbow,
}

// In view: around a spot in front of the player. Around: anywhere near. Burst: out from the player.
#[derive(PartialEq)]
enum Place {
    InView,
    Around,
    Burst,
}

/// What an action drops, and where.
pub struct Rain {
    pub id: &'static str,
    kind: Kind,
    place: Place,
}

pub const RAINS: &[Rain] = &[
    Rain { id: "rain_balls", kind: Kind::Plain, place: Place::InView },
    Rain { id: "rain_balls_around", kind: Kind::Plain, place: Place::Around },
    Rain { id: "rain_golden", kind: Kind::Golden, place: Place::InView },
    Rain { id: "rain_rainbow", kind: Kind::Rainbow, place: Place::InView },
    Rain { id: "ball_burst", kind: Kind::Plain, place: Place::Burst },
];

// More at once goes over the game's per-frame budget for new objects, and taking a ball away costs as much
const PER_FRAME: i32 = 50;
// How fast a rain falls. Twice as fast halves the frame rate: the balls wake the ones they land on
const PER_SECOND: f32 = 200.0;
// The most still to fall, about a minute's rain: one of 1.8 million fell for the rest of a stream. The events that don't
// fit wait their turn in Tokio, where a pause drops them. Tokio's MOD_ACTIONS has this as the rains' max
const LONGEST: i32 = 10_000;
// The most of viewers' balls lying around, and the most of a burst (its max in Tokio). Each stays an object of its own,
// where the game puts its own to sleep (its Twitch rain stops at 400). The oldest make room, and fall again later
const MOST: i32 = 1_000;
// How many of those are looked at on each frame, for whether the player picked them up: all of them within a second
const LOOKS: usize = 40;

struct Batch {
    rain: &'static Rain,
    left: i32,
}

// Balls to take into the pits: from where the player was, or from spots picked at random around them
struct Cleaning {
    left: i32,
    around: bool,
    spot: Option<Vec3>,
    // How many spots to try, this one included
    spots: i32,
}

#[derive(Default)]
struct Balls {
    waiting: VecDeque<Batch>,
    // The part of a ball due by the last frame of a rain, and when that was in game time
    due: f32,
    last: f32,
    // The ones lying around, the oldest first
    fallen: VecDeque<Pin>,
    // The next of them to look at
    next: usize,
    // How many made room for others: the player has all of them to pick up
    owed: i32,
    cleaning: VecDeque<Cleaning>,
    // The BallService all that is for, compared only: a new shift has another
    service: usize,
}

impl Balls {
    /// How many balls of a rain fall on this frame.
    fn due(&mut self, now: f32) -> i32 {
        // The first frame of a rain, or after a long one: nothing to catch up on
        self.due += PER_SECOND * (now - self.last).clamp(0.0, 0.1);
        self.last = now;
        let balls = self.due as i32;
        self.due -= balls as f32;
        balls
    }

    fn left(&self) -> i32 {
        self.waiting.iter().map(|b| b.left).sum()
    }

    fn idle(&self) -> bool {
        self.waiting.is_empty() && self.cleaning.is_empty() && self.fallen.is_empty() && self.owed == 0
    }

    /// Has the ones that made room fall again, a wave at a time: once the player picked up half of what may lie around.
    fn again(&mut self) {
        let lying = self.fallen.len() as i32;
        let left = self.owed.min(MOST - lying);
        if left > 0 && lying <= MOST / 2 && self.waiting.is_empty() {
            self.owed -= left;
            self.waiting.push_back(Batch { rain: &RAINS[0], left });
        }
    }

    /// Lets go of all of them, for another shift.
    fn reset(&mut self, service: Obj) {
        self.fallen.drain(..).for_each(Pin::free);
        *self = Balls { service: service as usize, ..Balls::default() };
    }
}

thread_local! {
    static BALLS: RefCell<Balls> = RefCell::default();
}

/// The shift's BallService. Busy while the player dies, which ends what's under way.
fn ball_service() -> Result<Obj, Reply> {
    if dying() {
        return Err(busy("The player is dying."));
    }
    unity::service(class!("TwoPixels.Ball", "BallService"))
}

fn is_event_run() -> Result<bool, String> {
    unbox_bool(method!("TwoPixels.BackroomCleaner", "SeasonalEvent", "get_IsEventRun", 0)?.call(null_mut(), &mut [])?)
}

fn seasonal_rain() -> Result<Obj, String> {
    let rain = method!("TwoPixels.BackroomCleaner", "SeasonalBallRain", "get_Current", 0)?.call(null_mut(), &mut [])?;
    Ok(if unity::alive(rain) { rain } else { null_mut() })
}

/// Skipped if a game update took the check away.
fn dying() -> bool {
    let check = || -> Result<bool, String> {
        let enemies = unity::find_any(class!("TwoPixels.Enemy", "EnemyService")?)?;
        Ok(unity::alive(enemies) && jumpscare::dying(enemies)?)
    };
    check().unwrap_or(false)
}

/// The balls of this shift, with nothing left over from another.
fn of_shift<T>(service: Obj, change: impl FnOnce(&mut Balls) -> T) -> T {
    BALLS.with_borrow_mut(|balls| {
        if balls.service != service as usize {
            balls.reset(service);
        }
        change(balls)
    })
}

pub fn rain(rain: &'static Rain, amount: i32) -> Done {
    let service = ball_service()?;
    // Golden balls are the game's event's: their look and value come from its rain, only during a run of it
    if rain.kind == Kind::Golden && (!is_event_run()? || seasonal_rain()?.is_null()) {
        return Err(not_now("No golden balls outside the game's event"));
    }
    of_shift(service, |balls| {
        let burst = rain.place == Place::Burst;
        let left = taken(balls.left(), amount, burst).ok_or_else(|| busy("So many balls are still falling."))?;
        let batch = Batch { rain, left };
        // A burst doesn't wait for a rain to end
        if burst {
            balls.waiting.push_front(batch);
        } else {
            balls.waiting.push_back(batch);
        }
        Ok(())
    })
}

/// How many of an event's balls fall, with so many still waiting to. None while there's no room for them.
fn taken(waiting: i32, amount: i32, burst: bool) -> Option<i32> {
    // More of a burst than may lie around would be gone before it lands
    let amount = amount.min(if burst { MOST } else { LONGEST });
    (waiting == 0 || waiting + amount <= LONGEST).then_some(amount)
}

/// How many of viewers' balls the player still has to pick up, on one counter (the user's call), and how many are still to
/// be cleaned.
pub fn running() -> Vec<(&'static str, Left)> {
    BALLS.with_borrow(|balls| {
        let dirty = |around| balls.cleaning.iter().filter(|c| c.around == around).map(|c| c.left).sum();
        let left = balls.left() + balls.fallen.len() as i32 + balls.owed;
        let all = [(COUNTER, left), ("clean_balls", dirty(false)), ("clean_balls_around", dirty(true))];
        all.map(|(id, left)| (id, Left::Count(left.into()))).to_vec()
    })
}

/// Drops what's still to fall or to be cleaned.
pub fn stop() {
    BALLS.with_borrow_mut(|balls| {
        let dropped = balls.left() + std::mem::take(&mut balls.owed);
        if dropped > 0 {
            log!("Stopped the rain, {dropped} balls short.");
        }
        balls.waiting.clear();
        balls.cleaning.clear();
    });
}

/// Forgets the balls that were picked up or went into a pit, some on each frame.
fn forget_collected() -> Result<(), String> {
    let loose = method!("TwoPixels.Ball", "Ball", "get_IsLoose", 0)?;
    BALLS.with_borrow_mut(|balls| {
        for _ in 0..LOOKS.min(balls.fallen.len()) {
            if balls.next >= balls.fallen.len() {
                balls.next = 0;
            }
            let Some(ball) = balls.fallen.get(balls.next).map(Pin::get) else { break };
            if unity::alive(ball) && unbox_bool(loose.call(ball, &mut [])?)? {
                balls.next += 1;
            } else if let Some(gone) = balls.fallen.remove(balls.next) {
                gone.free();
            }
        }
        Ok(())
    })
}

// How long the hands wait at a time, renewed on every frame
const HOLD: f64 = 0.2;

/// Has the hands pick nothing up: they wait a moment after each ball, and this wait goes on.
pub fn hold(now: f64) -> Result<(), String> {
    let service = unity::find_any(class!("TwoPixels.Ball", "BallService")?)?;
    if unity::alive(service) {
        field!("TwoPixels.Ball", "BallService", "_nextCollectTime")?.set(service, (now + HOLD) as f32);
    }
    Ok(())
}

pub fn tick() -> Result<(), String> {
    if BALLS.with_borrow(Balls::idle) {
        return Ok(());
    }
    let service = unity::find_any(class!("TwoPixels.Ball", "BallService")?)?;
    // The shift ended, and its balls with it
    if !unity::alive(service) || BALLS.with_borrow(|balls| balls.service != service as usize) {
        BALLS.with_borrow_mut(|balls| balls.reset(service));
        return Ok(());
    }
    forget_collected()?;
    BALLS.with_borrow_mut(Balls::again);
    if BALLS.with_borrow(|balls| balls.waiting.is_empty() && balls.cleaning.is_empty() && balls.owed == 0) {
        return Ok(());
    }
    if dying() {
        stop();
        return Ok(());
    }
    let Some(eye) = unity::camera_transform()? else {
        return Ok(());
    };
    let (eye, forward) = (unity::position(eye)?, unity::forward(eye)?);
    // Dropping the rest logs each failure once, instead of failing again every frame
    if let Err(e) = drop_some(service, eye, forward) {
        log!("Balls stopped: {e}");
        stop();
    }
    if let Err(e) = clean_some(service, eye) {
        log!("Cleaning stopped: {e}");
        BALLS.with_borrow_mut(|balls| balls.cleaning.clear());
    }
    Ok(())
}

/// This frame's balls, of the first rains or burst waiting.
fn drop_some(service: Obj, eye: Vec3, forward: Vec3) -> Result<(), String> {
    let now = unity::time()?;
    let mut budget = BALLS.with_borrow_mut(|balls| match balls.waiting.front() {
        Some(batch) if batch.rain.place == Place::Burst => PER_FRAME,
        _ => balls.due(now),
    });
    while budget > 0 {
        let next = BALLS.with_borrow(|balls| balls.waiting.front().map(|b| (b.rain, b.left.min(budget))));
        let Some((rain, count)) = next else { break };
        for _ in 0..count {
            let ball = spawn(service, eye, forward, rain)?;
            keep(service, ball)?;
        }
        budget -= count;
        BALLS.with_borrow_mut(|balls| {
            let batch = balls.waiting.front_mut().unwrap();
            batch.left -= count;
            if batch.left == 0 {
                balls.waiting.pop_front();
            }
        });
    }
    Ok(())
}

/// One more ball of ours. The oldest goes when that's one too many.
fn keep(service: Obj, ball: Obj) -> Result<(), String> {
    if !unity::alive(ball) {
        return Ok(());
    }
    // The game draws its own balls together and most of them without a shadow. Each of these would cast one: it costs
    // more than the ball does, and the light on the whole pile flickers while one falls
    let renderer = method!("TwoPixels.Ball", "Ball", "get_MeshRenderer", 0)?.call(ball, &mut [])?;
    let mut off = 0i32;
    method!("UnityEngine", "Renderer", "set_shadowCastingMode", 1)?.call(renderer, &mut [arg(&mut off)])?;
    let oldest = BALLS.with_borrow_mut(|balls| {
        balls.fallen.push_back(Pin::new(ball));
        if balls.fallen.len() > MOST as usize {
            balls.fallen.pop_front()
        } else {
            None
        }
    });
    if let Some(pin) = oldest {
        let oldest = pin.get();
        pin.free();
        // Collected since, it's gone or one of the game's own again
        if unity::alive(oldest)
            && unbox_bool(method!("TwoPixels.Ball", "Ball", "get_IsLoose", 0)?.call(oldest, &mut [])?)?
        {
            method!("TwoPixels.Ball", "BallService", "DespawnLooseBall", 1)?.call(service, &mut [oldest])?;
            BALLS.with_borrow_mut(|balls| balls.owed += 1);
        }
    }
    Ok(())
}

fn spawn(service: Obj, eye: Vec3, forward: Vec3, rain: &Rain) -> Result<Obj, String> {
    let mut velocity = Vec3::default();
    let mut position = match rain.place {
        Place::Burst => {
            // From chest height, outward and up, each from a slightly different spot so they don't collide at once
            let yaw = unity::range(0.0, 360.0).to_radians();
            let outward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            velocity = outward.scale(unity::range(4.0, 8.0)).add(UP.scale(unity::range(2.0, 5.0)));
            eye.add(forward.flat().scale(0.8)).add(UP.scale(-0.4)).add(unity::inside_unit_sphere().scale(0.3))
        }
        Place::InView => drop_point(eye, eye.add(forward.flat().scale(2.5)), 2.5, true)?,
        Place::Around => drop_point(eye, eye, 25.0, false)?,
    };

    let loose = |position: &mut Vec3, velocity: &mut Vec3| -> Result<Obj, String> {
        let mut scale = 1.0f32;
        let m = method!("TwoPixels.Ball", "BallService", "SpawnLooseBall", 5)?;
        m.call(service, &mut [arg(position), arg(velocity), null_mut(), null_mut(), arg(&mut scale)])
    };
    match rain.kind {
        Kind::Golden => {
            // Gone since it was queued: the rest drop as plain balls rather than not at all
            let rain = seasonal_rain()?;
            if rain.is_null() {
                loose(&mut position, &mut velocity)
            } else {
                let m = method!("TwoPixels.BackroomCleaner", "SeasonalBallRain", "SpawnRainGold", 2)?;
                m.call(rain, &mut [arg(&mut position), arg(&mut velocity)])
            }
        }
        Kind::Rainbow => {
            let m = method!("TwoPixels.Ball", "BallService", "SpawnRainbowBall", 3)?;
            m.call(service, &mut [arg(&mut position), arg(&mut velocity), null_mut()])
        }
        Kind::Plain => loose(&mut position, &mut velocity),
    }
}

/// A point within `radius` of `center`, just under the ceiling there, so the ball falls in the room
/// instead of onto its roof. With `same_room`, a point past a wall is pulled back to the player's side.
fn drop_point(eye: Vec3, center: Vec3, radius: f32, same_room: bool) -> Result<Vec3, String> {
    let (ox, oz) = unity::inside_unit_circle();
    let mut point = Vec3::new(center.x + ox * radius, eye.y, center.z + oz * radius);
    if same_room {
        if let Some(wall) = unity::linecast(eye, point)? {
            point = wall.sub(point.sub(eye).normalized().scale(0.4));
        }
    }
    let top = match unity::raycast(point, UP, 6.0)? {
        Some(ceiling) => ceiling.y - 0.3,
        None => point.y + 2.5,
    };
    Ok(Vec3::new(point.x, top.max(point.y + 0.3), point.z))
}

pub fn clean(amount: i32, around: bool) -> Done {
    let spots = if around { 5 } else { 1 };
    of_shift(ball_service()?, |balls| balls.cleaning.push_back(Cleaning { left: amount, around, spot: None, spots }));
    notice::taken(if around { "clean_balls_around" } else { "clean_balls" }, amount.into());
    Ok(())
}

/// This frame's share of the first cleaning.
fn clean_some(service: Obj, player: Vec3) -> Result<(), String> {
    let Some((want, around, spot)) =
        BALLS.with_borrow(|balls| balls.cleaning.front().map(|c| (c.left.min(PER_FRAME), c.around, c.spot)))
    else {
        return Ok(());
    };
    let spot = spot.unwrap_or_else(|| match around {
        true => player.add(Vec3::new(unity::range(-150.0, 150.0), 0.0, unity::range(-150.0, 150.0))),
        false => player,
    });
    let taken = into_pits(service, spot, if around { 30.0 } else { 15.0 }, want)?;
    BALLS.with_borrow_mut(|balls| {
        let cleaning = balls.cleaning.front_mut().unwrap();
        cleaning.left -= taken;
        cleaning.spot = (taken > 0).then_some(spot);
        // None left there
        if taken == 0 {
            cleaning.spots -= 1;
        }
        if cleaning.left == 0 || cleaning.spots == 0 {
            balls.cleaning.pop_front();
        }
    });
    Ok(())
}

/// A new, empty list of the type a method's parameter `index` takes (a `List<BallSpot>`).
fn new_list(method: Method, index: u32) -> Result<Obj, String> {
    let class = method.param_class(index);
    let list = class.new_object();
    class.method(".ctor", 0, &[])?.call(list, &mut [])?;
    Ok(list)
}

/// A list's Count and its indexer, for reading it.
fn list_reader(list: Obj) -> Result<impl Fn(i32) -> Result<Obj, String>, String> {
    let class = tokio_mod_core::runtime::Class::of(list);
    let item = class.method("get_Item", 1, &[])?;
    let count: i32 = unbox(class.method("get_Count", 0, &[])?.call(list, &mut [])?)?;
    Ok(move |mut index: i32| {
        if index >= count {
            return Ok(null_mut());
        }
        item.call(list, &mut [arg(&mut index)])
    })
}

/// Takes up to `want` balls near `center` into the pits, counted for the player as the game's vents
/// count theirs. With every pit full they just go.
fn into_pits(service: Obj, mut center: Vec3, mut radius: f32, want: i32) -> Result<i32, String> {
    // Nullable<Bounds> without a value: all zeros
    let mut no_bounds = [0u64; 4];
    let all_full = || -> Result<bool, String> {
        unbox_bool(method!("TwoPixels.Ball", "BallService", "get_AllPitsFull", 0)?.call(service, &mut [])?)
    };
    let mut taken = 0;

    let nearest = method!("TwoPixels.Ball", "BallService", "GetNearestDormantSpots", 7)?;
    let spots = new_list(nearest, 3)?;
    let mut max = want;
    nearest.call(
        service,
        &mut [arg(&mut center), arg(&mut radius), arg(&mut max), spots, null_mut(), null_mut(), arg(&mut no_bounds)],
    )?;
    let spot_at = list_reader(spots)?;
    let mut i = 0;
    while taken < want {
        let spot = spot_at(i)?;
        if spot.is_null() {
            break;
        }
        i += 1;
        if !unbox_bool(method!("TwoPixels.Ball", "BallService", "CanTakeDormantSpot", 1)?.call(service, &mut [spot])?)?
        {
            continue;
        }
        let mut color: i32 = unbox(method!("TwoPixels.Ball", "BallSpot", "get_ColorIndex", 0)?.call(spot, &mut [])?)?;
        method!("TwoPixels.Ball", "BallService", "TakeDormantSpot", 1)?.call(service, &mut [spot])?;
        if !all_full()? {
            // BallDepositChannel.Vent
            let mut vent = 2i32;
            method!("TwoPixels.Ball", "BallService", "DeliverCountToPit", 2)?
                .call(service, &mut [arg(&mut vent), arg(&mut color)])?;
        }
        taken += 1;
    }

    if taken < want {
        let nearest = method!("TwoPixels.Ball", "BallService", "GetNearestLooseBalls", 7)?;
        let loose = new_list(nearest, 3)?;
        let mut max = want - taken;
        nearest.call(
            service,
            &mut [
                arg(&mut center),
                arg(&mut radius),
                arg(&mut max),
                loose,
                null_mut(),
                null_mut(),
                arg(&mut no_bounds),
            ],
        )?;
        let ball_at = list_reader(loose)?;
        let mut i = 0;
        while taken < want {
            let ball = ball_at(i)?;
            if ball.is_null() {
                break;
            }
            i += 1;
            let delivered = !all_full()?
                && unbox_bool(
                    method!("TwoPixels.Ball", "BallService", "DeliverBallToPit", 1)?.call(service, &mut [ball])?,
                )?;
            if !delivered {
                method!("TwoPixels.Ball", "BallService", "DespawnLooseBall", 1)?.call(service, &mut [ball])?;
            }
            taken += 1;
        }
    }
    Ok(taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_never_brings_more_balls_than_the_game_takes() {
        assert_eq!(taken(0, 50, false), Some(50));
        assert_eq!(taken(0, 1_800_000, false), Some(LONGEST));
        assert_eq!(taken(0, 1_800_000, true), Some(MOST));
        // The next ones join while they fit, and wait in Tokio when they don't
        assert_eq!(taken(LONGEST - 50, 50, false), Some(50));
        assert_eq!(taken(LONGEST - 49, 50, false), None);
        assert_eq!(taken(1, i32::MAX, false), None);
    }

    #[test]
    fn the_balls_that_made_room_fall_again_in_waves() {
        let mut balls = Balls { owed: 1_800, ..Balls::default() };
        balls.again();
        assert_eq!((balls.left(), balls.owed), (MOST, 800));
        // Only once those fell
        balls.again();
        assert_eq!((balls.left(), balls.owed), (MOST, 800));
        balls.waiting.clear();
        balls.again();
        assert_eq!((balls.left(), balls.owed), (800, 0));
        balls.waiting.clear();
        balls.again();
        assert!(balls.idle());
    }

    #[test]
    fn a_rain_falls_at_its_pace_at_any_frame_rate() {
        for fps in [15, 60, 144] {
            let mut balls = Balls { last: 100.0, ..Balls::default() };
            let fell: i32 = (1..=fps * 5).map(|frame| balls.due(100.0 + frame as f32 / fps as f32)).sum();
            assert!((fell - 1_000).abs() <= 2, "{fell} in 5 s at {fps} fps");
        }
    }
}
