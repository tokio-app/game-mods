//! The effects that last some seconds, and the spin. One sent while it runs adds its seconds (a spin,
//! its turn). They run on game time, so a pause holds them, and go with the vault they started in.

use super::gear::{stat, stats, tell};
use super::player::{others, select, tool, HANDS};
use super::view::View;
use super::{unknown, Scene};
use std::cell::RefCell;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, method, unbox_bool, Field, Obj};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity;

/// A number the game goes by, which it works out again whenever a skill, a setting or a boost changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stat {
    // The player's own (PlayerController)
    Walk,
    Jump,
    Gravity,
    /// How fast they get up to speed, and how fast they stop.
    Grip,
    Brakes,
    Mouse,
    Stick,
    /// The width of the view, in degrees.
    View,
    // The tools' (StatService)
    Bag,
    HandGrab,
    HandSpeed,
    BucketGrab,
    BucketSpeed,
    ShovelGrab,
    ShovelWidth,
    VacuumGrab,
}

use Stat::*;

const STATS: [Stat; 16] = [
    Walk,
    Jump,
    Gravity,
    Grip,
    Brakes,
    Mouse,
    Stick,
    View,
    Bag,
    HandGrab,
    HandSpeed,
    BucketGrab,
    BucketSpeed,
    ShovelGrab,
    ShovelWidth,
    VacuumGrab,
];

/// Where a stat is: a field of the player's, or a slot of the stats' own array.
enum Place {
    Player(Obj, Field),
    Slot(*mut f64),
}

impl Place {
    fn get(&self) -> f64 {
        match self {
            Place::Player(player, field) => f64::from(field.get::<f32>(*player)),
            Place::Slot(slot) => unsafe { **slot },
        }
    }

    fn set(&self, value: f64) {
        match self {
            Place::Player(player, field) => field.set(*player, value as f32),
            Place::Slot(slot) => unsafe { **slot = value },
        }
    }
}

impl Stat {
    fn place(self, scene: &Scene) -> Result<Place, String> {
        let player = |field: Result<Field, String>| Ok(Place::Player(scene.player, field?));
        let slot = |id: Result<Field, String>| Ok(Place::Slot(stat(scene, id?)?));
        match self {
            Walk => player(field!("Game.Player", "PlayerController", "moveSpeed")),
            Jump => player(field!("Game.Player", "PlayerController", "jumpHeight")),
            Gravity => player(field!("Game.Player", "PlayerController", "gravity")),
            Grip => player(field!("Game.Player", "PlayerController", "groundAcceleration")),
            Brakes => player(field!("Game.Player", "PlayerController", "groundDeceleration")),
            Mouse => player(field!("Game.Player", "PlayerController", "mouseSens")),
            Stick => player(field!("Game.Player", "PlayerController", "padSens")),
            View => player(field!("Game.Player", "PlayerController", "baseFov")),
            Bag => slot(field!("Game.Core", "StatId", "BagCapacity")),
            HandGrab => slot(field!("Game.Core", "StatId", "HandGrab")),
            HandSpeed => slot(field!("Game.Core", "StatId", "HandPickupRate")),
            BucketGrab => slot(field!("Game.Core", "StatId", "BucketScoop")),
            BucketSpeed => slot(field!("Game.Core", "StatId", "BucketPickupRate")),
            ShovelGrab => slot(field!("Game.Core", "StatId", "ShovelItems")),
            ShovelWidth => slot(field!("Game.Core", "StatId", "ShovelRadius")),
            VacuumGrab => slot(field!("Game.Core", "StatId", "VacuumRate")),
        }
    }
}

pub struct Effect {
    pub id: &'static str,
    stats: &'static [(Stat, f64)],
}

const fn effect(id: &'static str, stats: &'static [(Stat, f64)]) -> Effect {
    Effect { id, stats }
}

pub const EFFECTS: &[Effect] = &[
    effect("fly", &[]),
    effect("slow_walk", &[(Walk, 0.4)]),
    // Every way is the other way, with the keys or a controller
    effect("reverse_controls", &[(Walk, -1.0)]),
    effect("reverse_look", &[(Mouse, -1.0), (Stick, -1.0)]),
    effect("freeze", &[(Walk, 0.0), (Jump, 0.0)]),
    effect("high_jump", &[(Jump, 5.0)]),
    effect("low_gravity", &[(Gravity, 0.25)]),
    effect("slippery", &[(Grip, 0.07), (Brakes, 0.03)]),
    effect("jumping", &[]),
    effect(
        "super_collect",
        &[
            (HandGrab, 5.0),
            (HandSpeed, 2.0),
            (BucketGrab, 5.0),
            (BucketSpeed, 2.0),
            (ShovelGrab, 5.0),
            (ShovelWidth, 1.5),
            (VacuumGrab, 5.0),
        ],
    ),
    // Bills over its own size stay in it afterwards
    effect("big_bag", &[(Bag, 5.0)]),
    // Bills already in it stay: the bag is only full until it ends
    effect("tiny_bag", &[(Bag, 0.1)]),
    effect("bare_hands", &[]),
    effect("tool_jam", &[]),
    effect("upside_down", &[]),
    effect("tunnel_vision", &[(View, 0.3)]),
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
    fn factor(&self, stat: Stat) -> Option<f64> {
        let on = EFFECTS.iter().zip(self.0).filter(|(_, on)| *on);
        on.flat_map(|(e, _)| e.stats).filter(|(s, _)| *s == stat).map(|(_, factor)| *factor).reduce(|a, b| a * b)
    }
}

/// A stat while an effect changes it: what it is without us, and what we wrote.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Changed {
    own: f64,
    ours: f64,
}

/// The game's own number, from what's there now: anything but ours is one it worked out anew.
fn own(now: f64, changed: Option<Changed>) -> f64 {
    match changed {
        Some(c) if (now - c.ours).abs() <= c.ours.abs() * 1e-6 => c.own,
        _ => now,
    }
}

#[derive(Default)]
struct Effects {
    // The player they run on, compared only: another vault has another
    player: usize,
    timers: [Timer; EFFECTS.len()],
    // Degrees still to turn
    spin: f32,
    // Game time of the last tick
    last: f64,
    stats: [Option<Changed>; STATS.len()],
    // What bare hands took out of them
    tool: Option<i32>,
    // Whether it's us who have the player fly
    wings: bool,
    view: View,
}

impl Effects {
    /// Nothing on, and nothing left to put back.
    fn idle(&self) -> bool {
        self.spin <= 0.0
            && !self.timers.iter().any(Timer::on)
            && self.stats.iter().all(Option::is_none)
            && self.tool.is_none()
            && !self.wings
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
        Some(scene) if STATE.with_borrow(|state| state.player == scene.player as usize) => scene,
        // The vault is gone, and everything the effects changed with it
        _ => {
            STATE.take();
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
            numbers(&scene, &on, &mut state.stats),
            hands(&scene, &on, &mut state.tool),
            wings(&scene, &on, &mut state.wings),
            if blocked { Ok(()) } else { body(&scene, &on, dt, &mut state.spin) },
            state.view.tick(&on, now, dt, blocked),
        ];
        done.into_iter().collect()
    })
}

/// The view's part, once the game has placed the camera.
pub fn late_tick() -> Result<(), String> {
    STATE.with_borrow_mut(|state| if state.view.turns() { state.view.turn(state.player as Obj) } else { Ok(()) })
}

fn numbers(scene: &Scene, on: &On, changed: &mut [Option<Changed>; STATS.len()]) -> Result<(), String> {
    let mut tools = false;
    for (stat, changed) in STATS.into_iter().zip(changed) {
        let factor = on.factor(stat);
        if factor.is_none() && changed.is_none() {
            continue;
        }
        let place = stat.place(scene)?;
        let now = place.get();
        let own = own(now, *changed);
        let new = factor.map(|factor| Changed { own, ours: own * factor });
        let value = new.map_or(own, |c| c.ours);
        *changed = new;
        if value != now {
            place.set(value);
            tools |= matches!(place, Place::Slot(_));
        }
    }
    if tools {
        tell(stats(scene)?)?;
    }
    Ok(())
}

fn hands(scene: &Scene, on: &On, before: &mut Option<i32>) -> Result<(), String> {
    if on.is("tool_jam") {
        method!("Game.Tools", "ToolService", "ClaimPrimaryPress", 0)?.call(scene.tools()?, &mut [])?;
    }
    if on.is("bare_hands") {
        let active = tool(scene)?;
        if active != HANDS {
            *before = Some(active);
            select(scene, HANDS)?;
        }
    } else if let Some(tool) = before.take() {
        select(scene, tool)?;
    }
    Ok(())
}

/// The player's own fly mode, the one the jetpack uses.
fn wings(scene: &Scene, on: &On, ours: &mut bool) -> Result<(), String> {
    let fly = |mut yes: bool| -> Result<(), String> {
        method!("Game.Player", "PlayerController", "set_Flying", 1)?.call(scene.player, &mut [arg(&mut yes)])?;
        Ok(())
    };
    if on.is("fly") {
        let flying = method!("Game.Player", "PlayerController", "get_Flying", 0)?.call(scene.player, &mut [])?;
        if !unbox_bool(flying)? {
            fly(true)?;
            *ours = true;
        }
    } else if std::mem::take(ours) {
        fly(false)?;
    }
    Ok(())
}

// A press of the jump key a moment ago, in seconds
const PRESSED: f32 = 0.1;

fn body(scene: &Scene, on: &On, dt: f32, spin: &mut f32) -> Result<(), String> {
    if on.is("jumping") {
        field!("Game.Player", "PlayerController", "jumpBufferTimer")?.set(scene.player, PRESSED);
    }
    let mut step = spin.min(SPIN * dt);
    if step > 0.0 {
        *spin -= step;
        method!("Game.Player", "PlayerController", "AddLook", 2)?
            .call(scene.player, &mut [arg(&mut step), arg(&mut 0f32)])?;
    }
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
        assert_eq!(on(&["slow_walk"]).factor(Walk), Some(0.4));
        assert_eq!(on(&["slow_walk", "reverse_controls"]).factor(Walk), Some(-0.4));
        assert_eq!(on(&["slow_walk", "freeze"]).factor(Walk), Some(0.0));
        assert_eq!(on(&["slow_walk"]).factor(Bag), None);
    }

    #[test]
    fn a_number_the_game_works_out_anew_is_its_own() {
        let changed = Some(Changed { own: 5.0, ours: 2.0 });
        assert_eq!(own(2.0, changed), 5.0);
        // The player bought a faster walk meanwhile
        assert_eq!(own(6.0, changed), 6.0);
        assert_eq!(own(5.0, None), 5.0);
        // Frozen: ours is 0, and only 0 is ours
        let frozen = Some(Changed { own: 5.0, ours: 0.0 });
        assert_eq!((own(0.0, frozen), own(5.0, frozen)), (5.0, 5.0));
        // As a float of the game's holds it
        let third = Some(Changed { own: 80.0, ours: 80.0 / 3.0 });
        assert_eq!(own(f64::from((80.0f64 / 3.0) as f32), third), 80.0);
    }
}
