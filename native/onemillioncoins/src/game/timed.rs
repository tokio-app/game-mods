//! The effects that last some seconds, and the spin. One sent while it runs adds its seconds (a spin,
//! its turn). They run on game time, so a pause holds them, and go with the vault they started in.

use super::tools::{self, others, select, tool, HANDS};
use super::view::View;
use super::{unknown, Scene};
use std::cell::RefCell;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, method, unbox, Field};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity::{self, Vec3};

/// A number the game's skills change, which it keeps in memory only (SkillBonuses).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stat {
    Walk,
    Jump,
    /// Coins per grab, for every tool.
    Coins,
    /// How wide a grab is.
    Radius,
    /// Grabs per second.
    Speed,
    /// What the bag holds.
    Bag,
}

const STATS: [Stat; 6] = [Stat::Walk, Stat::Jump, Stat::Coins, Stat::Radius, Stat::Speed, Stat::Bag];

impl Stat {
    fn field(self) -> Result<Field, String> {
        match self {
            Stat::Walk => field!("GoldDigger", "SkillBonuses", "Movement"),
            Stat::Jump => field!("GoldDigger", "SkillBonuses", "Jump"),
            Stat::Coins => field!("GoldDigger", "SkillBonuses", "ToolCoinGrowth"),
            Stat::Radius => field!("GoldDigger", "SkillBonuses", "HandRadiusGrowth"),
            Stat::Speed => field!("GoldDigger", "SkillBonuses", "HandlingGrowth"),
            Stat::Bag => field!("GoldDigger", "SkillBonuses", "CarryGrowth"),
        }
    }

    /// The bonus that makes the stat `factor` times what `bonus` makes it. The game walks and jumps at
    /// 1 + the bonus; the others are growths, e to the bonus.
    fn times(self, bonus: f32, factor: f32) -> f32 {
        match self {
            Stat::Walk | Stat::Jump => (1.0 + bonus) * factor - 1.0,
            _ => bonus + factor.ln(),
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
    effect("fast_walk", &[(Stat::Walk, 2.0)]),
    effect("slow_walk", &[(Stat::Walk, 0.4)]),
    // Every way is the other way, with the keys or a controller
    effect("reverse_controls", &[(Stat::Walk, -1.0)]),
    effect("freeze", &[(Stat::Walk, 0.0), (Stat::Jump, 0.0)]),
    effect("high_jump", &[(Stat::Jump, 4.0)]),
    effect("super_collect", &[(Stat::Coins, 5.0), (Stat::Radius, 1.5), (Stat::Speed, 2.0)]),
    effect("big_bag", &[(Stat::Bag, 3.0)]),
    // Coins already in it stay: the bag is only full until it ends
    effect("tiny_bag", &[(Stat::Bag, 0.2)]),
    effect("low_gravity", &[]),
    effect("jumping", &[]),
    effect("slippery", &[]),
    effect("bare_hands", &[]),
    effect("tool_jam", &[]),
    effect("upside_down", &[]),
    effect("tunnel_vision", &[]),
    effect("dizzy", &[]),
    effect("blackout", &[]),
    effect("earthquake", &[]),
];

/// The effects that are on.
#[derive(Clone, Copy)]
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

/// A bonus while an effect changes it: what it is without us, and what we wrote.
#[derive(Clone, Copy)]
struct Changed {
    own: f32,
    ours: f32,
}

/// The game's own bonus, from what's there now: a skill learned since we wrote ours added to it.
fn own(now: f32, changed: Option<Changed>) -> f32 {
    changed.map_or(now, |c| c.own + (now - c.ours))
}

#[derive(Default)]
struct Effects {
    // The GameProgressManager they run in, compared only: another vault has another
    vault: usize,
    timers: [Timer; EFFECTS.len()],
    // Degrees still to turn
    spin: f32,
    // Game time of the last tick
    last: f64,
    stats: [Option<Changed>; STATS.len()],
    // What bare hands took out of them
    tool: Option<i32>,
    view: View,
}

impl Effects {
    /// Nothing on, and nothing left to put back.
    fn idle(&self) -> bool {
        self.spin <= 0.0
            && !self.timers.iter().any(Timer::on)
            && self.stats.iter().all(Option::is_none)
            && self.tool.is_none()
            && self.view.idle()
    }
}

thread_local! {
    static STATE: RefCell<Effects> = RefCell::default();
}

/// What's on, and the seconds it has left.
pub fn running(now: f64) -> Vec<(&'static str, Left)> {
    STATE.with_borrow(|state| {
        let all = EFFECTS.iter().zip(&state.timers);
        all.filter_map(|(effect, timer)| Some((effect.id, Left::Seconds(timer.left(now)?)))).collect()
    })
}

/// Game time, with the effects of a vault that's gone forgotten.
fn begin(scene: &Scene) -> Result<f64, String> {
    let now = f64::from(unity::time()?);
    STATE.with_borrow_mut(|state| {
        if state.vault != scene.progress as usize {
            *state = Effects { vault: scene.progress as usize, ..Effects::default() };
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
    // With only hands there's nothing to take away
    if id == "bare_hands" && STATE.with_borrow(|state| state.tool.is_none()) && tool(scene)? == HANDS {
        others(scene)?;
    }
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
        Some(scene) if STATE.with_borrow(|state| state.vault == scene.progress as usize) => scene,
        // The vault is gone, and everything the effects changed with it
        _ => {
            STATE.take();
            tools::bare(None);
            return Ok(());
        }
    };
    let now = f64::from(unity::time()?);
    let blocked = scene.blocked()?;
    STATE.with_borrow_mut(|state| {
        let dt = (now - state.last).max(0.0) as f32;
        state.last = now;
        for timer in &mut state.timers {
            timer.ended(now);
        }
        let on = On(state.timers.map(|timer| timer.on()));
        // Each puts back what it changed, whatever becomes of the others
        let done = [
            bonuses(&scene, &on, &mut state.stats),
            hands(&scene, &on, now, &mut state.tool),
            if blocked { Ok(()) } else { body(&scene, &on, dt, &mut state.spin) },
            state.view.tick(&scene, &on, now, dt, blocked),
        ];
        done.into_iter().collect()
    })
}

fn bonuses(scene: &Scene, on: &On, changed: &mut [Option<Changed>; STATS.len()]) -> Result<(), String> {
    let all = field!("GoldDigger", "GameProgressManager", "_skillBonuses")?;
    for (stat, changed) in STATS.into_iter().zip(changed) {
        let factor = on.factor(stat);
        if factor.is_none() && changed.is_none() {
            continue;
        }
        let at = all.inside::<f32>(scene.progress, stat.field()?);
        let own = own(unsafe { *at }, *changed);
        *changed = factor.map(|factor| Changed { own, ours: stat.times(own, factor) });
        unsafe { *at = changed.map_or(own, |c| c.ours) };
    }
    Ok(())
}

// How long a jammed tool waits at a time, renewed on every frame
const JAM: f64 = 0.2;

fn hands(scene: &Scene, on: &On, now: f64, before: &mut Option<i32>) -> Result<(), String> {
    if on.is("tool_jam") {
        field!("GoldDigger", "ToolController", "_nextUseTime")?.set(scene.tools, (now + JAM) as f32);
    }
    tools::bare(on.is("bare_hands").then_some(scene));
    if on.is("bare_hands") {
        let equipped = tool(scene)?;
        if equipped != HANDS {
            *before = Some(equipped);
            select(scene, HANDS)?;
        }
    } else if let Some(tool) = before.take() {
        select(scene, tool)?;
    }
    Ok(())
}

// Metres per second, and per second squared: the game falls at 24, so 7 are left
const HOP: f32 = 7.5;
const LIGHTER: f32 = 17.0;

fn body(scene: &Scene, on: &On, dt: f32, spin: &mut f32) -> Result<(), String> {
    let grounded = field!("GoldDigger", "FirstPersonController", "_wasGrounded")?.get::<u8>(scene.movement) != 0;
    let rising = field!("GoldDigger", "FirstPersonController", "_verticalVelocity")?;
    if on.is("low_gravity") && !grounded {
        rising.set(scene.movement, rising.get::<f32>(scene.movement) + LIGHTER * dt);
    }
    if on.is("jumping") && grounded {
        rising.set(scene.movement, HOP);
    }
    if on.is("slippery") {
        slide(scene, dt)?;
    }
    let mut step = spin.min(SPIN * dt);
    if step > 0.0 {
        *spin -= step;
        method!("UnityEngine", "Transform", "Rotate", 3, "Single", "Single", "Single")?
            .call(unity::transform(scene.movement)?, &mut [arg(&mut 0f32), arg(&mut step), arg(&mut 0f32)])?;
    }
    Ok(())
}

// The game's walking speed, and how fast the player's own speed follows it on ice, per second
const WALK: f32 = 6.0;
const GRIP: f32 = 1.2;
// What a tool gives at most: a push is faster, and slides on by itself until it's down to this
const TOOL_SPEED: f32 = 14.0;

/// The speed a moment later on ice, from the player's own and the one the keys ask for.
fn on_ice(speed: Vec3, asked: Vec3, dt: f32) -> Vec3 {
    speed.add(asked.sub(speed).scale(1.0 - (-GRIP * dt).exp()))
}

/// Ice underfoot. The game walks at the speed the keys ask for plus the one its tools give the
/// player, so the ice makes up the difference there.
fn slide(scene: &Scene, dt: f32) -> Result<(), String> {
    let given = field!("GoldDigger", "FirstPersonController", "_toolImpulse")?;
    if given.get::<Vec3>(scene.movement).sqr_len() > TOOL_SPEED * TOOL_SPEED {
        return Ok(());
    }
    let body = field!("GoldDigger", "FirstPersonController", "_controller")?.get(scene.movement);
    let speed: Vec3 = unbox(method!("UnityEngine", "CharacterController", "get_velocity", 0)?.call(body, &mut [])?)?;
    let factor = method!("GoldDigger", "GameProgressManager", "get_MovementSpeedMultiplier", 0)?;
    let factor: f32 = unbox(factor.call(scene.progress, &mut [])?)?;
    let [right, ahead] = field!("GoldDigger", "GameInput", "_move")?.get_static::<[f32; 2]>();
    let facing = unity::forward(unity::transform(scene.movement)?)?.flat();
    let side = Vec3::new(facing.z, 0.0, -facing.x);
    let keys = side.scale(right).add(facing.scale(ahead));
    let asked = keys.scale(WALK * factor / keys.sqr_len().sqrt().max(1.0));
    given.set(scene.movement, on_ice(Vec3::new(speed.x, 0.0, speed.z), asked, dt).sub(asked));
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
    fn a_bonus_multiplies_what_the_game_makes_of_it() {
        // 1 + 0.3 of the walking speed becomes twice that
        assert!((1.0 + Stat::Walk.times(0.3, 2.0) - 2.6).abs() < 1e-6);
        assert_eq!(1.0 + Stat::Walk.times(0.3, 0.0), 0.0);
        assert!((1.0 + Stat::Walk.times(0.3, -1.0) + 1.3).abs() < 1e-6);
        // A bag that skills made e^0.5 times bigger is a fifth of that
        assert!((Stat::Bag.times(0.5, 0.2).exp() - 0.2 * 0.5f32.exp()).abs() < 1e-6);
    }

    #[test]
    fn effects_on_the_same_stat_multiply() {
        assert_eq!(on(&[]).factor(Stat::Walk), None);
        assert_eq!(on(&["fast_walk"]).factor(Stat::Walk), Some(2.0));
        assert_eq!(on(&["fast_walk", "reverse_controls"]).factor(Stat::Walk), Some(-2.0));
        assert_eq!(on(&["fast_walk", "freeze"]).factor(Stat::Walk), Some(0.0));
        assert_eq!(on(&["fast_walk"]).factor(Stat::Bag), None);
    }

    #[test]
    fn only_walking_and_jumping_can_stop_or_turn() {
        for effect in EFFECTS {
            for (stat, factor) in effect.stats {
                assert!(*factor > 0.0 || matches!(stat, Stat::Walk | Stat::Jump), "{}", effect.id);
            }
        }
    }

    #[test]
    fn a_skill_learned_meanwhile_stays_when_the_effect_ends() {
        let ours = Stat::Walk.times(0.25, 0.0);
        let changed = Some(Changed { own: 0.25, ours });
        // Untouched, it's exactly what it was, even from a factor of 0
        assert_eq!(own(ours, changed), 0.25);
        // The game adds a skill's 0.5 to what we wrote
        assert_eq!(own(ours + 0.5, changed), 0.75);
        assert_eq!(own(0.25, None), 0.25);
    }

    #[test]
    fn ice_takes_a_while_to_follow_the_keys() {
        let (still, ahead) = (Vec3::default(), Vec3::new(0.0, 0.0, 6.0));
        let after = |mut speed: Vec3, asked, seconds: f32, dt: f32| {
            for _ in 0..(seconds / dt).round() as u32 {
                speed = on_ice(speed, asked, dt);
            }
            speed.z
        };
        // The same at 30 and at 144 frames per second
        assert!((after(still, ahead, 1.0, 1.0 / 30.0) - after(still, ahead, 1.0, 1.0 / 144.0)).abs() < 1e-2);
        assert!((3.0..5.0).contains(&after(still, ahead, 1.0, 1.0 / 60.0)));
        assert!(after(ahead, still, 1.0, 1.0 / 60.0) > 1.5, "slides on without the keys");
    }
}
