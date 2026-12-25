//! The game's tools: which ones the player has, as viewers have it, and what one of them does to the player.
//!
//! What viewers hand over or take away lasts until the save is loaded again. The game saves what's unlocked,
//! so ours is over it only while the game reads which tool the player picks and while each tool has its frame
//! (`lend`, `take_back`): what they bought stays theirs, and nothing is bought for them. Most tools in hand
//! work unlocked or not. The beacon doesn't.

use super::timed::{self, On};
use super::{its, player, taking, Scene};
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, array_get, array_len, class, field, list_items, method, string, Class, Field, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// The game's ToolType
pub const HANDS: i32 = 0;
const AIR_STRIKE: i32 = 4;
const BEACON: i32 = 8;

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
    Lent { kind: BEACON, on: "beacon_on", off: "beacon_off" },
];

/// What viewers said last about each of them.
type Each = [Option<bool>; LENT.len()];

thread_local! {
    // In one world, compared only: loaded again, the player has what they bought
    static SAID: RefCell<(usize, Each)> = const { RefCell::new((0, [None; LENT.len()])) };
    // The tools whose lock is ours while the game looks at it, and what it was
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
    if !on && self::kind(in_hand(scene)?)? == kind {
        select(scene, HANDS)?;
    }
    show(scene, timed::is_on("bare_hands"))?;
    if on {
        select(scene, kind)?;
    } else {
        beacon_away(scene)?;
    }
    Ok(true)
}

/// Shows the tools the player has, as viewers left them, in the game's tool bar. It has a slot for every
/// tool, and hides the ones still to be bought.
fn show(scene: &Scene, bare: bool) -> Result<(), String> {
    let each = said(scene);
    let bars = unity::find_all(class!("QuadrillionCarrots.UI", "HUDTools")?)?;
    for bar in 0..array_len(bars) {
        let slots: Obj = field!("QuadrillionCarrots.UI", "HUDTools", "_tools")?.get(array_get(bars, bar));
        for i in 0..if slots.is_null() { 0 } else { array_len(slots) } {
            let slot = array_get(slots, i);
            // The one Unity copies the bar from has no tools in its slots
            let tool: Obj = field!("QuadrillionCarrots.UI", "ToolElement", "_tool")?.get(slot);
            if unity::alive(slot) && unity::alive(tool) {
                let shown = if bare { kind(tool)? == HANDS } else { has(tool, &each)? };
                unity::set_active(unity::game_object(slot)?, shown)?;
            }
        }
    }
    Ok(())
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

fn unlocked() -> Result<Field, String> {
    field!("QuadrillionCarrots", "Tool", "_isUnlocked")
}

/// Right before the game reads which tool the player picks (ToolSelector.Update).
pub fn picking(selector: Obj) -> Result<(), String> {
    lend(&all(selector)?)
}

/// Has the game see the player's tools as viewers left them, and none with bare hands, until `take_back`.
pub fn lend(tools: &[Obj]) -> Result<(), String> {
    let bare = timed::is_on("bare_hands");
    if !bare && SAID.with_borrow(|(_, each)| each.iter().all(Option::is_none)) {
        return Ok(());
    }
    let Some(scene) = Scene::find()? else { return Ok(()) };
    let each = said(&scene);
    for &tool in tools {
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
pub fn take_back() -> Result<(), String> {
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

/// Once a save is loaded: the game puts the tool it was saved with in the player's hands, and it may be one
/// viewers had given them. It checks that the player bought the beacon before it puts one back.
pub fn loaded(scene: &Scene) -> Result<(), String> {
    if has(in_hand(scene)?, &said(scene))? {
        Ok(())
    } else {
        select(scene, HANDS)
    }
}

/// Takes the beacon off the field if viewers took the tool away. The game only ever moves one, so the robots
/// would stay there for good.
fn beacon_away(scene: &Scene) -> Result<(), String> {
    let beacon = tool(scene, BEACON)?;
    let placed = field!("QuadrillionCarrots", "Beacon", "_placedBeacon")?;
    let lamp: Obj = placed.get(beacon);
    if !unity::alive(lamp) || has(beacon, &said(scene))? {
        return Ok(());
    }
    let robots: Obj = field!("QuadrillionCarrots", "Beacon", "_robots")?.get(beacon);
    for robot in list_items(robots)?.into_iter().filter(|robot| unity::alive(*robot)) {
        let theirs = its!(robot, "<BeaconOwner>k__BackingField")?;
        // Renamed with each update, like the others that take a robot: the one that lets it go
        for method in Class::of(beacon).methods_taking(&["Robot"]) {
            if theirs.get::<Obj>(robot) == beacon {
                method.call(beacon, &mut [robot])?;
            }
        }
    }
    its!(robots, "Clear", 0)?.call(robots, &mut [])?;
    // As the game does with the old one when the player places another
    placed.set::<Obj>(beacon, null_mut());
    taking!(beacon, "GameObject")?.call(beacon, &mut [lamp])?;
    Ok(())
}

/// Has every tool work or not, the hands too. One that's off stops by itself, and stays in hand.
fn work(scene: &Scene, mut on: bool) -> Result<(), String> {
    for tool in all(selector(scene)?)? {
        method!("UnityEngine", "Behaviour", "set_enabled", 1)?.call(tool, &mut [arg(&mut on)])?;
    }
    Ok(())
}

/// What the timed effects do to the player's tools.
#[derive(Default)]
pub struct Tools {
    // They don't work (`tool_jam`): a cooldown wouldn't stop the vacuum
    jammed: bool,
    // They're put away (`bare_hands`), and the type of the one that was in hand
    bare: bool,
    was: Option<i32>,
}

impl Tools {
    pub fn idle(&self) -> bool {
        !self.jammed && !self.bare
    }

    pub fn tick(&mut self, scene: &Scene, on: &On) -> Result<(), String> {
        let (jammed, bare) = (on.is("tool_jam"), on.is("bare_hands"));
        if jammed != self.jammed {
            self.jammed = jammed;
            work(scene, !jammed)?;
        }
        if bare != self.bare {
            self.bare = bare;
            show(scene, bare)?;
        }
        if bare {
            // One handed over meanwhile is put away too
            let kind = kind(in_hand(scene)?)?;
            if kind != HANDS {
                self.was = Some(kind);
                select(scene, HANDS)?;
            }
        } else if let Some(kind) = self.was.take() {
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
