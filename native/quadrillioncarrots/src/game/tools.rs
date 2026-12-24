//! The game's tools: which ones the player has, as viewers have it, and what one of them does to the player.
//!
//! What viewers hand over or take away lasts until the save is loaded again. The game saves what's unlocked,
//! so ours is over it only while the game reads which tool the player picks (`picking`, `picked`): what they
//! bought stays theirs, and nothing is bought for them. A tool in hand works, unlocked or not.

use super::timed::{self, On};
use super::{its, player, taking, Scene};
use std::cell::RefCell;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, class, field, list_items, method, string, Class, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// The game's ToolType
pub const HANDS: i32 = 0;
const AIR_STRIKE: i32 = 4;

/// A tool viewers hand over and take away, and the actions that do.
struct Lent {
    kind: i32,
    on: &'static str,
    off: &'static str,
}

const LENT: [Lent; 7] = [
    Lent { kind: 1, on: "fork_on", off: "fork_off" },
    Lent { kind: 6, on: "rake_on", off: "rake_off" },
    Lent { kind: 2, on: "vacuum_on", off: "vacuum_off" },
    Lent { kind: 3, on: "grenades_on", off: "grenades_off" },
    Lent { kind: 7, on: "boomerang_on", off: "boomerang_off" },
    Lent { kind: AIR_STRIKE, on: "air_strike_on", off: "air_strike_off" },
    Lent { kind: 8, on: "beacon_on", off: "beacon_off" },
];

/// What viewers said last about each of them.
type Each = [Option<bool>; LENT.len()];

thread_local! {
    // In one world, compared only: loaded again, the player has what they bought
    static SAID: RefCell<(usize, Each)> = const { RefCell::new((0, [None; LENT.len()])) };
    // The tools whose lock is ours while the game reads the player's pick, and what it was
    static OURS: RefCell<Vec<(Obj, u8)>> = const { RefCell::new(Vec::new()) };
}

pub fn actions() -> impl Iterator<Item = &'static str> {
    LENT.iter().flat_map(|lent| [lent.on, lent.off])
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(scene: &Scene, id: &str) -> Result<bool, Reply> {
    let Some(index) = LENT.iter().position(|lent| lent.on == id || lent.off == id) else { return Ok(false) };
    let (kind, on) = (LENT[index].kind, LENT[index].on == id);
    if has(tool(scene, kind)?, &said(scene))? == on {
        return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
    }
    SAID.with_borrow_mut(|(_, each)| each[index] = Some(on));
    if on {
        select(scene, kind)?;
    } else if self::kind(in_hand(scene)?)? == kind {
        select(scene, HANDS)?;
    }
    Ok(true)
}

/// Another of the player's tools in hand.
pub fn random_tool(scene: &Scene) -> Done {
    let (each, now) = (said(scene), in_hand(scene)?);
    let mut others = Vec::new();
    for tool in all(selector(scene)?)? {
        if tool != now && has(tool, &each)? {
            others.push(kind(tool)?);
        }
    }
    if others.is_empty() {
        return Err(not_now("The player has no other tool."));
    }
    Ok(select(scene, unity::pick(&others))?)
}

fn said(scene: &Scene) -> Each {
    SAID.with_borrow_mut(|said| {
        if said.0 != scene.world as usize {
            *said = (scene.world as usize, Each::default());
        }
        said.1
    })
}

/// Whether the player can pick a tool: what viewers said last about it, or what the game has.
fn has(tool: Obj, each: &Each) -> Result<bool, String> {
    Ok(ours(kind(tool)?, each).unwrap_or(unlocked()?.get::<u8>(tool) != 0))
}

fn ours(kind: i32, each: &Each) -> Option<bool> {
    LENT.iter().zip(each).find(|(lent, _)| lent.kind == kind).and_then(|(_, on)| *on)
}

fn unlocked() -> Result<tokio_mod_core::runtime::Field, String> {
    field!("QuadrillionCarrots", "Tool", "_isUnlocked")
}

/// Right before the game reads which tool the player picks (ToolSelector.Update): the ones they can are the
/// ones viewers left them, and none with bare hands.
pub fn picking(selector: Obj) -> Result<(), String> {
    let bare = timed::is_on("bare_hands");
    if !bare && SAID.with_borrow(|(_, each)| each.iter().all(Option::is_none)) {
        return Ok(());
    }
    let Some(scene) = Scene::find()? else { return Ok(()) };
    let each = said(&scene);
    for tool in all(selector)? {
        let kind = kind(tool)?;
        let ours = if bare && kind != HANDS { Some(false) } else { ours(kind, &each) };
        if let Some(ours) = ours {
            let was = unlocked()?.get(tool);
            OURS.with_borrow_mut(|changed| changed.push((tool, was)));
            unlocked()?.set(tool, u8::from(ours));
        }
    }
    Ok(())
}

/// Right after: what's unlocked is the game's own again.
pub fn picked() -> Result<(), String> {
    for (tool, was) in OURS.take() {
        unlocked()?.set(tool, was);
    }
    Ok(())
}

fn selector(scene: &Scene) -> Result<Obj, String> {
    Ok(its!(scene.world, "Tools")?.get(scene.world))
}

/// Every tool the game has. It makes them with the world, the ones still to be bought too.
fn all(selector: Obj) -> Result<Vec<Obj>, String> {
    list_items(field!("QuadrillionCarrots", "ToolSelector", "<All>k__BackingField")?.get(selector))
}

fn kind(tool: Obj) -> Result<i32, String> {
    Ok(field!("QuadrillionCarrots", "Tool", "_type")?.get(tool))
}

/// The player's tool of a type.
pub fn tool(scene: &Scene, wanted: i32) -> Result<Obj, String> {
    for tool in all(selector(scene)?)? {
        if kind(tool)? == wanted {
            return Ok(tool);
        }
    }
    Err(format!("The player has no tool of type {wanted}"))
}

fn in_hand(scene: &Scene) -> Result<Obj, String> {
    let selector = selector(scene)?;
    let index: i32 = field!("QuadrillionCarrots", "ToolSelector", "_selectedIndex")?.get(selector);
    all(selector)?.get(index as usize).copied().ok_or_else(|| "The player has no tool in hand".into())
}

/// Puts a tool in the player's hands, by its place in the game's list: it takes a locked one too.
fn select(scene: &Scene, wanted: i32) -> Result<(), String> {
    let selector = selector(scene)?;
    for (index, tool) in all(selector)?.into_iter().enumerate() {
        if kind(tool)? == wanted {
            taking!(selector, "Int32")?.call(selector, &mut [arg(&mut (index as i32))])?;
        }
    }
    Ok(())
}

// Seconds the tools cool down for while they're jammed, anew on every frame
const JAM: f64 = 0.25;

/// The tool the player put away for a viewer (`bare_hands`), by its type.
#[derive(Default)]
pub struct Away(Option<i32>);

impl Away {
    pub fn idle(&self) -> bool {
        self.0.is_none()
    }

    pub fn tick(&mut self, scene: &Scene, on: &On, now: f64) -> Result<(), String> {
        if on.is("tool_jam") {
            let ready = field!("QuadrillionCarrots", "Tool", "_cooldownEndsAt")?;
            for tool in all(selector(scene)?)? {
                ready.set(tool, ready.get::<f64>(tool).max(now + JAM));
            }
        }
        if on.is("bare_hands") {
            let kind = kind(in_hand(scene)?)?;
            if kind != HANDS {
                self.0 = Some(kind);
                select(scene, HANDS)?;
            }
        } else if let Some(kind) = self.0.take() {
            // Unless viewers took it away meanwhile
            if has(tool(scene, kind)?, &said(scene))? {
                select(scene, kind)?;
            }
        }
        Ok(())
    }
}

// Metres over the player that have to be clear: the plane flies over the highest ground on its way
const SKY: f32 = 80.0;
// How much of the plane's speed the bombs keep. The game's come in on a slant, and around the fields they
// hit walls nobody sees, high up: ours fall straight down
const FORWARD: f32 = 0.0;

/// A plane bombs the ground the player stands on, with the game's own air strike: the bombs throw the
/// player, and carrots out of the ground.
pub fn air_strike(scene: &Scene) -> Done {
    let feet = player::feet(scene.player)?;
    let strike = tool(scene, AIR_STRIKE)?;
    let number = |name: &str| Class::of(strike).field(name).map(|field| field.get::<f32>(strike));
    let object = |name: &str| Class::of(strike).field(name).map(|field| field.get::<Obj>(strike));
    // The bombs would go off on the roof
    if unity::raycast_solid(feet.add(UP.scale(2.0)), UP, SKY)?.is_some() {
        return Err(busy("There's a roof over the player."));
    }
    let plane = class!("UnityEngine", "GameObject")?.new_object();
    method!("UnityEngine", "GameObject", ".ctor", 1, "String")?.call(plane, &mut [string("Tokio's air strike")])?;
    let run = method!("UnityEngine", "GameObject", "AddComponent", 1, "Type")?
        .call(plane, &mut [class!("QuadrillionCarrots", "AirStrikeRun")?.type_object()])?;
    let mut way = player::any_way();
    // The line starts a way ahead of the place it's given, and the bombs fall evenly along it, both in radii
    // of a blast: one of the middle ones, on the player
    let stats: Obj = field!("QuadrillionCarrots", "Tool", "_stats")?.get(strike);
    let ahead: f32 = field!("QuadrillionCarrots", "ToolStats", "StrikeStartOffset")?.get(stats);
    let apart: f32 = field!("QuadrillionCarrots", "ToolStats", "BombSpacing")?.get(stats);
    let radius: f32 = field!("QuadrillionCarrots", "ToolStats", "Radius")?.get(stats);
    let bombs: i32 = field!("QuadrillionCarrots", "ToolStats", "BombCount")?.get(stats);
    let before = (ahead + apart * (bombs / 2) as f32) * radius;
    let mut turned: Vec3 = Class::of(strike).field("_modelRotation")?.get(strike);
    taking!(
        run,
        "Tool",
        "GameObject",
        "GrenadeProjectile",
        "Vector3",
        "Vector3",
        "Single",
        "Single",
        "Single",
        "Vector3",
        "Single",
        "Single",
        "Single",
        "Single",
        "Single",
        "SoundEffect"
    )?
    .call(
        run,
        &mut [
            strike,
            object("_planePrefab")?,
            object("_bombPrefab")?,
            arg(&mut feet.sub(way.scale(before))),
            arg(&mut way),
            arg(&mut number("_altitude")?),
            arg(&mut number("_speed")?),
            arg(&mut number("_approachDistance")?),
            arg(&mut turned),
            arg(&mut number("_bombStaggerDelay")?),
            arg(&mut number("_bombScatter")?),
            arg(&mut { FORWARD }),
            arg(&mut number("_engineFadeInDuration")?),
            arg(&mut number("_activationDelay")?),
            object("_activationSound")?,
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_viewers_said_is_about_their_tools_only() {
        let mut each = Each::default();
        assert_eq!(ours(1, &each), None);
        each[LENT.iter().position(|lent| lent.on == "fork_on").unwrap()] = Some(false);
        assert_eq!(ours(1, &each), Some(false));
        assert_eq!(ours(2, &each), None);
        // Nobody takes the player's hands
        assert_eq!(ours(HANDS, &[Some(false); LENT.len()]), None);
    }
}
