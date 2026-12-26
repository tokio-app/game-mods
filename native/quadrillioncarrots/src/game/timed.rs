//! The effects that last some seconds, and the spin. One sent while it runs adds its seconds (a spin,
//! its turn). They run on game time, so a pause holds them, and go with the world they started in.

use super::bag::Bag;
use super::player::throw;
use super::tools::Tools;
use super::view::View;
use super::{unknown, Scene};
use std::cell::RefCell;
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, method, unbox, unbox_bool, Field, Obj};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity::{self, Vec3, UP};

/// A number of the player's, which the game may write anew whenever an upgrade or a setting changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stat {
    Walk,
    Crouch,
    Sprint,
    Jump,
    Gravity,
    /// How fast they get up to speed, and what stops them.
    Grip,
    Brakes,
    Friction,
    Look,
    /// How many carrots their bag holds.
    Room,
}

use Stat::*;

const STATS: [Stat; 10] = [Walk, Crouch, Sprint, Jump, Gravity, Grip, Brakes, Friction, Look, Room];

impl Stat {
    /// The field it's kept in. Never the movement library's own getters: gravity's hands back the number
    /// times a scale the game raises while the player falls, so what's read wouldn't be what was written.
    fn field(self) -> Result<Field, String> {
        match self {
            Walk => field!("ECM2", "Character", "_maxWalkSpeed"),
            Crouch => field!("ECM2", "Character", "_maxWalkSpeedCrouched"),
            Sprint => field!("QuadrillionCarrots", "PlayerCharacter", "SprintSpeed"),
            Jump => field!("QuadrillionCarrots", "PlayerCharacter", "JumpHeight"),
            Gravity => field!("ECM2", "Character", "_gravity"),
            Grip => field!("ECM2", "Character", "_maxAcceleration"),
            Brakes => field!("ECM2", "Character", "_brakingDecelerationWalking"),
            Friction => field!("ECM2", "Character", "_groundFriction"),
            Look => field!("QuadrillionCarrots", "PlayerCharacter", "LookSensitivity"),
            Room => Err("The bag keeps its size itself".into()),
        }
    }

    fn get(self, scene: &Scene) -> Result<f32, String> {
        match self {
            Room => Ok(Bag::of(scene)?.size()? as f32),
            Gravity => Ok(self.field()?.get::<Vec3>(scene.player).y),
            _ => Ok(self.field()?.get(scene.player)),
        }
    }

    fn set(self, scene: &Scene, value: f32) -> Result<(), String> {
        match self {
            Room => Bag::of(scene)?.resize(value as i32)?,
            Gravity => self.field()?.set(scene.player, UP.scale(value)),
            _ => self.field()?.set(scene.player, value),
        }
        Ok(())
    }

    /// What the effects make of the game's own number: a bag has room for one carrot at least.
    fn ours(self, own: f32, more: f32, factor: f32) -> f32 {
        if self == Room {
            ((own + more) * factor).round().max(1.0)
        } else {
            own * factor
        }
    }
}

pub struct Effect {
    pub id: &'static str,
    stats: &'static [(Stat, f32)],
}

const fn effect(id: &'static str, stats: &'static [(Stat, f32)]) -> Effect {
    Effect { id, stats }
}

pub const EFFECTS: &[Effect] = &[
    effect("fast_walk", &[(Walk, 2.5), (Crouch, 2.5), (Sprint, 2.5), (Grip, 2.5)]),
    effect("slow_walk", &[(Walk, 0.4), (Crouch, 0.4), (Sprint, 0.4)]),
    effect("reverse_controls", &[]),
    effect("reverse_look", &[(Look, -1.0)]),
    effect("freeze", &[]),
    effect("high_jump", &[(Jump, 5.0)]),
    // The game lowers a jump to match the gravity, so the jump goes up with it: high and slow
    effect("low_gravity", &[(Gravity, 0.2), (Jump, 3.0)]),
    effect("slippery", &[(Grip, 0.12), (Brakes, 0.03), (Friction, 0.03)]),
    effect("jumping", &[]),
    effect("upside_down", &[]),
    effect("tunnel_vision", &[]),
    effect("dizzy", &[]),
    effect("blackout", &[]),
    effect("earthquake", &[]),
    effect("bare_hands", &[]),
    effect("tool_jam", &[]),
    effect("big_bag", &[(Room, 5.0)]),
    effect("tiny_bag", &[(Room, 0.1)]),
];

/// The effects that are on.
#[derive(Clone, Copy, Default)]
pub struct On([bool; EFFECTS.len()]);

impl On {
    pub fn is(&self, id: &str) -> bool {
        EFFECTS.iter().zip(self.0).any(|(e, on)| on && e.id == id)
    }

    /// What they multiply a stat by, all together, or None when they leave it alone.
    fn factor(&self, stat: Stat) -> Option<f32> {
        let on = EFFECTS.iter().zip(self.0).filter(|(_, on)| *on);
        on.flat_map(|(e, _)| e.stats).filter(|(s, _)| *s == stat).map(|(_, factor)| *factor).reduce(|a, b| a * b)
    }
}

/// A stat while an effect changes it: what it is without us, and what we wrote.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Changed {
    own: f32,
    ours: f32,
}

/// The game's own number, from what's there now: anything but ours is one it worked out anew.
fn own(now: f32, changed: Option<Changed>) -> f32 {
    match changed {
        Some(c) if (now - c.ours).abs() <= c.ours.abs() * 1e-5 => c.own,
        _ => now,
    }
}

#[derive(Default)]
struct Effects {
    // The player they run on, compared only: another world has another
    player: usize,
    timers: [Timer; EFFECTS.len()],
    on: On,
    // Whether the player can't act: the effects on their input step aside
    blocked: bool,
    // Degrees still to turn
    spin: f32,
    // The room viewers added to the bag, or took from it
    more: f32,
    // Game time of the last tick, and the seconds since the one before
    last: f64,
    dt: f32,
    stats: [Option<Changed>; STATS.len()],
    tools: Tools,
    view: View,
}

impl Effects {
    /// Nothing on, and nothing left to put back.
    fn idle(&self) -> bool {
        self.spin <= 0.0
            && self.more == 0.0
            && !self.timers.iter().any(Timer::on)
            && self.stats.iter().all(Option::is_none)
            && self.tools.idle()
            && self.view.idle()
    }
}

thread_local! {
    static STATE: RefCell<Effects> = RefCell::default();
}

/// Whether an effect is on.
pub fn is_on(id: &str) -> bool {
    STATE.with_borrow(|state| state.on.is(id))
}

/// The effects that are on, and the seconds each has left.
pub fn running(now: f64) -> Vec<(&'static str, f64)> {
    STATE.with_borrow(|state| {
        EFFECTS.iter().zip(&state.timers).filter_map(|(effect, timer)| Some((effect.id, timer.left(now)?))).collect()
    })
}

/// Game time, with the effects of a world that's gone forgotten.
fn begin(scene: &Scene) -> Result<f64, String> {
    let now = f64::from(unity::time()?);
    STATE.with_borrow_mut(|state| {
        if state.player != scene.player as usize {
            *state = Effects { player: scene.player as usize, ..Effects::default() };
        }
        if state.idle() {
            state.last = now;
        }
    });
    Ok(now)
}

pub fn start(scene: &Scene, id: &str, seconds: i32) -> Done {
    let effect = EFFECTS.iter().position(|e| e.id == id).ok_or_else(|| unknown(id))?;
    let now = begin(scene)?;
    STATE.with_borrow_mut(|state| state.timers[effect].add(now, f64::from(seconds)));
    Ok(())
}

/// Room for so many more carrots in the player's bag, or fewer, until the save is loaded again.
pub fn room(scene: &Scene, more: i32) -> Done {
    begin(scene)?;
    let now = Room.get(scene)?;
    STATE.with_borrow_mut(|state| {
        let own = STATS.iter().zip(state.stats).find(|(stat, _)| **stat == Room).map_or(now, |(_, was)| own(now, was));
        // None taken that isn't there, or adding some later would do nothing
        state.more = (state.more + more as f32).max(1.0 - own);
    });
    Ok(())
}

// Degrees, and degrees per second
const TURN: f32 = 360.0;
const SPIN: f32 = 360.0;

pub fn spin(scene: &Scene) -> Done {
    begin(scene)?;
    STATE.with_borrow_mut(|state| state.spin += TURN);
    Ok(())
}

pub fn tick() -> Result<(), String> {
    if STATE.with_borrow(Effects::idle) {
        return Ok(());
    }
    let scene = match Scene::find()? {
        Some(scene) if STATE.with_borrow(|state| state.player == scene.player as usize) => scene,
        // The world is gone, and everything the effects changed with it
        _ => return STATE.take().view.end(),
    };
    let now = f64::from(unity::time()?);
    let blocked = scene.blocked()?;
    STATE.with_borrow_mut(|state| {
        state.dt = (now - state.last).max(0.0) as f32;
        state.last = now;
        for timer in &mut state.timers {
            timer.ended(now);
        }
        state.on = On(state.timers.map(|timer| timer.on()));
        state.blocked = blocked;
        // Each puts back what it changed, whatever becomes of the others
        let numbers = numbers(&scene, &state.on, state.more, &mut state.stats);
        let tools = state.tools.tick(&scene, &state.on);
        numbers.and(tools).and(state.view.tick(&state.on, now, state.dt, blocked))
    })
}

/// The camera's part, once the game has placed it.
pub fn late_tick() -> Result<(), String> {
    STATE.with_borrow_mut(|state| if state.view.idle() { Ok(()) } else { state.view.late() })
}

/// Writes the player's numbers as the effects have them, and `more` room in the bag.
fn numbers(scene: &Scene, on: &On, more: f32, changed: &mut [Option<Changed>; STATS.len()]) -> Result<(), String> {
    for (stat, changed) in STATS.into_iter().zip(changed) {
        let factor = on.factor(stat);
        let ours = factor.is_some() || (stat == Room && more != 0.0);
        if !ours && changed.is_none() {
            continue;
        }
        let now = stat.get(scene)?;
        let own = own(now, *changed);
        let value = if ours { stat.ours(own, more, factor.unwrap_or(1.0)) } else { own };
        if value != now {
            stat.set(scene, value)?;
        }
        *changed = ours.then_some(Changed { own, ours: value });
    }
    Ok(())
}

// Metres per second, for the player who can't stop jumping
const HOP: f32 = 8.5;

/// What the effects make of the player's input, right after the game read it.
pub fn after_input(player: Obj) -> Result<(), String> {
    STATE.with_borrow_mut(|state| {
        if state.idle() || state.blocked || state.player != player as usize {
            return Ok(());
        }
        let (frozen, reversed) = (state.on.is("freeze"), state.on.is("reverse_controls"));
        if frozen || reversed {
            let way: Vec3 = unbox(method!("ECM2", "Character", "GetMovementDirection", 0)?.call(player, &mut [])?)?;
            let mut way = way.scale(if frozen { 0.0 } else { -1.0 });
            method!("ECM2", "Character", "SetMovementDirection", 1)?.call(player, &mut [arg(&mut way)])?;
        }
        if frozen {
            method!("ECM2", "Character", "StopJumping", 0)?.call(player, &mut [])?;
        } else if state.on.is("jumping")
            && unbox_bool(method!("ECM2", "Character", "IsGrounded", 0)?.call(player, &mut [])?)?
        {
            throw(player, UP.scale(HOP), false)?;
        }
        let step = state.spin.min(SPIN * state.dt);
        if step > 0.0 {
            state.spin -= step;
            let yaw = field!("QuadrillionCarrots", "PlayerCharacter", "_yaw")?;
            yaw.set(player, yaw.get::<f32>(player) + step);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(ids: &[&str]) -> On {
        let on = On(std::array::from_fn(|i| ids.contains(&EFFECTS[i].id)));
        assert_eq!(on.0.iter().filter(|on| **on).count(), ids.len(), "{ids:?}");
        on
    }

    #[test]
    fn effects_on_the_same_stat_multiply() {
        assert_eq!(on(&[]).factor(Walk), None);
        assert_eq!(on(&["slow_walk"]).factor(Walk), Some(0.4));
        assert_eq!(on(&["slow_walk", "fast_walk"]).factor(Walk), Some(1.0));
        assert_eq!(on(&["slow_walk"]).factor(Jump), None);
    }

    #[test]
    fn a_bag_has_room_for_one_carrot_at_least() {
        assert_eq!(Room.ours(5.0, 10.0, 1.0), 15.0);
        assert_eq!(Room.ours(5.0, 10.0, 5.0), 75.0);
        assert_eq!(Room.ours(5.0, 0.0, 0.1), 1.0);
        assert_eq!(Room.ours(5.0, -4.0, 1.0), 1.0);
    }

    #[test]
    fn a_number_the_game_works_out_anew_is_its_own() {
        let changed = Some(Changed { own: 5.0, ours: 2.0 });
        assert_eq!(own(2.0, changed), 5.0);
        // The player bought a faster walk meanwhile
        assert_eq!(own(6.0, changed), 6.0);
        assert_eq!(own(5.0, None), 5.0);
        // Sprint isn't unlocked yet: 0 stays 0
        assert_eq!(own(0.0, Some(Changed { own: 0.0, ours: 0.0 })), 0.0);
    }
}
