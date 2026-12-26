//! One Million Coins' actions (Tokio's MOD_ACTIONS.onemillioncoins), run on the main thread from the
//! per-frame tick. The tick runs on every frame, menus included, so each action checks for a vault
//! being played itself.
//!
//! A vault holds exactly a million coins, and the game ends when all of them are in the bank. The mod
//! never makes or loses one: it only moves them between the pile, the bag, the bank and the floor.

mod coins;
mod pile;
mod player;
mod timed;
mod view;

use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, Done, Reply, Request, NOT_IN_GAME, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, class, field, method, read_string, string, unbox_bool, Obj};
use tokio_mod_core::{log, unity};

/// Each action id, and whether it takes an amount. The timed ones follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    ("coins", true),
    ("coins_back", true),
    ("fill_bag", false),
    ("spill_bag", false),
    ("robbery", true),
    ("skill_points", true),
    ("launch", false),
    ("push", false),
    ("spin", false),
    ("teleport", false),
    ("to_start", false),
    ("random_tool", false),
];

/// The ones that hand coins over. The first in a run stops its count on the lifetime leaderboard.
const GIVES: &[&str] = &["coins", "fill_bag"];

/// The ones that help. The first in a run takes it off the speedrun leaderboards.
const HELPS: &[&str] = &[
    "coins",
    "fill_bag",
    "skill_points",
    // The game's own Unstuck, which adds a minute to the run
    "to_start",
    "fast_walk",
    "high_jump",
    "low_gravity",
    "super_collect",
    "big_bag",
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS.iter().copied().chain(timed::EFFECTS.iter().map(|e| (e.id, true))).collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    match playing().and_then(|scene| dispatch(&scene, request).map(|()| scene)) {
        Ok(scene) => {
            static FAILED: Once = Once::new();
            if let Err(e) = notice(&scene, request) {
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
        "coins" => coins::to_bank(scene, amount)?,
        "coins_back" => coins::back_to_pile(scene, amount)?,
        "fill_bag" => coins::fill_bag(scene)?,
        "spill_bag" => coins::spill_bag(scene)?,
        "robbery" => coins::robbery(scene, amount)?,
        "skill_points" => coins::skill_points(scene, amount)?,
        "launch" => player::launch(scene)?,
        "push" => player::push(scene)?,
        "spin" => timed::spin(scene)?,
        "teleport" => player::teleport(scene)?,
        "to_start" => player::to_start(scene)?,
        "random_tool" => player::random_tool(scene)?,
        _ => timed::start(scene, id, amount)?,
    }
    // Before the first coin moves: a delivery starts in the tick, after the frame's requests
    if GIVES.contains(&id) {
        off_the_lifetime_board(scene)?;
    }
    if HELPS.contains(&id) {
        off_the_speedrun_boards(scene)?;
    }
    Ok(())
}

/// Through the switch of the game's own test mode, which its save keeps.
fn off_the_speedrun_boards(scene: &Scene) -> Result<(), String> {
    let ranked = field!("GoldDigger", "GameProgressManager", "<RankingEligible>k__BackingField")?;
    if ranked.get::<u8>(scene.progress) != 0 {
        method!("GoldDigger", "GameProgressManager", "set_RankingEligible", 1)?
            .call(scene.progress, &mut [arg(&mut false)])?;
        log!("A gift helped: this run no longer counts for the speedrun leaderboards.");
    }
    Ok(())
}

// The game counts no coins for a run whose id is longer (LifetimeCoinStats.Record)
const LONGEST_ID: usize = 160;

/// The coins viewers give aren't the player's to rank with. Those banked until now are, and count
/// under the id the run had. Never through `_statisticsValid`: the save it leaves stops the player's
/// whole history from counting.
fn off_the_lifetime_board(scene: &Scene) -> Result<(), String> {
    let saves = scene.saves()?;
    let id = field!("GoldDigger", "SaveManager", "_statisticsRunId")?;
    let now = read_string(id.get(saves)).unwrap_or_default();
    if now.len() <= LONGEST_ID {
        method!("GoldDigger", "SaveManager", "SaveLifetimeCoins", 0)?.call(saves, &mut [])?;
        id.set(saves, string(&uncounted(&now)));
        log!("A gift gave coins: this run's coins no longer count for the lifetime leaderboard.");
    }
    Ok(())
}

fn uncounted(id: &str) -> String {
    format!("{id:-<width$}", width = LONGEST_ID + 1)
}

fn unknown(id: &str) -> Reply {
    Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))
}

/// What's spread over frames, after the frame's requests ran.
pub fn tick(_: Obj) {
    static TIMED: Once = Once::new();
    static COINS: Once = Once::new();
    // A failure that repeats every frame is logged once
    if let Err(e) = timed::tick() {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = coins::tick() {
        COINS.log(&format!("Coins: {e}"));
    }
}

/// Drops the coins still to move.
pub fn stop() {
    coins::stop();
}

/// The parts of the vault being played. Its pointers are good for this frame only.
pub struct Scene {
    controller: Obj,
    /// The run: its coins, skills and tool (GameProgressManager).
    pub progress: Obj,
    pub hud: Obj,
    /// The player's FirstPersonController, on the player itself.
    pub movement: Obj,
    pub tools: Obj,
    pub camera: Obj,
}

impl Scene {
    /// None at the main menu and while a vault loads.
    pub fn find() -> Result<Option<Scene>, String> {
        let progress: Obj = field!("GoldDigger", "GameProgressManager", "<Instance>k__BackingField")?.get_static();
        if !unity::alive(progress) {
            return Ok(None);
        }
        let controller = unity::find_any(class!("GoldDigger", "GameSceneController")?)?;
        if !unity::alive(controller) {
            return Ok(None);
        }
        Ok(Some(Scene {
            controller,
            progress,
            hud: field!("GoldDigger", "GameSceneController", "hud")?.get(controller),
            movement: field!("GoldDigger", "GameSceneController", "movement")?.get(controller),
            tools: field!("GoldDigger", "GameSceneController", "tools")?.get(controller),
            camera: field!("GoldDigger", "GameSceneController", "playerCamera")?.get(controller),
        }))
    }

    /// The coins to dig (CoinFieldManager).
    pub fn pile(&self) -> Result<Obj, String> {
        Ok(field!("GoldDigger", "GameSceneController", "coinPile")?.get(self.controller))
    }

    /// Every deposit machine, the ones still locked too, as a managed array.
    pub fn machines(&self) -> Result<Obj, String> {
        Ok(field!("GoldDigger", "GameSceneController", "_depositMachines")?.get(self.controller))
    }

    /// The cargo lift's car (a Transform), when the vault has one.
    pub fn lift(&self) -> Result<Option<Obj>, String> {
        let lift: Obj = field!("GoldDigger", "GoldDiggerHUD", "_cargoElevator")?.get(self.hud);
        if !unity::alive(lift) {
            return Ok(None);
        }
        let car: Obj = field!("GoldDigger", "CargoElevator", "movingCar")?.get(lift);
        Ok(unity::alive(car).then_some(car))
    }

    fn saves(&self) -> Result<Obj, String> {
        Ok(field!("GoldDigger", "GameSceneController", "saveManager")?.get(self.controller))
    }

    /// The coins that only fly for show.
    pub fn flying(&self) -> Result<Obj, String> {
        Ok(field!("GoldDigger", "GameSceneController", "flyingCoinPool")?.get(self.controller))
    }

    pub fn audio(&self) -> Result<Obj, String> {
        Ok(field!("GoldDigger", "GameSceneController", "audioManager")?.get(self.controller))
    }

    /// Whether the player can't act: paused, in a menu, in the background, on the lift or watching the
    /// ending.
    pub fn blocked(&self) -> Result<bool, String> {
        unbox_bool(method!("GoldDigger", "GoldDiggerHUD", "get_BlocksGameplay", 0)?.call(self.hud, &mut [])?)
    }
}

/// The vault, for an action: `not_in_game` at the main menu and once its last coin is in the bank,
/// `busy` while the player can't act, which ends by itself.
fn playing() -> Result<Scene, Reply> {
    let scene = Scene::find()?.ok_or_else(|| not_in_game("GameProgressManager"))?;
    let complete = method!("GoldDigger", "GameProgressManager", "get_IsComplete", 0)?.call(scene.progress, &mut [])?;
    if unbox_bool(complete)? {
        return Err(Reply::fail(NOT_IN_GAME, "The vault is empty."));
    }
    if scene.blocked()? {
        return Err(busy("The game is paused, or a menu is open."));
    }
    Ok(scene)
}

const NOTICE_SECONDS: f32 = 3.0;

/// Who set it off and with what ("Ana: Rose"), in the game's own notices.
fn notice(scene: &Scene, request: &Request) -> Result<(), String> {
    let Some(who) = &request.who else { return Ok(()) };
    let line = notice_line(who, request.cause.as_deref());
    method!("GoldDigger", "GoldDiggerHUD", "ShowNotification", 2)?
        .call(scene.hud, &mut [string(&line), arg(&mut { NOTICE_SECONDS })])?;
    Ok(())
}

// The notices take Unity's rich text tags, which a viewer's name mustn't be able to write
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
    fn what_helps_is_in_the_catalog() {
        for id in HELPS {
            assert!(catalog().iter().any(|(action, _)| action == id), "{id}");
        }
        assert!(GIVES.iter().all(|id| HELPS.contains(id)));
    }

    #[test]
    fn a_run_with_gifts_has_an_id_the_lifetime_board_skips() {
        let id = uncounted("0123456789abcdef0123456789abcdef");
        assert!(id.len() > LONGEST_ID && id.starts_with("0123456789abcdef0123456789abcdef-"));
    }

    #[test]
    fn a_viewers_name_cant_write_tags() {
        assert_eq!(notice_line("Ana", Some("Rose")), "Ana: Rose");
        assert_eq!(notice_line("<size=900>Ana", Some("<b>Rose</b>")), "size=900Ana: bRose/b");
        assert_eq!(notice_line("Ana", None), "Ana");
    }
}
