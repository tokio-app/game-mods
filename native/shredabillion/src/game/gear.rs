//! What viewers hand the player and take away: the tools, the jetpack and the drones.
//!
//! The game works out what the player has from what they bought: a set of keys (`StatService._unlocks`) and
//! its numbers. Ours go over it until the vault is loaded again, or for some seconds, so nothing is bought or lost
//! for good.

use super::player::{select, tool, HANDS};
use super::Scene;
use std::cell::RefCell;
use std::sync::OnceLock;
use tokio_mod_core::lent::{self, Said, WAYS};
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{not_now, Reply};
use tokio_mod_core::runtime::{array_items, array_len, class, field, method, string, unbox_bool, Class, Field, Obj};
use tokio_mod_core::unity;

#[derive(Clone, Copy)]
enum Kind {
    /// By its unlock key, with its ToolId when it's a tool.
    Key(&'static str, Option<i32>),
    /// By how many there are.
    Drones,
}

/// The player's gear, by what its actions start with.
const GEAR: [(&str, Kind); 5] = [
    ("bucket", Kind::Key("tool.bucket", Some(1))),
    ("shovel", Kind::Key("tool.shovel", Some(2))),
    ("vacuum", Kind::Key("tool.vacuum", Some(3))),
    ("jetpack", Kind::Key("move.jetpack", None)),
    ("drones", Kind::Drones),
];

// The drones a player without any gets
const FLEET: f64 = 4.0;

type Each = [Said; GEAR.len()];

thread_local! {
    // What viewers said about each, for one player, compared only: another vault has another
    static SAID: RefCell<(usize, Each)> = RefCell::default();
}

/// The actions that hand something over or take it away, and whether each takes an amount: its seconds.
pub fn actions() -> &'static [(String, bool)] {
    static IDS: OnceLock<Vec<(String, bool)>> = OnceLock::new();
    IDS.get_or_init(|| lent::actions(GEAR.map(|(name, _)| name)))
}

fn find(id: &str) -> Option<usize> {
    actions().iter().position(|(action, _)| action == id)
}

/// Whether an action hands the player something.
pub fn gives(id: &str) -> bool {
    find(id).is_some_and(|at| WAYS[at % WAYS.len()].1)
}

/// Another vault's player has what they bought.
fn said(scene: &Scene) -> Each {
    SAID.with_borrow_mut(|said| {
        if said.0 != scene.player as usize {
            *said = (scene.player as usize, Each::default());
        }
        said.1
    })
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(scene: &Scene, id: &str, seconds: i32) -> Result<bool, Reply> {
    let Some(at) = find(id) else { return Ok(false) };
    let ((_, kind), (_, on, timed)) = (GEAR[at / WAYS.len()], WAYS[at % WAYS.len()]);
    let mut each = said(scene);
    let one = &mut each[at / WAYS.len()];
    if !one.changes(has(scene, kind)?, on, timed) {
        return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
    }
    one.say(on, timed.then_some((f64::from(unity::time()?), f64::from(seconds))));
    settle(scene, each)?;
    if let (true, Kind::Key(_, Some(tool))) = (on, kind) {
        select(scene, tool)?;
    }
    Ok(true)
}

/// Has the game work out what the player bought again, and puts what viewers said over it.
fn settle(scene: &Scene, each: Each) -> Result<(), String> {
    SAID.set((scene.player as usize, each));
    let stats = stats(scene)?;
    method!("Game.Progression", "StatService", "Recalculate", 0)?.call(stats, &mut [])?;
    apply(scene, each)?;
    tell(stats)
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

/// What's lent or taken for now, and the seconds each has left.
pub fn running(now: f64) -> Vec<(&'static str, Left)> {
    SAID.with_borrow(|(_, each)| {
        let lent = each.iter().enumerate().filter_map(|(at, said)| {
            let (way, left) = said.left(now)?;
            Some((actions()[at * WAYS.len() + way].0.as_str(), Left::Seconds(left)))
        });
        lent.collect()
    })
}

/// Whether anything is over the game's own.
pub fn any() -> bool {
    SAID.with_borrow(|(_, each)| each.iter().any(|said| said.has().is_some()))
}

/// On every frame while there is: ends what was said for now, and puts the rest over what the game worked out, right
/// after it did.
pub fn tick(scene: &Scene) -> Result<(), String> {
    let (now, mut each) = (f64::from(unity::time()?), said(scene));
    if each.iter_mut().fold(false, |over, said| said.over(now) | over) {
        return settle(scene, each);
    }
    apply(scene, each)
}

fn apply(scene: &Scene, each: Each) -> Result<(), String> {
    let stats = stats(scene)?;
    let mut changed = false;
    for ((_, kind), said) in GEAR.iter().zip(&each) {
        let Some(on) = said.has() else { continue };
        if has(scene, *kind)? == on {
            continue;
        }
        match kind {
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
    let held = GEAR.iter().find(|(_, kind)| matches!(kind, Kind::Key(_, Some(tool)) if *tool == active));
    if let Some((_, kind)) = held {
        if !has(scene, *kind)? {
            select(scene, HANDS)?;
        }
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
    fn each_piece_of_gear_has_its_four_actions() {
        assert_eq!(actions().len(), 4 * GEAR.len());
        assert!(gives("vacuum_on") && gives("drones_lend") && !gives("vacuum_off") && !gives("jetpack_take"));
        assert!(!gives("vacuum") && find("bills").is_none());
    }
}
