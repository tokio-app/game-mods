//! The effects that last some seconds, and the spin. One sent while it runs adds its seconds (a spin,
//! its turn). They run on game time, so a pause holds them, and go with the world they started in.

use super::player::throw;
use super::view::View;
use super::{unknown, Scene};
use std::cell::RefCell;
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, method, unbox, unbox_bool, Field, Method, Obj};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity::{self, Vec3, UP};

/// A number the player moves by, which the game may write anew whenever an upgrade or a setting changes.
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
}

use Stat::*;

const STATS: [Stat; 9] = [Walk, Crouch, Sprint, Jump, Gravity, Grip, Brakes, Friction, Look];

/// A property of the movement library's Character: its getter, and its setter.
macro_rules! property {
    ($get:literal, $set:literal) => {
        (method!("ECM2", "Character", $get, 0)?, method!("ECM2", "Character", $set, 1)?)
    };
}

impl Stat {
    /// The player's own field for it, or none: the movement library's, behind a property.
    fn field(self) -> Option<Result<Field, String>> {
        match self {
            Sprint => Some(field!("QuadrillionCarrots", "PlayerCharacter", "SprintSpeed")),
            Jump => Some(field!("QuadrillionCarrots", "PlayerCharacter", "JumpHeight")),
            Look => Some(field!("QuadrillionCarrots", "PlayerCharacter", "LookSensitivity")),
            _ => None,
        }
    }

    fn property(self) -> Result<(Method, Method), String> {
        Ok(match self {
            Walk => property!("get_maxWalkSpeed", "set_maxWalkSpeed"),
            Crouch => property!("get_maxWalkSpeedCrouched", "set_maxWalkSpeedCrouched"),
            Grip => property!("get_maxAcceleration", "set_maxAcceleration"),
            Brakes => property!("get_brakingDecelerationWalking", "set_brakingDecelerationWalking"),
            Friction => property!("get_groundFriction", "set_groundFriction"),
            Gravity => property!("GetGravityVector", "SetGravityVector"),
            Sprint | Jump | Look => return Err(format!("{self:?} is a field")),
        })
    }

    fn get(self, player: Obj) -> Result<f32, String> {
        if let Some(field) = self.field() {
            return Ok(field?.get(player));
        }
        let now = self.property()?.0.call(player, &mut [])?;
        if self == Gravity {
            return Ok(unbox::<Vec3>(now)?.y);
        }
        unbox(now)
    }

    fn set(self, player: Obj, mut value: f32) -> Result<(), String> {
        if let Some(field) = self.field() {
            field?.set(player, value);
            return Ok(());
        }
        let set = self.property()?.1;
        if self == Gravity {
            set.call(player, &mut [arg(&mut UP.scale(value))])?;
        } else {
            set.call(player, &mut [arg(&mut value)])?;
        }
        Ok(())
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
    effect("low_gravity", &[(Gravity, 0.2)]),
    effect("slippery", &[(Grip, 0.12), (Brakes, 0.03), (Friction, 0.03)]),
    effect("jumping", &[]),
    effect("upside_down", &[]),
    effect("tunnel_vision", &[]),
    effect("dizzy", &[]),
    effect("blackout", &[]),
    effect("earthquake", &[]),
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
    // Game time of the last tick, and the seconds since the one before
    last: f64,
    dt: f32,
    stats: [Option<Changed>; STATS.len()],
    view: View,
}

impl Effects {
    /// Nothing on, and nothing left to put back.
    fn idle(&self) -> bool {
        self.spin <= 0.0
            && !self.timers.iter().any(Timer::on)
            && self.stats.iter().all(Option::is_none)
            && self.view.idle()
    }
}

thread_local! {
    static STATE: RefCell<Effects> = RefCell::default();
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
        let numbers = numbers(&scene, &state.on, &mut state.stats);
        numbers.and(state.view.tick(&state.on, now, state.dt, blocked))
    })
}

/// The camera's part, once the game has placed it.
pub fn late_tick() -> Result<(), String> {
    STATE.with_borrow_mut(|state| if state.view.idle() { Ok(()) } else { state.view.late() })
}

fn numbers(scene: &Scene, on: &On, changed: &mut [Option<Changed>; STATS.len()]) -> Result<(), String> {
    for (stat, changed) in STATS.into_iter().zip(changed) {
        let factor = on.factor(stat);
        if factor.is_none() && changed.is_none() {
            continue;
        }
        let now = stat.get(scene.player)?;
        let own = own(now, *changed);
        let new = factor.map(|factor| Changed { own, ours: own * factor });
        let value = new.map_or(own, |c| c.ours);
        *changed = new;
        if value != now {
            stat.set(scene.player, value)?;
        }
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
