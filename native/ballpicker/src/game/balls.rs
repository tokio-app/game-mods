//! The ball rain. The game throws a saved field away when its number of balls isn't the one it ships
//! with, so a rain never adds to the list. It moves real balls: resting ones from the last yards fall
//! around the player, to be collected and paid like any other. When those run out, it makes new balls
//! in the places of collected ones.

use super::{player, playing, Done};
use std::cell::RefCell;
use tokio_mod_core::protocol::{busy, not_now};
use tokio_mod_core::runtime::{arg, array_items, array_len, field, method, unbox_bool, Obj, Pin};
use tokio_mod_core::unity::{self, Vec3};
use tokio_mod_core::{log, notice};

const PER_FRAME: usize = 40;
/// The balls picked from one read of the field, which stalls the GPU for a moment. Few enough that
/// they're all moved in about a second: a ball collected in between would come back.
const PER_READ: usize = 2000;
/// Metres: how far around the player they fall, from how high, and how close a ball is left alone.
const RADIUS: f32 = 5.0;
const HEIGHT: (f32, f32) = (6.0, 10.0);
const KEEP_NEAR: f32 = 30.0;
/// The field inside its fences, from where the balls of a new save lie (x ±48.8, z up to 149).
const HALF_WIDTH: f32 = 48.0;
const END_Z: f32 = 148.0;

// BallState.Packed: phase (2 bits), surface (4), yard (4), type (4)
const PHASE: u32 = 0b11;
const DEAD: u32 = 0; // collected
const ACTIVE: u32 = 1;
const SLEEPING: u32 = 2;
const SURFACE: u32 = 0xF << 2; // 0 is the open field, 1 a sand pile
const YARD_SHIFT: u32 = 6;
const YARD: u32 = 0xF << YARD_SHIFT;
const TYPE: u32 = 0xF << 10; // 0 is a plain ball

/// The game's BallState.
#[repr(C)]
#[derive(Clone, Copy)]
struct Ball {
    position: Vec3,
    velocity: Vec3,
    packed: u32,
    sleep_timer: f32,
}

#[derive(Default)]
struct Rain {
    sim: usize,
    left: usize,
    /// The last read of the field, and which of its balls fall next.
    field: Option<Pin>,
    picks: Vec<usize>,
    /// The balls that fell already, by index: without it a rain bigger than the field drops the same
    /// ones again once they rest far enough away, and never runs out.
    fallen: Vec<bool>,
}

impl Rain {
    fn forget_picks(&mut self) {
        self.picks.clear();
        if let Some(field) = self.field.take() {
            field.free();
        }
    }

    fn stop(&mut self) {
        self.left = 0;
        self.fallen.clear();
        self.forget_picks();
    }
}

thread_local! {
    static RAIN: RefCell<Rain> = RefCell::default();
}

/// Up to `want` balls to drop: plain ones at rest in the open field, the last yard's first and from the
/// top of its heaps, then collected ones to bring back.
fn pick(balls: &[Ball], fallen: &[bool], player: Vec3, want: usize) -> Vec<usize> {
    let mut found: Vec<usize> = (0..balls.len())
        .filter(|&i| {
            let ball = &balls[i];
            !fallen[i]
                && ball.packed & (PHASE | SURFACE | TYPE) == SLEEPING
                && ball.position.sub(player).sqr_len() > KEEP_NEAR * KEEP_NEAR
        })
        .collect();
    let order = |&a: &usize, &b: &usize| {
        let (a, b) = (&balls[a], &balls[b]);
        (b.packed & YARD).cmp(&(a.packed & YARD)).then(b.position.y.total_cmp(&a.position.y))
    };
    if found.len() > want {
        found.select_nth_unstable_by(want, order);
        found.truncate(want);
    }
    let collected = (0..balls.len()).filter(|&i| !fallen[i] && balls[i].packed & PHASE == DEAD);
    let missing = want - found.len();
    found.extend(collected.take(missing));
    found
}

/// The yard a ball at `z` counts for (the game's ZoneMath.SliceIndex).
fn yard(z: f32, origin: f32, length: f32, count: i32) -> u32 {
    if length <= 0.0 || count <= 1 {
        return 0;
    }
    (((z - origin) / length).floor() as i32).clamp(0, count.min(16) - 1) as u32
}

fn sim_of(session: Obj) -> Result<Obj, tokio_mod_core::protocol::Reply> {
    let sim: Obj = field!("GolfYard.Gameplay", "GameSession", "sim")?.get(session);
    if unity::alive(sim) && unbox_bool(method!("GolfYard.Sim", "BallSimSystem", "get_Ready", 0)?.call(sim, &mut [])?)? {
        Ok(sim)
    } else {
        Err(busy("The balls aren't loaded yet."))
    }
}

fn read_field(rain: &mut Rain, sim: Obj, player: Vec3) -> Result<(), String> {
    rain.forget_picks();
    let read = method!("GolfYard.Sim", "BallSimSystem", "ReadbackAllSync", 0)?.call(sim, &mut [])?;
    let balls = unsafe { std::slice::from_raw_parts(array_items::<Ball>(read), array_len(read)) };
    rain.fallen.resize(balls.len(), false);
    rain.picks = pick(balls, &rain.fallen, player, PER_READ.min(rain.left));
    rain.field = Some(Pin::new(read));
    Ok(())
}

pub fn rain(session: Obj, amount: i32) -> Done {
    let sim = sim_of(session)?;
    let at = unity::position(unity::transform(player(session)?)?)?;
    RAIN.with_borrow_mut(|rain| {
        if rain.sim != sim as usize {
            rain.stop();
            rain.sim = sim as usize;
        }
        let idle = rain.left == 0;
        rain.left += amount.max(0) as usize;
        if idle {
            if let Err(e) = read_field(rain, sim, at) {
                rain.stop();
                return Err(e.into());
            }
            if rain.picks.is_empty() {
                rain.stop();
                return Err(not_now("The field has no more balls to drop."));
            }
        }
        notice::taken("rain_balls", amount.into());
        Ok(())
    })
}

/// How many are still to fall.
pub fn left() -> i64 {
    RAIN.with_borrow(|rain| rain.left as i64)
}

/// The rest of a rain stays where it is.
pub fn stop() {
    RAIN.with_borrow_mut(|rain| {
        if rain.left > 0 {
            log!("Stopped the ball rain, {} balls short.", rain.left);
            rain.stop();
        }
    });
}

pub fn tick() -> Result<(), String> {
    if RAIN.with_borrow(|rain| rain.left == 0) {
        return Ok(());
    }
    // Held through a pause, a load or the main menu, and read again after: the field may have changed
    let ready = playing().and_then(|session| Ok((sim_of(session)?, player(session)?)));
    RAIN.with_borrow_mut(|rain| {
        let Ok((sim, player)) = ready else {
            rain.forget_picks();
            return Ok(());
        };
        if rain.sim != sim as usize {
            log!("Dropped {} balls still to fall: another game was loaded.", rain.left);
            rain.stop();
            return Ok(());
        }
        let dropped = unity::transform(player).and_then(unity::position).and_then(|at| drop_some(rain, sim, at));
        if let Err(e) = &dropped {
            log!("The ball rain stopped, {} balls dropped: {e}", rain.left);
            rain.stop();
        }
        Ok(())
    })
}

fn drop_some(rain: &mut Rain, sim: Obj, player: Vec3) -> Result<(), String> {
    if rain.picks.is_empty() {
        read_field(rain, sim, player)?;
        if rain.picks.is_empty() {
            log!("The field ran out of balls to drop, {} short.", rain.left);
            rain.stop();
            return Ok(());
        }
    }
    let core: Obj = field!("GolfYard.Sim", "BallSimSystem", "_core")?.get(sim);
    let buffer = method!("GolfYard.Sim", "BallSimCore", "get_Balls", 0)?.call(core, &mut [])?;
    let zones = method!("GolfYard.Sim", "BallSimSystem", "get_Zones", 0)?.call(sim, &mut [])?;
    if buffer.is_null() || !unity::alive(zones) {
        return Err("The ball field is gone".into());
    }
    let origin: f32 = field!("GolfYard.Gameplay", "ZoneDef", "originZ")?.get(zones);
    let length: f32 = field!("GolfYard.Gameplay", "ZoneDef", "sliceLengthMeters")?.get(zones);
    let count: i32 = field!("GolfYard.Gameplay", "ZoneDef", "sliceCount")?.get(zones);
    let set_data = method!("UnityEngine", "GraphicsBuffer", "SetData", 4, "Array", "Int32", "Int32", "Int32")?;

    let field = rain.field.as_ref().ok_or("No read of the field")?.get();
    for _ in 0..PER_FRAME {
        let Some(index) = rain.picks.pop() else { break };
        let (x, z) = unity::inside_unit_circle();
        let position = Vec3::new(
            (player.x + x * RADIUS).clamp(-HALF_WIDTH, HALF_WIDTH),
            player.y + unity::range(HEIGHT.0, HEIGHT.1),
            (player.z + z * RADIUS).clamp(origin + 1.0, END_Z),
        );
        // Its own slot in the array read, so the game's upload takes it from there; `pick` kept the
        // index inside the array
        unsafe {
            array_items::<Ball>(field).add(index).write(Ball {
                position,
                velocity: Vec3::default(),
                packed: ACTIVE | yard(position.z, origin, length, count) << YARD_SHIFT,
                sleep_timer: 0.0,
            });
        }
        let (mut from, mut to, mut one) = (index as i32, index as i32, 1i32);
        set_data.call(buffer, &mut [field as *mut _, arg(&mut from), arg(&mut to), arg(&mut one)])?;
        rain.fallen[index] = true;
        rain.left -= 1;
    }
    // The sim skips its steps while every ball rests, and this is how the game's own uploads wake it
    let mut steps = 1i32;
    method!("GolfYard.Sim", "BallSimCore", "ForceGateOpen", 1)?.call(core, &mut [arg(&mut steps)])?;
    if rain.left == 0 {
        rain.stop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(packed: u32, y: f32, z: f32) -> Ball {
        Ball { position: Vec3::new(0.0, y, z), velocity: Vec3::default(), packed, sleep_timer: 0.0 }
    }

    #[test]
    fn picks_plain_resting_balls_from_the_last_yard_first() {
        let in_yard = |yard: u32| SLEEPING | yard << YARD_SHIFT;
        let balls = [
            ball(in_yard(4), 0.0, 100.0),
            ball(in_yard(5), 0.1, 130.0),
            ball(in_yard(5), 0.9, 131.0),
            ball(ACTIVE | 5 << YARD_SHIFT, 1.0, 132.0),
            ball(5 << YARD_SHIFT, 1.0, 132.0),      // collected
            ball(in_yard(5) | 1 << 2, 1.0, 133.0),  // in a sand pile
            ball(in_yard(5) | 1 << 10, 1.0, 134.0), // golden
            ball(in_yard(5), 1.0, 5.0),             // near the player
        ];
        let mut fallen = [false; 8];
        assert_eq!(pick(&balls, &fallen, Vec3::default(), 1), [2]);
        let mut two = pick(&balls, &fallen, Vec3::default(), 2);
        two.sort();
        assert_eq!(two, [1, 2]);
        // The field gives its three, then the collected one comes back
        let all = pick(&balls, &fallen, Vec3::default(), 10);
        assert_eq!((all.len(), all.last()), (4, Some(&4)));
        fallen[2] = true;
        assert_eq!(pick(&balls, &fallen, Vec3::default(), 1), [1]);
    }

    #[test]
    fn a_ball_counts_for_the_yard_it_falls_in() {
        assert_eq!(yard(-134.0, -135.0, 50.0, 6), 0);
        assert_eq!(yard(-84.0, -135.0, 50.0, 6), 1);
        assert_eq!(yard(-200.0, -135.0, 50.0, 6), 0);
        assert_eq!(yard(900.0, -135.0, 50.0, 6), 5);
    }

    #[test]
    fn a_ball_is_the_games_32_bytes() {
        assert_eq!(std::mem::size_of::<Ball>(), 32);
    }
}
