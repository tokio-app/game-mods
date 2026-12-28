//! Ball rains and bursts, and cleaning balls into the pits, all spread over frames.

use super::{busy, jumpscare, not_now, Done};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ptr::null_mut;
use tokio_mod_core::log;
use tokio_mod_core::notice::{self, Left, COUNTER};
use tokio_mod_core::protocol::Reply;
use tokio_mod_core::runtime::{arg, array_items, class, field, method, unbox, unbox_bool, Class, Method, Obj, Pin};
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
// How fast a rain falls: about 360 balls move at a time then, however many lie there
const PER_SECOND: f32 = 200.0;
// The most still to fall, about 17 minutes of rain: one of 1.8 million fell for the rest of a stream. The events that
// don't fit wait their turn in Tokio, where a pause drops them. Tokio's MOD_ACTIONS has this as the rains' max
const LONGEST: i32 = 200_000;
// The most of a burst, which falls at once (its max in Tokio)
const BURST: i32 = 1_000;

// A rain in view falls up to this far from its middle, each ball where they lie lowest of so many spots, and for each
// metre nearer to the middle this much higher: frozen balls don't roll apart, and would bury the player under a hill
const WIDE: f32 = 8.0;
const SPOTS: usize = 4;
const SLOPE: f32 = 0.05;
// With less room than this between the ones that lie there and the ceiling, or the player's eyes, no more fall: buried in
// frozen balls, nobody sees where to go. The rest waits until there's room, or the player goes somewhere else
const ROOM: f32 = 0.5;

// A ball that stays this near a place for this many seconds came to rest there. One in the air can't: at the top of a
// bounce it still moves 5 cm in that time. More, and the next ones knock it away first, so far more of them move at once
const STILL: f32 = 0.01;
const REST: f32 = 0.2;
// How far a ball goes until what lay on it doesn't any more. In a pile, balls are pressed into each other by up to 3 cm,
// and one that thaws moves out of that
const LEFT: f32 = 0.05;
// How far the player goes until the balls in their way thaw again, and how far around them that is
const STEP: f32 = 0.1;
const REACH: f32 = 0.9;
// This far under the player, a ball fell out of the map, where nobody can pick it up
const LOST: f32 = 50.0;
// In how many frames each frozen one is looked at once, for whether it was picked up or moved
const ROUND: usize = 10;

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

// Where a ball is, since when, and how many looks found it there since
#[derive(Default)]
struct Spot {
    at: Vec3,
    since: f32,
    looks: u32,
    // Where others may lie on it: a place it was still at
    lay: Option<Vec3>,
}

// A ball of viewers'
struct Mine {
    ball: Pin,
    // Its body, compared only: a ball that's picked up loses it, and gets another when the game uses it again
    body: usize,
}

impl Mine {
    fn new(ball: Obj) -> Result<Mine, String> {
        Ok(Mine { ball: Pin::new(ball), body: body(ball)? as usize })
    }

    /// Its body, or none once the ball was picked up or went into a pit.
    fn body(&self) -> Result<Option<Obj>, String> {
        let body = body(self.ball.get())?;
        Ok((body as usize == self.body && unity::alive(body)).then_some(body))
    }
}

// One that moves, or did a moment ago
struct Loose {
    mine: Mine,
    spot: Spot,
}

// One that came to rest, which the physics leaves out until something near it moves: awake, each takes 23 µs a frame, and
// one that lands on a pile wakes all of it
struct Frozen {
    mine: Mine,
    at: Vec3,
}

#[derive(PartialEq, Debug)]
enum Look {
    Moves,
    // What lay on it there doesn't any more
    Left(Vec3),
    Rests,
}

impl Spot {
    fn look(&mut self, at: Vec3, now: f32) -> Look {
        let far = |from: Vec3, by: f32| at.sub(from).sqr_len() > by * by;
        if far(self.at, STILL) {
            (self.at, self.since, self.looks) = (at, now, 0);
        } else {
            self.looks += 1;
            self.lay.get_or_insert(at);
        }
        if let Some(lay) = self.lay.take_if(|lay| far(*lay, LEFT)) {
            return Look::Left(lay);
        }
        // Two looks alone may be as far from the top of a bounce, before it and after it
        if self.looks >= 2 && now - self.since >= REST {
            Look::Rests
        } else {
            Look::Moves
        }
    }
}

/// Whether a ball may have lain on one that's gone: it touched that one, from above.
fn lay_on(ball: Vec3, gone: Vec3, width: f32) -> bool {
    let d = ball.sub(gone);
    d.y > 0.2 * width && d.sqr_len() < (1.15 * width) * (1.15 * width)
}

/// Whether the player walks into a ball with the next steps. `eye` is where they look from.
fn in_the_way(ball: Vec3, eye: Vec3) -> bool {
    let d = ball.sub(eye);
    d.x * d.x + d.z * d.z < REACH * REACH && d.y > -2.2 && d.y < 0.5
}

#[derive(Default)]
struct Balls {
    waiting: VecDeque<Batch>,
    // The part of a ball due by the last frame of a rain, and when that was in game time
    due: f32,
    last: f32,
    // The ones that fell and weren't picked up, as many as fall (the user's call)
    loose: Vec<Loose>,
    frozen: Vec<Frozen>,
    // The next frozen one to look at
    next: usize,
    // Where the player looked from when the balls in their way last thawed
    eye: Vec3,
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

    /// One of the first ones waiting fell.
    fn fell(&mut self) {
        if let Some(batch) = self.waiting.front_mut() {
            batch.left -= 1;
            if batch.left == 0 {
                self.waiting.pop_front();
            }
        }
    }

    fn left(&self) -> i32 {
        self.waiting.iter().map(|b| b.left).sum()
    }

    fn lying(&self) -> usize {
        self.loose.len() + self.frozen.len()
    }

    fn idle(&self) -> bool {
        self.waiting.is_empty() && self.cleaning.is_empty() && self.lying() == 0
    }

    /// Lets go of all of them, for another shift.
    fn reset(&mut self, service: Obj) {
        self.loose.drain(..).for_each(|one| one.mine.ball.free());
        self.frozen.drain(..).for_each(|one| one.mine.ball.free());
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
    let amount = amount.min(if burst { BURST } else { LONGEST });
    (waiting == 0 || waiting + amount <= LONGEST).then_some(amount)
}

/// How many of viewers' balls the player still has to pick up, on one counter (the user's call), and how many are still to
/// be cleaned.
pub fn running() -> Vec<(&'static str, Left)> {
    BALLS.with_borrow(|balls| {
        let dirty = |around| balls.cleaning.iter().filter(|c| c.around == around).map(|c| c.left).sum();
        let left = balls.left() + balls.lying() as i32;
        let all = [(COUNTER, left), ("clean_balls", dirty(false)), ("clean_balls_around", dirty(true))];
        all.map(|(id, left)| (id, Left::Count(left.into()))).to_vec()
    })
}

/// Drops what's still to fall or to be cleaned.
pub fn stop() {
    BALLS.with_borrow_mut(|balls| {
        let dropped = balls.left();
        if dropped > 0 {
            log!("Stopped the rain, {dropped} balls short.");
        }
        balls.waiting.clear();
        balls.cleaning.clear();
    });
}

fn body(ball: Obj) -> Result<Obj, String> {
    Ok(field!("TwoPixels.Ball", "Ball", "_rigidbody")?.get(ball))
}

fn position(body: Obj) -> Result<Vec3, String> {
    unbox(method!("UnityEngine", "Rigidbody", "get_position", 0)?.call(body, &mut [])?)
}

fn set_frozen(body: Obj, mut frozen: bool) -> Result<(), String> {
    method!("UnityEngine", "Rigidbody", "set_isKinematic", 1)?.call(body, &mut [arg(&mut frozen)])?;
    Ok(())
}

// Where a tool or a robot moves balls right now (BallService.ToolZone)
#[repr(C)]
#[derive(Clone, Copy)]
struct Zone {
    center: Vec3,
    sqr_radius: f32,
    until: f32,
}

/// The game wakes its own resting balls there: the broom pushes them and the vacuums pull them.
fn tool_zones(service: Obj) -> Result<Vec<Zone>, String> {
    let list: Obj = field!("TwoPixels.Ball", "BallService", "_liveToolZones")?.get(service);
    if list.is_null() {
        return Ok(Vec::new());
    }
    let class = Class::of(list);
    let items: Obj = class.field("_items")?.get(list);
    let size: i32 = class.field("_size")?.get(list);
    Ok((0..size as usize).map(|i| unsafe { *array_items::<Zone>(items).add(i) }).collect())
}

/// Freezes the balls that came to rest, and thaws the ones that lay on a ball that's gone, are in the player's way or where
/// a tool works. Forgets those that were picked up or went into a pit.
fn settle(service: Obj, eye: Option<Vec3>) -> Result<(), String> {
    let now = unity::time()?;
    let width = 2.0 * field!("TwoPixels.Ball", "BallService", "_ballRadius")?.get::<f32>(service);
    // Skipped if a game update took them away
    let zones = tool_zones(service).unwrap_or_default();
    let worked_on = |at: Vec3| zones.iter().any(|zone| at.sub(zone.center).sqr_len() < zone.sqr_radius);
    BALLS.with_borrow_mut(|balls| {
        // The places others may have lain on
        let mut gone = Vec::new();
        let mut i = 0;
        while let Some(one) = balls.loose.get_mut(i) {
            let Some(body) = one.mine.body()? else {
                let one = balls.loose.swap_remove(i);
                gone.extend(one.spot.lay);
                one.mine.ball.free();
                continue;
            };
            let at = position(body)?;
            if eye.is_some_and(|eye| at.y < eye.y - LOST) {
                // It has no body then, so the next look forgets it
                let despawn = method!("TwoPixels.Ball", "BallService", "DespawnLooseBall", 1)?;
                despawn.call(service, &mut [one.mine.ball.get()])?;
                i += 1;
                continue;
            }
            match one.spot.look(at, now) {
                Look::Moves => i += 1,
                Look::Left(at) => {
                    gone.push(at);
                    i += 1;
                }
                Look::Rests if worked_on(at) => i += 1,
                Look::Rests => {
                    set_frozen(body, true)?;
                    let Loose { mine, spot } = balls.loose.swap_remove(i);
                    balls.frozen.push(Frozen { mine, at: spot.at });
                }
            }
        }
        for _ in 0..balls.frozen.len().div_ceil(ROUND) {
            if balls.next >= balls.frozen.len() {
                balls.next = 0;
            }
            let Some(one) = balls.frozen.get(balls.next) else { break };
            let body = one.mine.body()?;
            let moved = match body {
                Some(body) => position(body)?.sub(one.at).sqr_len() > STILL * STILL,
                None => true,
            };
            if !moved {
                balls.next += 1;
                continue;
            }
            let Frozen { mine, at } = balls.frozen.swap_remove(balls.next);
            gone.push(at);
            match body {
                // By the game, like out of a pit that's full, which takes it to move by itself
                Some(body) => {
                    set_frozen(body, false)?;
                    balls.loose.push(Loose { mine, spot: Spot::default() });
                }
                None => mine.ball.free(),
            }
        }

        let eye = eye.filter(|eye| eye.sub(balls.eye).sqr_len() > STEP * STEP);
        balls.eye = eye.unwrap_or(balls.eye);
        let thaws = |at: Vec3| {
            eye.is_some_and(|eye| in_the_way(at, eye))
                || gone.iter().any(|gone| lay_on(at, *gone, width))
                || worked_on(at)
        };
        let mut i = 0;
        while let Some(at) = balls.frozen.get(i).map(|one| one.at) {
            if !thaws(at) {
                i += 1;
                continue;
            }
            if let Some(body) = balls.frozen[i].mine.body()? {
                set_frozen(body, false)?;
            }
            let mine = balls.frozen.swap_remove(i).mine;
            balls.loose.push(Loose { mine, spot: Spot { at, since: now, looks: 0, lay: Some(at) } });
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
    let eye = unity::camera_transform()?;
    if BALLS.with_borrow(|balls| !balls.waiting.is_empty() || !balls.cleaning.is_empty()) {
        if dying() {
            stop();
        } else if let Some(eye) = eye {
            drop_and_clean(service, unity::position(eye)?, unity::forward(eye)?);
        }
    }
    settle(service, eye.map(unity::position).transpose()?)
}

/// Dropping the rest logs each failure once, instead of failing again every frame.
fn drop_and_clean(service: Obj, eye: Vec3, forward: Vec3) {
    if let Err(e) = drop_some(service, eye, forward) {
        log!("Balls stopped: {e}");
        stop();
    }
    if let Err(e) = clean_some(service, eye) {
        log!("Cleaning stopped: {e}");
        BALLS.with_borrow_mut(|balls| balls.cleaning.clear());
    }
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
            // No room there now: the rest waits
            let Some(ball) = spawn(service, eye, forward, rain)? else { return Ok(()) };
            keep(ball)?;
            BALLS.with_borrow_mut(|balls| balls.fell());
        }
        budget -= count;
    }
    Ok(())
}

/// One more ball of ours.
fn keep(ball: Obj) -> Result<(), String> {
    if !unity::alive(ball) {
        return Ok(());
    }
    // The game draws its own balls together and most of them without a shadow. Each of these would cast one: it costs
    // more than the ball does, and the light on the whole pile flickers while one falls
    let renderer = method!("TwoPixels.Ball", "Ball", "get_MeshRenderer", 0)?.call(ball, &mut [])?;
    let mut off = 0i32;
    method!("UnityEngine", "Renderer", "set_shadowCastingMode", 1)?.call(renderer, &mut [arg(&mut off)])?;
    let one = Loose { mine: Mine::new(ball)?, spot: Spot::default() };
    BALLS.with_borrow_mut(|balls| balls.loose.push(one));
    Ok(())
}

/// None while there's no room for it.
fn spawn(service: Obj, eye: Vec3, forward: Vec3, rain: &Rain) -> Result<Option<Obj>, String> {
    let mut velocity = Vec3::default();
    let spot = match rain.place {
        Place::Burst => {
            // From chest height, outward and up, each from a slightly different spot so they don't collide at once
            let yaw = unity::range(0.0, 360.0).to_radians();
            let outward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            velocity = outward.scale(unity::range(4.0, 8.0)).add(UP.scale(unity::range(2.0, 5.0)));
            Some(eye.add(forward.flat().scale(0.8)).add(UP.scale(-0.4)).add(unity::inside_unit_sphere().scale(0.3)))
        }
        Place::InView => lowest(eye, eye.add(forward.flat().scale(2.5)))?,
        Place::Around => anywhere(eye)?,
    };
    let Some(mut position) = spot else { return Ok(None) };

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
    .map(Some)
}

/// Where a ball of a rain in view falls from: where they lie lowest of a few spots around the rain's middle, in the
/// player's room.
fn lowest(eye: Vec3, middle: Vec3) -> Result<Option<Vec3>, String> {
    let mut best: Option<(Vec3, f32)> = None;
    for _ in 0..SPOTS {
        let (far, yaw) = (unity::range(0.0, WIDE), unity::range(0.0, 360.0).to_radians());
        let mut point = middle.add(Vec3::new(yaw.sin(), 0.0, yaw.cos()).scale(far));
        // Past a wall, it's pulled back to the player's side
        if let Some(wall) = unity::linecast(eye, point)? {
            point = wall.sub(point.sub(eye).normalized().scale(0.4));
        }
        let Some((from, high)) = drop_from(point)?.filter(|(_, high)| eye.y - high >= ROOM) else { continue };
        let high = high + SLOPE * point.sub(middle).sqr_len().sqrt();
        if best.is_none_or(|(_, lowest)| high < lowest) {
            best = Some((from, high));
        }
    }
    Ok(best.map(|(from, _)| from))
}

/// Where a ball of a rain all around falls from: the first of a few spots with room for it.
fn anywhere(eye: Vec3) -> Result<Option<Vec3>, String> {
    for _ in 0..SPOTS {
        let (x, z) = unity::inside_unit_circle();
        if let Some((from, _)) = drop_from(eye.add(Vec3::new(x * 25.0, 0.0, z * 25.0)))? {
            return Ok(Some(from));
        }
    }
    Ok(None)
}

/// Just under the ceiling over a point, so the ball falls in the room instead of onto its roof, and how high it lands.
/// None when there's no room between them, or nothing to land on: out of the map, it would fall for good.
fn drop_from(point: Vec3) -> Result<Option<(Vec3, f32)>, String> {
    let top = match unity::raycast(point, UP, 6.0)? {
        Some(ceiling) => ceiling.y - 0.3,
        None => point.y + 2.5,
    };
    let from = Vec3::new(point.x, top.max(point.y + 0.3), point.z);
    let lands = unity::raycast_solid(from, UP.scale(-1.0), 20.0)?.filter(|on| from.y - on.y >= ROOM);
    Ok(lands.map(|on| (from, on.y)))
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
    let class = Class::of(list);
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
        assert_eq!(taken(0, 1_800_000, true), Some(BURST));
        // The next ones join while they fit, and wait in Tokio when they don't
        assert_eq!(taken(LONGEST - 50, 50, false), Some(50));
        assert_eq!(taken(LONGEST - 49, 50, false), None);
        assert_eq!(taken(1, i32::MAX, false), None);
    }

    #[test]
    fn a_ball_rests_once_it_lies_still_and_not_at_the_top_of_a_bounce() {
        for fps in [5, 15, 60, 144] {
            let mut ball = Spot::default();
            let mut rests = |height: &dyn Fn(f32) -> f32, from: f32, to: f32| {
                let frames = (from * fps as f32) as i32 + 1..=(to * fps as f32) as i32;
                frames
                    .map(|n| n as f32 / fps as f32)
                    .find(|t| ball.look(Vec3::new(3.0, 1.0 + height(*t), 2.0), 100.0 + t) == Look::Rests)
            };
            // Half a second up and down, again and again: at the top it hardly moves for a moment
            let bounce = |t: f32| 4.9 * (t % 0.5) * (0.5 - t % 0.5);
            assert_eq!(rests(&bounce, 0.0, 10.0), None, "bouncing at {fps} fps");
            let rested = rests(&|_| 0.0, 10.0, 12.0).expect("it lies still");
            assert!((10.2..10.2 + 3.5 / fps as f32).contains(&rested), "rested at {rested} s at {fps} fps");
        }
    }

    #[test]
    fn a_ball_that_lay_somewhere_tells_when_it_leaves() {
        let at = |x: f32| Vec3::new(1.0 + x, 0.1, 1.0);
        let mut ball = Spot::default();
        // Passing through isn't lying there
        assert_eq!(ball.look(at(0.0), 5.0), Look::Moves);
        assert_eq!(ball.look(at(0.1), 5.05), Look::Moves);
        assert_eq!(ball.look(at(0.0), 5.1), Look::Moves);
        assert_eq!(ball.look(at(0.0), 5.15), Look::Moves);
        // Neither is a nudge leaving, and two of them are
        assert_eq!(ball.look(at(0.03), 5.2), Look::Moves);
        assert_eq!(ball.look(at(0.06), 5.25), Look::Left(at(0.0)));
        assert_eq!(ball.look(at(0.2), 5.3), Look::Moves);
        // One that just thawed tells right away, and doesn't rest at once
        let mut thawed = Spot { at: at(0.0), since: 7.0, looks: 0, lay: Some(at(0.0)) };
        assert_eq!(thawed.look(at(0.0), 7.05), Look::Moves);
        assert_eq!(thawed.look(at(0.06), 7.1), Look::Left(at(0.0)));
        assert_eq!(thawed.look(at(0.2), 7.15), Look::Moves);
    }

    #[test]
    fn only_what_lay_on_a_ball_moves_when_it_goes() {
        let gone = Vec3::new(2.0, 0.3, 2.0);
        let at = |x: f32, y: f32| lay_on(gone.add(Vec3::new(x, y, 0.0)), gone, 0.2);
        assert!(at(0.0, 0.2) && at(0.1, 0.17) && at(0.18, 0.08), "on top and leaning on it");
        assert!(!at(0.2, 0.0) && !at(0.0, -0.2) && !at(0.1, -0.17), "beside it and under it");
        assert!(!at(0.0, 0.4) && !at(0.4, 0.1), "the ones that didn't touch it");
    }

    #[test]
    fn the_player_walks_into_balls_from_their_feet_to_their_head() {
        let eye = Vec3::new(5.0, 1.7, 5.0);
        let at = |x: f32, y: f32| in_the_way(Vec3::new(5.0 + x, y, 5.0), eye);
        assert!(at(0.0, 0.1) && at(0.8, 0.1) && at(0.5, 1.9));
        assert!(!at(1.0, 0.1) && !at(0.0, 3.0) && !at(0.0, -3.0), "too far, a floor above, a floor below");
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
