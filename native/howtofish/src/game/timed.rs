//! The effects that last some seconds, the spin and the shove. One sent while it runs adds its seconds (a spin, its
//! turn).

use super::fishing::Fishing;
use super::hands::Kept;
use super::tuned::Tuned;
use super::view::View;
use super::{body, clock, money, unknown, Me};
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, method, unbox, Field, Obj};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity::{Vec3, UP};

/// One of the game's numbers, which it may write anew.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stat {
    Walk,
    Sprint,
    Jump,
    /// What pulls the player down on each step of the physics, over gravity.
    Gravity,
    /// How fast they get up to speed, and how much of it they keep on each step.
    Grip,
    Slide,
    Look,
    /// How fast the whole game goes.
    Time,
}

use Stat::*;

const STATS: [Stat; 8] = [Walk, Sprint, Jump, Gravity, Grip, Slide, Look, Time];

// What gravity adds to a fall on each step of the physics: 9.81 m/s², and the game takes 100 steps a second
const FALL: f32 = 9.81 / 100.0;

impl Stat {
    fn field(self) -> Result<Field, String> {
        match self {
            Walk => field!("", "PlayerMovement", "_walkSpeed"),
            Sprint => field!("", "PlayerMovement", "_sprintSpeed"),
            Jump => field!("", "PlayerMovement", "_jumpForce"),
            Gravity => field!("", "PlayerMovement", "_extraGravityForce"),
            Grip => field!("", "PlayerMovement", "_acceleration"),
            Slide => field!("", "PlayerMovement", "_decceleration"),
            Look => field!("", "PlayerCamera", "_sensitivity"),
            Time => Err("Unity keeps the time itself".into()),
        }
    }

    fn get(self, me: &Me) -> Result<f32, String> {
        match self {
            Look => Ok(self.field()?.get_static()),
            Time => unbox(method!("UnityEngine", "Time", "get_timeScale", 0)?.call(null_mut(), &mut [])?),
            _ => Ok(self.field()?.get(me.movement()?)),
        }
    }

    fn set(self, me: &Me, mut value: f32) -> Result<(), String> {
        match self {
            Look => {
                method!("", "PlayerCamera", "SetSensitivity", 1)?.call(null_mut(), &mut [arg(&mut value)]).map(drop)
            }
            Time => {
                method!("UnityEngine", "Time", "set_timeScale", 1)?.call(null_mut(), &mut [arg(&mut value)]).map(drop)
            }
            _ => {
                self.field()?.set(me.movement()?, value);
                Ok(())
            }
        }
    }

    /// What the effects make of the game's own number.
    fn ours(self, own: f32, factor: f32) -> f32 {
        match self {
            Gravity => (FALL + own) * factor - FALL,
            // So much of what they'd lose of their speed
            Slide => 1.0 - (1.0 - own) * factor,
            _ => own * factor,
        }
    }
}

pub struct Effect {
    pub id: &'static str,
    stats: &'static [(Stat, f32)],
    /// Whether only the host's game decides on it.
    hosted: bool,
}

const fn effect(id: &'static str, stats: &'static [(Stat, f32)]) -> Effect {
    Effect { id, stats, hosted: false }
}

const fn hosted(id: &'static str) -> Effect {
    Effect { id, stats: &[], hosted: true }
}

pub const EFFECTS: &[Effect] = &[
    effect("fast_walk", &[(Walk, 2.5), (Sprint, 2.5)]),
    effect("slow_walk", &[(Walk, 0.4), (Sprint, 0.4)]),
    // Five times as high
    effect("high_jump", &[(Jump, 2.24)]),
    effect("low_gravity", &[(Gravity, 0.2)]),
    effect("reverse_controls", &[]),
    effect("reverse_look", &[(Look, -1.0)]),
    effect("freeze", &[(Walk, 0.0), (Sprint, 0.0), (Jump, 0.0)]),
    effect("slippery", &[(Grip, 0.1), (Slide, 0.04)]),
    effect("jumping", &[]),
    effect("crouch", &[]),
    hosted("invincible"),
    effect("slow_motion", &[(Time, 0.4)]),
    effect("fast_motion", &[(Time, 1.8)]),
    effect("upside_down", &[]),
    effect("tunnel_vision", &[]),
    effect("dizzy", &[]),
    effect("earthquake", &[]),
    effect("blackout", &[]),
    effect("fog", &[]),
    effect("sunset", &[]),
    effect("hide_hud", &[]),
    hosted("quick_bites"),
    hosted("no_bites"),
    hosted("heavy_fish"),
    hosted("shiny_fish"),
    effect("fast_reel", &[]),
    effect("slow_reel", &[]),
    hosted("double_pay"),
    hosted("half_pay"),
    effect("strong_hits", &[]),
    effect("steady_aim", &[]),
    effect("bad_aim", &[]),
    effect("strong_recoil", &[]),
    effect("tool_jam", &[]),
    effect("bare_hands", &[]),
    hosted("motor_off"),
];

/// The effects that are on.
#[derive(Clone, Copy)]
pub struct On([bool; EFFECTS.len()]);

impl Default for On {
    fn default() -> On {
        On([false; EFFECTS.len()])
    }
}

/// When each effect ends.
struct Timers([Timer; EFFECTS.len()]);

impl Default for Timers {
    fn default() -> Timers {
        Timers([Timer::default(); EFFECTS.len()])
    }
}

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

/// The game's own number, from what's there now: anything but ours is one it wrote anew.
fn own(now: f32, changed: Option<Changed>) -> f32 {
    match changed {
        Some(c) if (now - c.ours).abs() <= c.ours.abs() * 1e-5 => c.own,
        _ => now,
    }
}

/// The player's own keys while they're reversed: what they press, and what we wrote over it. The game only writes it
/// when it changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Keys {
    pressed: [f32; 2],
    ours: [f32; 2],
}

impl Keys {
    /// What to write, from what's there now.
    fn reverse(&mut self, now: [f32; 2]) -> [f32; 2] {
        if now != self.ours {
            self.pressed = now;
        }
        self.ours = self.pressed.map(|key| -key);
        self.ours
    }
}

/// A shove on its way: the game carries the player along as it does when they jump off a moving boat.
#[derive(Clone, Copy)]
struct Shove {
    way: Vec3,
    seconds: f32,
}

#[derive(Default)]
struct Effects {
    // The player they run on, compared only: another game has another
    player: usize,
    timers: Timers,
    on: On,
    // Degrees still to turn
    spin: f32,
    shove: Option<Shove>,
    keys: Option<Keys>,
    crouched: bool,
    stats: [Option<Changed>; STATS.len()],
    view: View,
    tuned: Tuned,
    fishing: Fishing,
    hands: Kept,
}

impl Effects {
    /// Nothing on, and nothing left to put back.
    fn idle(&self) -> bool {
        self.spin <= 0.0
            && self.shove.is_none()
            && self.keys.is_none()
            && !self.crouched
            && !self.timers.0.iter().any(Timer::on)
            && self.stats.iter().all(Option::is_none)
            && self.view.idle()
            && self.tuned.idle()
            && self.hands.idle()
    }
}

thread_local! {
    static STATE: RefCell<Effects> = RefCell::default();
}

/// The effects that are on, and the seconds each has left.
pub fn running() -> Vec<(&'static str, f64)> {
    STATE.with_borrow(|state| {
        let left = |(effect, timer): (&Effect, &Timer)| Some((effect.id, timer.left(clock())?));
        EFFECTS.iter().zip(&state.timers.0).filter_map(left).collect()
    })
}

/// Changes the effects on this player, with the ones on another forgotten.
fn change(me: &Me, change: impl FnOnce(&mut Effects)) -> Done {
    if STATE.with_borrow(|state| state.player != me.player as usize) {
        end()?;
        STATE.with_borrow_mut(|state| state.player = me.player as usize);
    }
    STATE.with_borrow_mut(change);
    Ok(())
}

pub fn start(me: &Me, id: &str, seconds: i32) -> Done {
    let effect = EFFECTS.iter().position(|e| e.id == id).ok_or_else(|| unknown(id))?;
    if EFFECTS[effect].hosted {
        me.hosting()?;
    }
    change(me, |state| _ = state.timers.0[effect].add(clock(), f64::from(seconds)))
}

// Degrees, and degrees per second
const TURN: f32 = 360.0;
const SPIN: f32 = 360.0;

pub fn spin(me: &Me) -> Done {
    change(me, |state| state.spin += TURN)
}

// Metres per second: over the ground, and the hop that takes the player off it
const SHOVE: f32 = 16.0;
const HOP: f32 = 7.0;

pub fn shove(me: &Me, way: Vec3) -> Done {
    let mut up = UP.scale(HOP);
    method!("", "PlayerMovement", "Knockback", 1)?.call(me.movement()?, &mut [arg(&mut up)])?;
    change(me, |state| state.shove = Some(Shove { way, seconds: 0.3 }))
}

/// Puts back what isn't the player's own: the game's speed, and the light.
fn end() -> Result<(), String> {
    let mut state = STATE.take();
    state.tuned.end();
    state.hands.jam(false)?;
    for (stat, changed) in STATS.into_iter().zip(state.stats) {
        if let (Look | Time, Some(changed)) = (stat, changed) {
            stat.set(&Me { player: null_mut() }, changed.own)?;
        }
    }
    state.view.end()
}

/// On every frame, with its seconds: none while the player can't act, and the effects step aside.
pub fn tick(dt: f32) -> Result<(), String> {
    if STATE.with_borrow(Effects::idle) {
        return Ok(());
    }
    let me = match Me::find()? {
        Some(me) if STATE.with_borrow(|state| state.player == me.player as usize) => me,
        _ => return end(),
    };
    STATE.with_borrow_mut(|state| {
        for timer in &mut state.timers.0 {
            timer.ended(clock());
        }
        state.on = On(state.timers.0.map(|timer| timer.on()));
        let on = if dt > 0.0 { state.on } else { On::default() };
        // Each puts back what it changed, whatever becomes of the others
        let numbers = numbers(&me, &on, &mut state.stats);
        let input = state.input(&me, &on, dt);
        let light = state.view.tick(&on, clock(), dt);
        let tuned = state.tuned.tick(&me, &on);
        let fishing = state.fishing.tick(&me, &on);
        let hands = state.hands.tick(&me, &on);
        numbers.and(input).and(light).and(tuned).and(fishing).and(hands).and(money::tick(&me, &on))
    })
}

/// Writes the game's numbers as the effects have them.
fn numbers(me: &Me, on: &On, changed: &mut [Option<Changed>; STATS.len()]) -> Result<(), String> {
    for (stat, changed) in STATS.into_iter().zip(changed) {
        let factor = on.factor(stat);
        if factor.is_none() && changed.is_none() {
            continue;
        }
        let now = stat.get(me)?;
        let own = own(now, *changed);
        let value = factor.map_or(own, |factor| stat.ours(own, factor));
        if value != now {
            stat.set(me, value)?;
        }
        *changed = factor.map(|_| Changed { own, ours: value });
    }
    Ok(())
}

impl Effects {
    /// What they make of the player's own moves.
    fn input(&mut self, me: &Me, on: &On, dt: f32) -> Result<(), String> {
        let movement = me.movement()?;
        let keys = field!("", "PlayerMovement", "_moveInput")?;
        if on.is("reverse_controls") {
            keys.set(movement, self.keys.get_or_insert_default().reverse(keys.get(movement)));
        } else if let Some(was) = self.keys.take() {
            if keys.get::<[f32; 2]>(movement) == was.ours {
                keys.set(movement, was.pressed);
            }
        }
        let crouch = on.is("crouch");
        if crouch || self.crouched {
            field!("", "PlayerMovement", "_crouchInput")?.set(movement, u8::from(crouch));
            self.crouched = crouch;
        }
        if on.is("jumping") && grounded(movement)? {
            method!("", "PlayerMovement", "Jump", 0)?.call(movement, &mut [])?;
        }
        if on.is("invincible") {
            body::shield(me)?;
        }
        if let Some(shove) = self.shove.as_mut() {
            shove.seconds -= dt;
            // From the first moment in the air on, the game carries on by itself
            if shove.seconds <= 0.0 || !grounded(movement)? {
                carry(movement, shove.way)?;
                self.shove = None;
            } else {
                carry(movement, shove.way)?;
            }
        }
        let step = self.spin.min(SPIN * dt);
        if step > 0.0 {
            self.spin -= step;
            let (camera, turn) = (me.camera()?, field!("", "PlayerCamera", "_rot")?);
            let mut way: Vec3 = turn.get(camera);
            way.y += step;
            turn.set(camera, way);
        }
        Ok(())
    }
}

fn grounded(movement: Obj) -> Result<bool, String> {
    Ok(field!("", "PlayerMovement", "<Grounded>k__BackingField")?.get::<u8>(movement) != 0)
}

/// Has the player fly on as if they had jumped off something that fast.
fn carry(movement: Obj, way: Vec3) -> Result<(), String> {
    field!("", "PlayerMovement", "_boatVel")?.set(movement, way.scale(SHOVE));
    field!("", "PlayerMovement", "_boatAngLinVel")?.set(movement, Vec3::default());
    field!("", "PlayerMovement", "_hasInheritedVel")?.set(movement, 1u8);
    Ok(())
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
        assert_eq!(on(&["slow_walk", "fast_walk"]).factor(Walk), Some(1.0));
        assert_eq!(on(&["freeze", "fast_walk"]).factor(Walk), Some(0.0));
        assert_eq!(on(&["slow_walk"]).factor(Jump), None);
    }

    #[test]
    fn a_fall_is_a_fifth_as_fast_and_ice_keeps_the_speed() {
        // The game adds 0.3 of its own on each step
        assert!((FALL + Gravity.ours(0.3, 0.2) - (FALL + 0.3) * 0.2).abs() < 1e-6);
        assert!((Slide.ours(0.85, 0.04) - 0.994).abs() < 1e-6);
        assert_eq!(Gravity.ours(0.3, 1.0), 0.3);
    }

    #[test]
    fn a_number_the_game_writes_anew_is_its_own() {
        let changed = Some(Changed { own: 5.0, ours: 2.0 });
        assert_eq!(own(2.0, changed), 5.0);
        assert_eq!(own(6.0, changed), 6.0);
        assert_eq!(own(5.0, None), 5.0);
    }

    #[test]
    fn keys_stay_reversed_until_others_are_pressed() {
        let mut keys = Keys::default();
        assert_eq!(keys.reverse([0.0, 1.0]), [0.0, -1.0]);
        // Still held: what's there is ours
        assert_eq!(keys.reverse([0.0, -1.0]), [0.0, -1.0]);
        assert_eq!(keys.reverse([1.0, 0.0]), [-1.0, 0.0]);
        assert_eq!(keys.reverse([0.0, 0.0]), [0.0, 0.0]);
    }
}
