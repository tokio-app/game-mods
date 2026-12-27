//! The game's own surprises, on demand: its boosts, the vault's events, a jammed shredder and more money
//! than the player asked for.

use super::Scene;
use std::cell::Cell;
use std::ptr::null_mut;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, class, field, method, read_string, unbox, unbox_bool, Obj};
use tokio_mod_core::unity;

/// The boosts, by the game's kind (BoostKind), for so many seconds each. Its BottomlessBag (6) is left out:
/// it only ever triples the bag, and `big_bag` does more. It names three more that it has no content for:
/// AutoCollect, Flight and MagnetStorm.
pub const BOOSTS: &[(&str, i32)] =
    &[("double_money", 0), ("double_speed", 1), ("golden_touch", 5), ("time_warp", 7), ("frenzy", 8)];

/// An event of the vault, by the game's kind (VaultEventKind). The timed ones last what they're given. Its
/// GoldFever (4) is never possible in this vault (`FeverPossible`).
pub struct Event {
    pub id: &'static str,
    kind: u8,
    pub timed: bool,
}

pub const EVENTS: &[Event] = &[
    Event { id: "golden_pallet", kind: 2, timed: false },
    Event { id: "overdrive", kind: 3, timed: true },
    Event { id: "golden_minute", kind: 5, timed: true },
    Event { id: "jackpot_crate", kind: 6, timed: false },
    Event { id: "flash_sale", kind: 7, timed: true },
];

/// Starts a boost or an event of the vault. False when the id is neither.
pub fn start(scene: &Scene, id: &str, seconds: i32) -> Result<bool, Reply> {
    if let Some((_, kind)) = BOOSTS.iter().find(|b| b.0 == id) {
        boost(scene, *kind, seconds as f32)?;
        return Ok(true);
    }
    match EVENTS.iter().find(|e| e.id == id) {
        Some(event) => event_now(scene, event, seconds as f32).map(|()| true),
        None => Ok(false),
    }
}

/// With the power the game gives it. One that's on lasts longer.
fn boost(scene: &Scene, mut kind: i32, mut seconds: f32) -> Result<(), String> {
    let content = method!("Game.Core", "GameContent", "get_Instance", 0)?.call(null_mut(), &mut [])?;
    let def = method!("Game.Stream", "StreamActions", "Def", 2)?.call(null_mut(), &mut [content, arg(&mut kind)])?;
    if def.is_null() {
        return Err(format!("The game has no boost {kind}"));
    }
    let mut power: f32 = field!("Game.Core", "BoostDef", "basePower")?.get(def);
    seconds += left(scene, kind)?;
    method!("Game.Live", "BoostService", "Activate", 3)?.call(
        scene.service(class!("Game.Core", "IBoostService")?)?,
        &mut [arg(&mut kind), arg(&mut seconds), arg(&mut power)],
    )?;
    Ok(())
}

/// A boost that's on (ActiveBoost).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Active {
    kind: i32,
    remaining: f32,
    duration: f32,
    power: f32,
}

/// The seconds a boost still has, 0 when it's off.
fn left(scene: &Scene, kind: i32) -> Result<f32, String> {
    let boosts = scene.service(class!("Game.Core", "IBoostService")?)?;
    let active: Obj = field!("Game.Live", "BoostService", "_active")?.get(boosts);
    let class = tokio_mod_core::runtime::Class::of(active);
    let items: Obj = class.field("_items")?.get(active);
    let size: i32 = class.field("_size")?.get(active);
    let active =
        unsafe { std::slice::from_raw_parts(tokio_mod_core::runtime::array_items::<Active>(items), size as usize) };
    Ok(active.iter().find(|b| b.kind == kind).map_or(0.0, |b| b.remaining))
}

fn vault_events(scene: &Scene) -> Result<Obj, String> {
    scene.service(class!("Game.Core", "IVaultEvents")?)
}

fn event_now(scene: &Scene, event: &Event, mut seconds: f32) -> Done {
    if !scene.hosts()? {
        return Err(not_now("Only the host's game has events."));
    }
    let events = vault_events(scene)?;
    let on: u8 = unbox(method!("Game.Events", "VaultEventService", "get_Current", 0)?.call(events, &mut [])?)?;
    if on != 0 {
        return Err(busy("Another event is on."));
    }
    let mut kind = event.kind;
    let started = if event.timed {
        // 0 is the game's own strength for it
        let mut strength = 0f32;
        method!("Game.Events", "VaultEventService", "TriggerFor", 3)?
            .call(events, &mut [arg(&mut kind), arg(&mut seconds), arg(&mut strength)])?
    } else {
        method!("Game.Events", "VaultEventService", "Trigger", 1)?.call(events, &mut [arg(&mut kind)])?
    };
    if !unbox_bool(started)? {
        let why =
            method!("Game.Events", "VaultEventService", "ExpansionBlocked", 1)?.call(events, &mut [arg(&mut kind)])?;
        return Err(not_now(read_string(why).unwrap_or_else(|| "The vault has no place for it now.".into())));
    }
    Ok(())
}

thread_local! {
    // The game's time when our jam ends
    static JAMMED: Cell<f32> = const { Cell::new(0.0) };
}

/// The shredder takes nothing for so many seconds. More add to the ones left.
pub fn jam(scene: &Scene, seconds: i32) -> Done {
    if !scene.hosts()? {
        return Err(not_now("Only the host's game can jam the shredder."));
    }
    let mut now = unity::time()?;
    let mut seconds = seconds as f32 + (JAMMED.get() - now).max(0.0);
    method!("Game.Stream", "StreamActions", "Jam", 2)?
        .call(scene.viewers()?, &mut [arg(&mut seconds), arg(&mut now)])?;
    JAMMED.set(now + seconds);
    Ok(())
}

/// Our jam, and the seconds it has left. The game shows its boosts' and events' own.
pub fn running(now: f64) -> Option<(&'static str, Left)> {
    let left = f64::from(JAMMED.get()) - now;
    (left > 0.0).then_some(("jam", Left::Seconds(left)))
}

/// Ends our jam: the game itself only counts it in its stream runs.
pub fn tick() -> Result<(), String> {
    if JAMMED.get() <= 0.0 {
        return Ok(());
    }
    let Some(scene) = Scene::find()? else {
        JAMMED.set(0.0);
        return Ok(());
    };
    let mut now = unity::time()?;
    method!("Game.Stream", "StreamActions", "Tick", 1)?.call(scene.viewers()?, &mut [arg(&mut now)])?;
    if now > JAMMED.get() {
        JAMMED.set(0.0);
    }
    Ok(())
}

/// Bills come down over the player.
pub fn avalanche(scene: &Scene, bills: i32) -> Done {
    if !scene.hosts()? {
        return Err(not_now("Only the host's game can move the money."));
    }
    let (mut bills, mut radius) = (f64::from(bills), 0f32);
    method!("Game.Stream", "StreamActions", "Avalanche", 2)?
        .call(scene.viewers()?, &mut [arg(&mut bills), arg(&mut radius)])?;
    Ok(())
}

/// One of the game's boost bills appears near the player, to be caught.
pub fn boost_bill(scene: &Scene) -> Done {
    let mut far = false;
    let boosts = scene.service(class!("Game.Core", "IBoostService")?)?;
    let there = method!("Game.Live", "BoostService", "DevSpawnOrb", 1)?.call(boosts, &mut [arg(&mut far)])?;
    if !unbox_bool(there)? {
        return Err(busy("There's no room for another boost bill."));
    }
    Ok(())
}
