//! The effects that last: the camera shaking, the player spinning or flying, and the boosts (upgrades
//! changed for a while). One sent while the same one runs adds its seconds (a spin, its turn) to it.
//! Each runs on game time, so the game's pause holds it, and ends on time, or early when the session
//! ends, so nothing stays on after a quit to the menu.

use super::{player, Done};
use std::cell::RefCell;
use std::ffi::c_void;
use tokio_mod_core::protocol::{busy, Reply};
use tokio_mod_core::runtime::{arg, class, field, method, string, unbox, unbox_bool, Method, Obj};
use tokio_mod_core::unity::{self, Vec3};

/// One upgrade a boost changes: its effect becomes `factor` times what it was, and at least `min`.
pub struct Change {
    upgrade: &'static str,
    factor: f32,
    min: f32,
}

pub struct Boost {
    pub id: &'static str,
    changes: &'static [Change],
}

// The upgrade ids are UpgradeIds' constants, which the game compiles into its own calls.
// Its effects are absolute: walk_speed is metres per second, collect_speed the seconds between two
// pickups (lower is faster), collect_amount balls per pickup, backpack the bag's size.
pub const BOOSTS: &[Boost] = &[
    Boost { id: "fast_walk", changes: &[Change { upgrade: "walk_speed", factor: 2.0, min: 0.0 }] },
    Boost { id: "slow_walk", changes: &[Change { upgrade: "walk_speed", factor: 0.4, min: 0.0 }] },
    Boost {
        id: "super_collect",
        changes: &[
            Change { upgrade: "collect_range", factor: 3.0, min: 0.0 },
            // Never 0: the collector's cooldown bar divides by it
            Change { upgrade: "collect_speed", factor: 0.25, min: 0.05 },
            Change { upgrade: "collect_amount", factor: 3.0, min: 1.0 },
        ],
    },
    // Balls already in it stay: the bag is only full until it ends
    Boost { id: "tiny_bag", changes: &[Change { upgrade: "backpack", factor: 0.1, min: 1.0 }] },
];

/// When an effect ends, in game seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Timer(Option<f64>);

impl Timer {
    /// Starts it, or adds the seconds to it while it runs. Says whether it was running.
    fn add(&mut self, now: f64, seconds: f64) -> bool {
        match self.0 {
            Some(end) if end > now => {
                self.0 = Some(end + seconds);
                true
            }
            _ => {
                self.0 = Some(now + seconds);
                false
            }
        }
    }

    fn on(&self) -> bool {
        self.0.is_some()
    }

    /// True once, on the first frame past its end.
    fn ended(&mut self, now: f64) -> bool {
        let ended = self.0.is_some_and(|end| now >= end);
        if ended {
            self.0 = None;
        }
        ended
    }
}

#[derive(Default)]
struct Effects {
    // The GameSession they run in, compared only: a new session has another
    session: usize,
    shake: Timer,
    fly: Timer,
    // Degrees still to turn
    spin: f32,
    // Game time of the last tick, for the spin's steps
    last: f64,
    boosts: Vec<(&'static Boost, Timer)>,
}

impl Effects {
    fn idle(&self) -> bool {
        !self.shake.on() && !self.fly.on() && self.spin <= 0.0 && self.boosts.is_empty()
    }
}

thread_local! {
    static ON: RefCell<Effects> = RefCell::default();
}

// Degrees, and their speed in degrees per second
const SHAKE: f32 = 2.0;
const TURN: f32 = 360.0;
const SPIN_SPEED: f32 = 360.0;

fn now() -> Result<f64, String> {
    Ok(f64::from(unity::time()?))
}

/// Game time, with the effects of a session that's gone forgotten.
fn begin(session: Obj) -> Result<f64, String> {
    let now = now()?;
    ON.with_borrow_mut(|on| {
        if on.session != session as usize {
            *on = Effects { session: session as usize, last: now, ..Effects::default() };
        }
    });
    Ok(now)
}

pub fn shake(session: Obj, seconds: f64) -> Done {
    player(session)?;
    let now = begin(session)?;
    ON.with_borrow_mut(|on| on.shake.add(now, seconds));
    Ok(())
}

pub fn spin(session: Obj) -> Done {
    player(session)?;
    let now = begin(session)?;
    ON.with_borrow_mut(|on| {
        if on.spin <= 0.0 {
            on.last = now;
        }
        on.spin += TURN;
    });
    Ok(())
}

pub fn fly(session: Obj, seconds: f64) -> Done {
    player(session)?;
    let now = begin(session)?;
    ON.with_borrow_mut(|on| on.fly.add(now, seconds));
    Ok(())
}

fn upgrades(session: Obj) -> Result<Obj, Reply> {
    let upgrades = method!("GolfYard.Gameplay", "GameSession", "get_Upgrades", 0)?.call(session, &mut [])?;
    if upgrades.is_null() {
        return Err(busy("The game session is loading."));
    }
    Ok(upgrades)
}

pub fn boost(session: Obj, boost: &'static Boost, seconds: f64) -> Done {
    let upgrades = upgrades(session)?;
    for change in boost.changes {
        let has =
            method!("GolfYard.Gameplay", "UpgradeService", "Has", 1)?.call(upgrades, &mut [string(change.upgrade)])?;
        if !unbox_bool(has)? {
            return Err(format!("The game has no upgrade \"{}\"", change.upgrade).into());
        }
    }
    let now = begin(session)?;
    let running = ON.with_borrow_mut(|on| {
        let same = on.boosts.iter_mut().find(|(b, _)| b.id == boost.id);
        same.map(|(_, timer)| timer.add(now, seconds)).is_some()
    });
    if running {
        return Ok(());
    }
    // Another boost of the same upgrade (a fast walk during a slow one) ends: the new one replaces it
    let clashing: Vec<&Boost> = ON.with_borrow_mut(|on| {
        let (clash, keep) = std::mem::take(&mut on.boosts).into_iter().partition(|(b, _)| clashes(b, boost));
        on.boosts = keep;
        clash.into_iter().map(|(b, _)| b).collect()
    });
    for old in clashing {
        clear(upgrades, old)?;
    }
    for change in boost.changes {
        let natural = natural(session, upgrades, change.upgrade)?;
        let mut value = (natural * change.factor).max(change.min);
        method!("GolfYard.Gameplay", "UpgradeService", "SetCheatOverride", 2)?
            .call(upgrades, &mut [string(change.upgrade), arg(&mut value)])?;
    }
    apply(session)?;
    let mut timer = Timer::default();
    timer.add(now, seconds);
    ON.with_borrow_mut(|on| on.boosts.push((boost, timer)));
    Ok(())
}

fn clashes(a: &Boost, b: &Boost) -> bool {
    a.changes.iter().any(|x| b.changes.iter().any(|y| x.upgrade == y.upgrade))
}

/// What the upgrade's effect is without a boost. The range the game uses is never under its config's,
/// so a boost starts from what it uses.
fn natural(session: Obj, upgrades: Obj, upgrade: &str) -> Result<f32, String> {
    if upgrade == "collect_range" {
        let range = method!("GolfYard.Gameplay", "GameSession", "get_CollectRangeEffective", 0)?;
        return unbox(range.call(session, &mut [])?);
    }
    unbox(method!("GolfYard.Gameplay", "UpgradeService", "GetEffect", 1)?.call(upgrades, &mut [string(upgrade)])?)
}

fn clear(upgrades: Obj, boost: &Boost) -> Result<(), String> {
    for change in boost.changes {
        method!("GolfYard.Gameplay", "UpgradeService", "ClearCheatOverride", 1)?
            .call(upgrades, &mut [string(change.upgrade)])?;
    }
    Ok(())
}

/// Puts the effects in place: the walk speed, the bag's size, the collector's range.
fn apply(session: Obj) -> Result<(), String> {
    method!("GolfYard.Gameplay", "GameSession", "ApplyUpgradeEffects", 0)?.call(session, &mut [])?;
    Ok(())
}

/// Puts the upgrades' own effects back after these boosts.
fn end_boosts(session: Obj, boosts: &[&Boost]) -> Result<(), String> {
    if boosts.is_empty() {
        return Ok(());
    }
    let upgrades = method!("GolfYard.Gameplay", "GameSession", "get_Upgrades", 0)?.call(session, &mut [])?;
    if upgrades.is_null() {
        return Ok(());
    }
    for boost in boosts {
        clear(upgrades, boost)?;
    }
    apply(session)
}

/// The camera's shake at a time: a few sines, so it wobbles instead of jumping, within ±SHAKE.
fn shake_angles(t: f64) -> Vec3 {
    let wave = |a: f64, b: f64, phase: f64| ((t * a + phase).sin() * 0.6 + (t * b + phase).sin() * 0.4) as f32;
    Vec3::new(SHAKE * wave(23.0, 37.0, 0.0), SHAKE * wave(29.0, 41.0, 1.0), SHAKE * 0.5 * wave(31.0, 43.0, 2.0))
}

/// The degrees to turn this frame, of `left`, after `dt` seconds.
fn spin_step(left: f32, dt: f64) -> f32 {
    left.min(SPIN_SPEED * dt.max(0.0) as f32)
}

fn call(obj: Obj, m: Result<Method, String>, args: &mut [*mut c_void]) -> Result<(), String> {
    m?.call(obj, args)?;
    Ok(())
}

fn set_shake(player: Obj, mut angles: Vec3) -> Result<(), String> {
    call(player, method!("GolfYard.Gameplay", "PlayerController", "SetCameraShake", 1), &mut [arg(&mut angles)])
}

fn flying(player: Obj) -> Result<bool, String> {
    unbox_bool(method!("GolfYard.Gameplay", "PlayerController", "get_GodFly", 0)?.call(player, &mut [])?)
}

fn set_fly(player: Obj, mut on: bool) -> Result<(), String> {
    call(player, method!("GolfYard.Gameplay", "PlayerController", "SetGodFly", 1), &mut [arg(&mut on)])
}

pub fn tick() -> Result<(), String> {
    if ON.with_borrow(Effects::idle) {
        return Ok(());
    }
    let session = unity::find_any(class!("GolfYard.Gameplay", "GameSession")?)?;
    // The session ended, and its objects with it
    if !unity::alive(session) || ON.with_borrow(|on| on.session != session as usize) {
        ON.take();
        return Ok(());
    }
    // Its menu with the session still there: everything is undone first
    if super::at_main_menu(session)? {
        return end_all(session, ON.take());
    }
    let now = now()?;
    let finale = super::ui_state(session)? == field!("GolfYard.Gameplay", "UiState", "Finale")?.get_static::<i32>();
    let player: Obj = field!("GolfYard.Gameplay", "GameSession", "player")?.get(session);
    let (shake_ended, fly_ended, shaking, flying_on, step, ended_boosts) = ON.with_borrow_mut(|on| {
        let step = spin_step(on.spin, now - on.last);
        on.last = now;
        let (shake_ended, fly_ended) = (on.shake.ended(now), on.fly.ended(now));
        let step = if finale { 0.0 } else { step };
        on.spin -= step;
        let mut ended = Vec::new();
        on.boosts.retain_mut(|(b, timer)| {
            let done = timer.ended(now);
            if done {
                ended.push(*b);
            }
            !done
        });
        (shake_ended, fly_ended, on.shake.on(), on.fly.on(), step, ended)
    });

    end_boosts(session, &ended_boosts)?;
    if !unity::alive(player) {
        return Ok(());
    }
    // The finale shakes the camera and moves the player itself
    if shake_ended {
        set_shake(player, Vec3::default())?;
    } else if shaking && !finale {
        set_shake(player, shake_angles(now))?;
    }
    let suspended =
        unbox_bool(method!("GolfYard.Gameplay", "PlayerController", "get_MotionSuspended", 0)?.call(player, &mut [])?)?;
    if fly_ended || (finale && flying_on) {
        if flying(player)? {
            set_fly(player, false)?;
        }
    } else if flying_on && !suspended && !flying(player)? {
        // Again after the cart, which turns it off when the player gets in
        set_fly(player, true)?;
    }
    if step > 0.0 {
        let yaw: f32 =
            unbox(method!("GolfYard.Gameplay", "PlayerController", "get_LookYaw", 0)?.call(player, &mut [])?)?;
        let mut pitch: f32 =
            unbox(method!("GolfYard.Gameplay", "PlayerController", "get_LookPitch", 0)?.call(player, &mut [])?)?;
        let mut yaw = yaw + step;
        call(
            player,
            method!("GolfYard.Gameplay", "PlayerController", "SetLookDirection", 2),
            &mut [arg(&mut yaw), arg(&mut pitch)],
        )?;
    }
    Ok(())
}

/// Undoes every effect still on in a session that's still there.
fn end_all(session: Obj, on: Effects) -> Result<(), String> {
    end_boosts(session, &on.boosts.iter().map(|(b, _)| *b).collect::<Vec<_>>())?;
    let player: Obj = field!("GolfYard.Gameplay", "GameSession", "player")?.get(session);
    if unity::alive(player) {
        if on.shake.on() {
            set_shake(player, Vec3::default())?;
        }
        if on.fly.on() && flying(player)? {
            set_fly(player, false)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_adds_seconds_while_it_runs() {
        let mut t = Timer::default();
        assert!(!t.add(100.0, 10.0));
        assert!(t.add(105.0, 10.0), "still running");
        assert!(!t.ended(119.9));
        assert!(t.ended(120.0));
        assert!(!t.on());
        assert!(!t.ended(121.0), "ends once");
    }

    #[test]
    fn a_timer_past_its_end_starts_over() {
        let mut t = Timer::default();
        t.add(0.0, 5.0);
        // Ran out, but no frame saw it end yet: it starts from now, not from its old end
        assert!(!t.add(8.0, 5.0));
        assert!(!t.ended(12.9));
        assert!(t.ended(13.0));
    }

    #[test]
    fn a_spin_turns_once_whatever_the_frames() {
        for dt in [1.0 / 144.0, 1.0 / 30.0, 0.25, 2.0] {
            let (mut left, mut turned) = (TURN, 0.0);
            let mut frames = 0;
            while left > 0.0 {
                let step = spin_step(left, dt);
                left -= step;
                turned += step;
                frames += 1;
                assert!(frames < 10_000);
            }
            assert!((turned - TURN).abs() < 1e-3, "{dt}: {turned}");
        }
        // A pause holds it
        assert_eq!(spin_step(TURN, 0.0), 0.0);
        assert_eq!(spin_step(TURN, -1.0), 0.0);
    }

    #[test]
    fn the_shake_stays_within_its_angle() {
        for i in 0..10_000 {
            let a = shake_angles(i as f64 * 0.013);
            assert!(a.x.abs() <= SHAKE && a.y.abs() <= SHAKE && a.z.abs() <= SHAKE * 0.5, "{a:?}");
        }
        assert_ne!(shake_angles(0.5), shake_angles(0.6));
    }

    #[test]
    fn boosts_of_the_same_upgrade_clash() {
        let by = |id: &str| BOOSTS.iter().find(|b| b.id == id).unwrap();
        assert!(clashes(by("fast_walk"), by("slow_walk")));
        assert!(!clashes(by("fast_walk"), by("tiny_bag")));
        assert!(!clashes(by("super_collect"), by("tiny_bag")));
        for b in BOOSTS {
            for c in b.changes {
                assert!(c.factor > 0.0 && c.min >= 0.0, "{}", b.id);
            }
        }
    }
}
