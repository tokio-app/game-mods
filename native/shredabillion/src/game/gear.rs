//! What viewers hand the player and take away: the tools, the jetpack and the drones.
//!
//! The game works out what the player has from what they bought: a set of keys (`StatService._unlocks`) and
//! its numbers. Ours go over it until the vault is loaded again, so nothing is bought or lost for good.

use super::player::{select, tool, HANDS};
use super::Scene;
use std::cell::RefCell;
use tokio_mod_core::protocol::{not_now, Done, Reply};
use tokio_mod_core::runtime::{array_items, array_len, class, field, method, string, unbox_bool, Class, Field, Obj};

#[derive(Clone, Copy)]
enum Kind {
    /// By its unlock key, with its ToolId when it's a tool.
    Key(&'static str, Option<i32>),
    /// By how many there are.
    Drones,
}

/// Something of the player's, with the actions that hand it over and take it away.
struct Gear {
    on: &'static str,
    off: &'static str,
    kind: Kind,
}

const GEAR: [Gear; 5] = [
    Gear { on: "bucket_on", off: "bucket_off", kind: Kind::Key("tool.bucket", Some(1)) },
    Gear { on: "shovel_on", off: "shovel_off", kind: Kind::Key("tool.shovel", Some(2)) },
    Gear { on: "vacuum_on", off: "vacuum_off", kind: Kind::Key("tool.vacuum", Some(3)) },
    Gear { on: "jetpack_on", off: "jetpack_off", kind: Kind::Key("move.jetpack", None) },
    Gear { on: "drones_on", off: "drones_off", kind: Kind::Drones },
];

// The drones a player without any gets
const FLEET: f64 = 4.0;

pub fn actions() -> impl Iterator<Item = &'static str> {
    GEAR.iter().flat_map(|gear| [gear.on, gear.off])
}

/// Whether an action hands the player something.
pub fn gives(id: &str) -> bool {
    GEAR.iter().any(|gear| gear.on == id)
}

/// Which piece of gear an action is about, and whether it hands it over.
fn find(id: &str) -> Option<(usize, bool)> {
    let on = GEAR.iter().position(|gear| gear.on == id).map(|i| (i, true));
    on.or_else(|| GEAR.iter().position(|gear| gear.off == id).map(|i| (i, false)))
}

/// What viewers said last about each, for one player: another vault has another.
#[derive(Default)]
struct Said {
    player: usize,
    each: [Option<bool>; GEAR.len()],
}

thread_local! {
    static SAID: RefCell<Said> = RefCell::default();
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(scene: &Scene, id: &str) -> Result<bool, Reply> {
    match find(id) {
        Some((index, on)) => switch(scene, index, on).map(|()| true),
        None => Ok(false),
    }
}

fn switch(scene: &Scene, index: usize, on: bool) -> Done {
    if has(scene, GEAR[index].kind)? == on {
        return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
    }
    SAID.with_borrow_mut(|said| {
        if said.player != scene.player as usize {
            *said = Said { player: scene.player as usize, ..Said::default() };
        }
        said.each[index] = Some(on);
    });
    // What they bought anew, then ours over it
    let stats = stats(scene)?;
    method!("Game.Progression", "StatService", "Recalculate", 0)?.call(stats, &mut [])?;
    apply(scene)?;
    Ok(tell(stats)?)
}

fn has(scene: &Scene, kind: Kind) -> Result<bool, String> {
    match kind {
        Kind::Key(key, _) => {
            let has = method!("Game.Progression", "StatService", "HasUnlock", 1)?;
            unbox_bool(has.call(stats(scene)?, &mut [string(key)])?)
        }
        Kind::Drones => Ok(unsafe { *drones(scene)? } > 0.0),
    }
}

fn drones(scene: &Scene) -> Result<*mut f64, String> {
    stat(scene, field!("Game.Core", "StatId", "DroneCount")?)
}

/// Whether anything is over the game's own.
pub fn any() -> bool {
    SAID.with_borrow(|said| said.each.iter().any(Option::is_some))
}

/// Puts what viewers said over what the game worked out, right after it did.
pub fn apply(scene: &Scene) -> Result<(), String> {
    let each = SAID.with_borrow_mut(|said| {
        // Another vault: its player has what they bought
        if said.player != scene.player as usize {
            *said = Said::default();
        }
        said.each
    });
    let stats = stats(scene)?;
    let mut changed = false;
    for (gear, on) in GEAR.iter().zip(each) {
        let Some(on) = on else { continue };
        if has(scene, gear.kind)? == on {
            continue;
        }
        match gear.kind {
            Kind::Key(key, _) => {
                let keys: Obj = field!("Game.Progression", "StatService", "_unlocks")?.get(stats);
                let change = Class::of(keys).method(if on { "Add" } else { "Remove" }, 1, &[])?;
                change.call(keys, &mut [string(key)])?;
            }
            Kind::Drones => unsafe { *drones(scene)? = if on { FLEET } else { 0.0 } },
        }
        changed = true;
    }
    if changed {
        tell(stats)?;
    }
    // Out of their hands too
    let active = tool(scene)?;
    let gone = |gear: &Gear| matches!(gear.kind, Kind::Key(_, Some(tool)) if tool == active);
    if GEAR.iter().zip(each).any(|(gear, on)| on == Some(false) && gone(gear)) {
        select(scene, HANDS)?;
    }
    Ok(())
}

pub fn stats(scene: &Scene) -> Result<Obj, String> {
    scene.service(class!("Game.Core", "IStatService")?)
}

/// Where the game keeps one of its numbers (StatId), good within the frame.
pub fn stat(scene: &Scene, id: Field) -> Result<*mut f64, String> {
    let values: Obj = field!("Game.Progression", "StatService", "_values")?.get(stats(scene)?);
    let index = id.get_static::<i32>() as usize;
    if index >= array_len(values) {
        return Err(format!("The game has no stat {index}"));
    }
    Ok(array_items::<f64>(values).wrapping_add(index))
}

/// Has the game read its numbers and keys again (StatService.Changed).
pub fn tell(stats: Obj) -> Result<(), String> {
    let changed: Obj = field!("Game.Progression", "StatService", "Changed")?.get(stats);
    if !changed.is_null() {
        Class::of(changed).method("Invoke", 0, &[])?.call(changed, &mut [])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_of_gear_goes_on_and_off() {
        assert_eq!(actions().count(), 2 * GEAR.len());
        assert_eq!((find("vacuum_on"), find("vacuum_off"), find("vacuum")), (Some((2, true)), Some((2, false)), None));
        assert!(gives("vacuum_on") && !gives("vacuum_off"));
    }
}
