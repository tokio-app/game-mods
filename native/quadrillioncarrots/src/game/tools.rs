//! The game's tools: which ones the player has, as viewers have it, and what one of them does to the player.
//!
//! What viewers hand over or take away lasts until the save is loaded again, or for some seconds, after which
//! the player has what they had. The game saves what's unlocked, so ours is over it only while the game reads
//! which tool the player picks and while each tool has its frame (`lend`, `take_back`): what they bought stays
//! theirs, and nothing is bought for them. Most tools in hand work unlocked or not. The beacon doesn't.

use super::coming::Coming;
use super::timed::{self, On};
use super::{its, player, taking, Scene};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::sync::OnceLock;
use tokio_mod_core::lent::{self, Said, WAYS};
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, array_get, array_len, class, field, list_items, method, string, Class, Field, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// The game's ToolType
pub const HANDS: i32 = 0;
const VACUUM: i32 = 2;
const AIR_STRIKE: i32 = 4;
const BEACON: i32 = 8;

/// The tools viewers hand over and take away: the game's type of each, and what its actions start with.
const LENT: [(i32, &str); 7] = [
    (1, "fork"),
    (6, "rake"),
    (VACUUM, "vacuum"),
    (3, "grenades"),
    (7, "boomerang"),
    (AIR_STRIKE, "air_strike"),
    (BEACON, "beacon"),
];

type Each = [Said; LENT.len()];

thread_local! {
    // In one world, compared only: loaded again, the player has what they bought
    static SAID: RefCell<(usize, Each)> = RefCell::default();
    // Air strikes still to come
    static COMING: RefCell<Coming> = const { RefCell::new(Coming::NONE) };
    // Whether the tool bar shows other tools than the game's own
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    // The tools whose lock is ours while the game looks at it, and what it was
    static OURS: RefCell<Vec<(Obj, u8)>> = const { RefCell::new(Vec::new()) };
    // The vacuum's own strength, by its stats, while it's ours
    static WEAK: Cell<Option<(Obj, f32)>> = const { Cell::new(None) };
}

/// The actions that hand a tool over or take it away, and whether each takes an amount: its seconds.
pub fn actions() -> Vec<(&'static str, bool)> {
    static IDS: OnceLock<Vec<(String, bool)>> = OnceLock::new();
    let ids = IDS.get_or_init(|| lent::actions(LENT.map(|(_, tool)| tool)));
    ids.iter().map(|(id, timed)| (id.as_str(), *timed)).collect()
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(scene: &Scene, id: &str, seconds: i32) -> Result<bool, Reply> {
    let Some(at) = actions().iter().position(|(action, _)| *action == id) else { return Ok(false) };
    let ((kind, _), (_, on, timed)) = (LENT[at / WAYS.len()], WAYS[at % WAYS.len()]);
    let mut each = said(scene);
    let has = has(tool(scene, kind)?, &each)?;
    let said = &mut each[at / WAYS.len()];
    if !said.changes(has, on, timed) {
        return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
    }
    said.say(on, timed.then_some((f64::from(unity::time()?), f64::from(seconds))));
    SAID.with_borrow_mut(|(_, all)| *all = each);
    settle(scene)?;
    if on {
        select(scene, kind)?;
    }
    Ok(true)
}

/// The tools lent or taken for now, by their action, and the seconds each has left.
pub fn running(scene: &Scene, now: f64) -> Vec<(&'static str, f64)> {
    let action = |(tool, said): (usize, &Said)| {
        let (way, left) = said.left(now)?;
        Some((actions()[tool * WAYS.len() + way].0, left))
    };
    said(scene).iter().enumerate().filter_map(action).collect()
}

/// No more air strikes come.
pub fn stop() {
    COMING.take();
}

/// On every frame: ends what viewers said for now, shows the tools there are, and sends the next air strike.
pub fn tick() -> Result<(), String> {
    let running = SAID.with_borrow(|(_, each)| each.iter().any(Said::for_now));
    let shown = SHOWN.get() || timed::is_on("bare_hands") || SAID.with_borrow(|(_, each)| any(each));
    let coming = !COMING.with_borrow(Coming::idle);
    if !running && !shown && !coming {
        return Ok(());
    }
    let Some(scene) = Scene::find()? else { return Ok(()) };
    if running {
        let now = f64::from(unity::time()?);
        let mut each = said(&scene);
        let mut over = false;
        for said in &mut each {
            over |= said.over(now);
        }
        if over {
            SAID.with_borrow_mut(|(_, all)| *all = each);
            settle(&scene)?;
        }
    }
    if shown {
        show(&scene)?;
    }
    if coming && COMING.with_borrow_mut(|coming| coming.due(&scene, STRIKES))? && !air_strike(&scene)? {
        COMING.with_borrow_mut(Coming::later);
    }
    Ok(())
}

/// Has the player's hands and the field match what viewers said.
fn settle(scene: &Scene) -> Result<(), String> {
    if !has(in_hand(scene)?, &said(scene))? {
        select(scene, HANDS)?;
    }
    beacon_away(scene)
}

/// Whether viewers said anything about a tool.
fn any(each: &Each) -> bool {
    each.iter().any(|said| said.has().is_some())
}

/// Shows the tools the player has, as viewers left them, in the game's tool bar. It has a slot for every
/// tool, and hides the ones still to be bought, again each time a menu closes.
fn show(scene: &Scene) -> Result<(), String> {
    let bar = unity::find_any(class!("QuadrillionCarrots.UI", "HUDTools")?)?;
    // It's hidden behind a menu
    if !unity::alive(bar) {
        return Ok(());
    }
    let (each, bare) = (said(scene), timed::is_on("bare_hands"));
    let slots: Obj = field!("QuadrillionCarrots.UI", "HUDTools", "_tools")?.get(bar);
    for i in 0..array_len(slots) {
        let slot = array_get(slots, i);
        let tool: Obj = field!("QuadrillionCarrots.UI", "ToolElement", "_tool")?.get(slot);
        if unity::alive(slot) && unity::alive(tool) {
            let (slot, there) =
                (unity::game_object(slot)?, if bare { kind(tool)? == HANDS } else { has(tool, &each)? });
            if unity::is_active(slot)? != there {
                unity::set_active(slot, there)?;
            }
        }
    }
    SHOWN.set(bare || any(&each));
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
    LENT.iter().zip(each).find(|((lent, _), _)| *lent == kind).and_then(|(_, said)| said.has())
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
    if !bare && SAID.with_borrow(|(_, each)| each.iter().all(|said| said.has().is_none())) {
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
            if ours && kind == VACUUM {
                strengthen(&scene, tool)?;
            }
        }
    }
    Ok(())
}

// How many times as hard as the player's hands a vacuum that viewers hand over pulls
const PULLS: f32 = 2.0;

/// Has the vacuum pull planted carrots too (the user's call): the game's own takes only loose ones, and none of its
/// upgrades changes that.
fn strengthen(scene: &Scene, vacuum: Obj) -> Result<(), String> {
    let stats = field!("QuadrillionCarrots", "Tool", "_stats")?;
    let (hands, vacuum): (Obj, Obj) = (stats.get(tool(scene, HANDS)?), stats.get(vacuum));
    // Of each time, and how many times a second
    let (damage, rate) = (
        field!("QuadrillionCarrots", "ToolStats", "Damage")?,
        field!("QuadrillionCarrots", "ToolStats", "HarvestRate")?,
    );
    let own: f32 = damage.get(vacuum);
    WEAK.set(Some((vacuum, own)));
    let ours = PULLS * damage.get::<f32>(hands) * rate.get::<f32>(hands) / rate.get::<f32>(vacuum);
    damage.set(vacuum, own.max(ours));
    Ok(())
}

/// Right after: what's unlocked is the game's own again, and so is the vacuum.
pub fn take_back() -> Result<(), String> {
    for (tool, was) in OURS.take() {
        unlocked()?.set(tool, was);
    }
    if let Some((vacuum, own)) = WEAK.take() {
        field!("QuadrillionCarrots", "ToolStats", "Damage")?.set(vacuum, own);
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
    settle(scene)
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
        self.bare = bare;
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

// Seconds between air strikes, for a gift that sends several
const STRIKES: f64 = 0.8;

/// So many planes bomb the ground the player stands on, one after the other.
pub fn air_strikes(scene: &Scene, count: i32) -> Done {
    if roofed(player::feet(scene.player)?)? {
        return Err(busy("There's a roof over the player."));
    }
    COMING.with_borrow_mut(|coming| coming.add(scene, count));
    Ok(())
}

/// Whether the bombs would go off on a roof.
fn roofed(feet: Vec3) -> Result<bool, String> {
    Ok(unity::raycast_solid(feet.add(UP.scale(2.0)), UP, SKY)?.is_some())
}

/// The next plane, with the game's own air strike: the bombs throw the player, and carrots out of the ground.
/// False under a roof.
fn air_strike(scene: &Scene) -> Result<bool, String> {
    let feet = player::feet(scene.player)?;
    if roofed(feet)? {
        return Ok(false);
    }
    let strike = tool(scene, AIR_STRIKE)?;
    let number = |name: &str| Class::of(strike).field(name).map(|field| field.get::<f32>(strike));
    let object = |name: &str| Class::of(strike).field(name).map(|field| field.get::<Obj>(strike));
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
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_viewers_said_is_about_their_tools_only() {
        let mut each = Each::default();
        assert_eq!(ours(1, &each), None);
        each[0].say(false, None);
        assert_eq!(ours(1, &each), Some(false));
        assert_eq!(ours(2, &each), None);
        // Nobody takes the player's hands
        assert_eq!(ours(HANDS, &[each[0]; LENT.len()]), None);
    }

    #[test]
    fn each_tool_has_its_four_actions() {
        let actions = actions();
        assert_eq!(actions.len(), 28);
        assert!(actions.contains(&("fork_on", false)) && actions.contains(&("beacon_take", true)));
    }
}
