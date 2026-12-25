//! Quadrillion Carrots' actions (Tokio's MOD_ACTIONS.quadrillioncarrots), run on the main thread from
//! the per-frame tick. The tick runs on every frame, menus included, so each action checks for a field
//! being played itself.
//!
//! The developer's obfuscator renames most of the game's methods and helper classes, anew with each
//! update. It leaves fields, properties, Unity's messages and the movement library (ECM2) alone, so
//! those are what the mod goes by. A renamed method is found by what it takes, only when it's the one.

mod bag;
mod carrots;
mod coming;
mod creatures;
mod field;
mod money;
mod player;
mod robots;
mod saved;
mod timed;
mod tools;
mod view;

use std::cell::Cell;
use std::ptr::null_mut;
use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, Done, Reply, Request, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, field, method, string, unbox, Obj};
use tokio_mod_core::unity;

/// A field, or a method, looked up once through an object: for the classes whose name changes.
macro_rules! its {
    ($obj:expr, $field:literal) => {{
        static FIELD: std::sync::OnceLock<Result<tokio_mod_core::runtime::Field, String>> = std::sync::OnceLock::new();
        FIELD.get_or_init(|| tokio_mod_core::runtime::Class::of($obj).field($field)).clone()
    }};
    ($obj:expr, $method:literal, $count:literal) => {{
        static METHOD: std::sync::OnceLock<Result<tokio_mod_core::runtime::Method, String>> =
            std::sync::OnceLock::new();
        METHOD.get_or_init(|| tokio_mod_core::runtime::Class::of($obj).method($method, $count, &[])).clone()
    }};
}
pub(crate) use its;

/// A method the game's obfuscator renames, looked up once by what it takes, through an object.
macro_rules! taking {
    ($obj:expr, $($param:literal),+ $(,)?) => {{
        static METHOD: std::sync::OnceLock<Result<tokio_mod_core::runtime::Method, String>> =
            std::sync::OnceLock::new();
        METHOD.get_or_init(|| tokio_mod_core::runtime::Class::of($obj).method_taking(&[$($param),+])).clone()
    }};
}
pub(crate) use taking;

/// Each action id, and whether it takes an amount. The timed effects follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    ("carrots", true),
    ("carrot_rain", true),
    ("carrot_burst", true),
    ("fill_bag", false),
    ("burst_bag", false),
    ("bag_up", true),
    ("bag_down", true),
    ("give_coins", true),
    ("steal_coins", true),
    ("cash", true),
    ("robbery", true),
    ("robots", true),
    ("robot_lend", true),
    ("exploding_carrot", true),
    ("mandrake", false),
    ("air_strike", true),
    ("random_tool", false),
    ("launch", false),
    ("push", false),
    ("bonk", false),
    ("spin", false),
    ("teleport", false),
    ("to_start", false),
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS.iter().copied().chain(tools::actions()).chain(timed::EFFECTS.iter().map(|e| (e.id, true))).collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    match playing().and_then(|scene| dispatch(&scene, request)) {
        Ok(()) => {
            static FAILED: Once = Once::new();
            if let Err(e) = notice(request) {
                FAILED.log(&format!("Notices: {e}"));
            }
            Reply::Done
        }
        Err(reply) => reply,
    }
}

fn dispatch(scene: &Scene, request: &Request) -> Done {
    let (id, amount) = (request.action.as_str(), request.amount);
    match id {
        "carrots" => carrots::to_sell(scene, amount),
        "carrot_rain" => carrots::rain(scene, amount),
        "carrot_burst" => carrots::burst(scene, amount),
        "fill_bag" => carrots::fill_bag(scene),
        "burst_bag" => carrots::burst_bag(scene),
        "bag_up" => timed::room(scene, amount),
        "bag_down" => timed::room(scene, -amount),
        "give_coins" => money::give(scene, amount),
        "steal_coins" => money::steal(scene, amount),
        "robots" => robots::give(scene, amount),
        "robot_lend" => robots::lend(scene, amount),
        "exploding_carrot" => creatures::exploding_carrots(scene, amount),
        "mandrake" => creatures::mandrake(scene),
        "air_strike" => tools::air_strikes(scene, amount),
        "random_tool" => tools::random_tool(scene),
        "cash" => money::cash(scene, amount),
        "robbery" => money::robbery(scene, amount),
        "launch" => player::launch(scene),
        "push" => player::push(scene),
        "bonk" => player::bonk(scene),
        "spin" => timed::spin(scene),
        "teleport" => player::teleport(scene),
        "to_start" => player::to_start(scene),
        _ if tools::start(scene, id, amount)? => Ok(()),
        _ => timed::start(scene, id, amount),
    }
}

fn unknown(id: &str) -> Reply {
    Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))
}

/// What's spread over frames, after the frame's requests ran.
pub fn tick(_: Obj) {
    static LOADED: Once = Once::new();
    static TIMED: Once = Once::new();
    static CARROTS: Once = Once::new();
    static CREATURES: Once = Once::new();
    static TOOLS: Once = Once::new();
    static ROBOTS: Once = Once::new();
    // A failure that repeats every frame is logged once
    if let Err(e) = loaded() {
        LOADED.log(&format!("A save just loaded: {e}"));
    }
    if let Err(e) = timed::tick() {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = carrots::tick() {
        CARROTS.log(&format!("Carrots: {e}"));
    }
    if let Err(e) = creatures::tick() {
        CREATURES.log(&format!("Creatures: {e}"));
    }
    if let Err(e) = tools::tick() {
        TOOLS.log(&format!("Tools: {e}"));
    }
    if let Err(e) = robots::tick() {
        ROBOTS.log(&format!("Robots: {e}"));
    }
}

/// Once per loaded save: takes out what viewers' things left in it.
fn loaded() -> Result<(), String> {
    thread_local! {
        // Compared only
        static WORLD: Cell<usize> = const { Cell::new(0) };
    }
    let scene = Scene::find()?;
    let world = scene.as_ref().map_or(0, |scene| scene.world as usize);
    let new = WORLD.replace(world) != world;
    scene
        .filter(|_| new)
        .map_or(Ok(()), |scene| creatures::forget(&scene).and(robots::forget(&scene)).and(tools::loaded(&scene)))
}

/// After the game read the player's input, on every frame they're in the world.
pub fn after_input(player: Obj) {
    static INPUT: Once = Once::new();
    if let Err(e) = timed::after_input(player) {
        INPUT.log(&format!("The input: {e}"));
    }
}

/// Right before the game reads which tool the player picks, on every frame.
pub fn before_pick(selector: Obj) {
    static PICKING: Once = Once::new();
    if let Err(e) = tools::picking(selector) {
        PICKING.log(&format!("The player's tools: {e}"));
    }
}

/// Right before each tool's own frame.
pub fn before_use(tool: Obj) {
    static USING: Once = Once::new();
    if let Err(e) = tools::lend(&[tool]) {
        USING.log(&format!("The player's tool: {e}"));
    }
}

/// Right after either.
pub fn after_tools() {
    static AFTER: Once = Once::new();
    if let Err(e) = tools::take_back() {
        AFTER.log(&format!("The player's own tools: {e}"));
    }
}

/// After Cinemachine placed the camera, on every frame.
pub fn late_tick() {
    static VIEW: Once = Once::new();
    if let Err(e) = timed::late_tick() {
        VIEW.log(&format!("The view: {e}"));
    }
}

/// The world being played. Its pointers are good for this frame only.
pub struct Scene {
    /// The game's own world object, whose class has another name in each update.
    pub world: Obj,
    /// The player's PlayerCharacter.
    pub player: Obj,
}

impl Scene {
    /// None at the main menu and while a save loads.
    pub fn find() -> Result<Option<Scene>, String> {
        let world: Obj = field!("QuadrillionCarrots", "Game", "<World>k__BackingField")?.get_static();
        if world.is_null() || its!(world, "<IsLoaded>k__BackingField")?.get::<u8>(world) == 0 {
            return Ok(None);
        }
        let player: Obj = its!(world, "Player")?.get(world);
        Ok(unity::alive(player).then_some(Scene { world, player }))
    }

    pub fn inventory(&self) -> Result<Obj, String> {
        let inventory: Obj = its!(self.world, "Inventory")?.get(self.world);
        if !unity::alive(inventory) {
            return Err("The world has no Inventory".into());
        }
        Ok(inventory)
    }

    /// Whether the player can't act: paused, in a menu, or watching a scene.
    pub fn blocked(&self) -> Result<bool, String> {
        if its!(self.world, "<IsPaused>k__BackingField")?.get::<u8>(self.world) != 0
            || its!(self.world, "<IsFinalCutscenePlaying>k__BackingField")?.get::<u8>(self.world) != 0
        {
            return Ok(true);
        }
        // Every screen with something to click frees the pointer
        let lock: i32 = unbox(method!("UnityEngine", "Cursor", "get_lockState", 0)?.call(null_mut(), &mut [])?)?;
        Ok(lock != LOCKED)
    }

    /// Where the player started from (a Pose: a position, then a rotation).
    pub fn start(&self) -> Result<unity::Vec3, String> {
        Ok(its!(self.world, "_originalSpawnPoint")?.get(self.world))
    }
}

// CursorLockMode.Locked
const LOCKED: i32 = 1;

/// The world, for an action: `not_in_game` at the main menu, `busy` while the player can't act, which
/// ends by itself.
fn playing() -> Result<Scene, Reply> {
    let scene = Scene::find()?.ok_or_else(|| not_in_game("World"))?;
    if scene.blocked()? {
        return Err(busy("The game is paused, or a menu is open."));
    }
    Ok(scene)
}

// UIMessageType.Gameplay and MessageAudioType.Silent
const GAMEPLAY: i32 = 1;
const SILENT: i32 = 1;

/// Who set it off and with what ("Ana: Rose"), in the game's own messages.
fn notice(request: &Request) -> Result<(), String> {
    let Some(who) = &request.who else { return Ok(()) };
    let ui: Obj = field!("QuadrillionCarrots", "Game", "<UI>k__BackingField")?.get_static();
    if ui.is_null() {
        return Ok(());
    }
    // A SmartString: three words, the text among them
    let line = string(&notice_line(who, request.cause.as_deref()));
    let text = method!("TryMyGames.Common", "SmartString", "FromString", 1)?.call(null_mut(), &mut [line])?;
    let mut text: [usize; 3] = unbox(text)?;
    taking!(ui, "SmartString", "UIMessageType", "MessageAudioType")?
        .call(ui, &mut [arg(&mut text), arg(&mut { GAMEPLAY }), arg(&mut { SILENT })])?;
    Ok(())
}

// The messages take rich text tags, which a viewer's name mustn't be able to write
fn notice_line(who: &str, cause: Option<&str>) -> String {
    let plain = |s: &str| s.replace(['<', '>'], "");
    match cause {
        Some(cause) => format!("{}: {}", plain(who), plain(cause)),
        None => plain(who),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_has_each_action_once() {
        let mut ids: Vec<_> = catalog().iter().map(|(id, _)| *id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn a_notice_says_who_and_why_without_tags() {
        assert_eq!(notice_line("Ana", Some("Rose")), "Ana: Rose");
        assert_eq!(notice_line("<size=900>Ana", Some("<b>Rose</b>")), "size=900Ana: bRose/b");
        assert_eq!(notice_line("Ana", None), "Ana");
    }
}
