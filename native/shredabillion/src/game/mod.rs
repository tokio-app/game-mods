//! Shred a Billion's actions (Tokio's MOD_ACTIONS.shredabillion), run on the main thread from the
//! per-frame tick. The tick runs on every frame, menus included, so each action checks for a vault
//! being played itself.
//!
//! The game keeps its parts in a registry by interface (`Services`), and has effects of its own for a
//! LIVE's viewers (`StreamActions`), which the money actions share.

mod bills;
mod events;
mod gear;
mod player;
mod timed;
mod view;

use std::ptr::null_mut;
use std::sync::OnceLock;
use tokio_mod_core::log;
use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, Done, Reply, Request, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, class, field, method, string, unbox, unbox_bool, Class, Method, Obj};
use tokio_mod_core::unity::{self, Vec3};

/// Each action id, and whether it takes an amount. The boosts, the vault's events and the timed effects
/// follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    ("bills", true),
    ("bills_back", true),
    ("money_rain", true),
    ("avalanche", true),
    ("fill_bag", false),
    ("spill_bag", false),
    ("cash", true),
    ("robbery", true),
    ("points", true),
    ("levels", true),
    ("jam", true),
    ("boost_bill", false),
    ("launch", false),
    ("push", false),
    ("knock_down", true),
    ("spin", false),
    ("teleport", false),
    ("to_start", false),
    ("random_tool", false),
];

/// The ones that help. The first in a run takes it off the leaderboards. Every boost and every event of the
/// vault helps too.
const HELPS: &[&str] = &[
    "bills",
    "fill_bag",
    "cash",
    "points",
    "levels",
    "boost_bill",
    "fly",
    "big_bag",
    "high_jump",
    "low_gravity",
    "super_collect",
];

fn helps(id: &str) -> bool {
    HELPS.contains(&id)
        || gear::gives(id)
        || events::BOOSTS.iter().any(|b| b.0 == id)
        || events::EVENTS.iter().any(|e| e.id == id)
}

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS
        .iter()
        .copied()
        .chain(events::BOOSTS.iter().map(|b| (b.0, true)))
        .chain(events::EVENTS.iter().map(|e| (e.id, e.timed)))
        .chain(gear::actions().map(|id| (id, false)))
        .chain(timed::EFFECTS.iter().map(|e| (e.id, true)))
        .collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    match playing().and_then(|scene| dispatch(&scene, request).map(|()| scene)) {
        Ok(_) => {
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
        "bills" => bills::to_shredder(scene, amount)?,
        "bills_back" => bills::back_to_pile(scene, amount)?,
        "money_rain" => bills::rain(scene, amount)?,
        "avalanche" => events::avalanche(scene, amount)?,
        "fill_bag" => bills::fill_bag(scene)?,
        "spill_bag" => bills::spill_bag(scene)?,
        "cash" => bills::cash(scene, amount)?,
        "robbery" => bills::robbery(scene, amount)?,
        "points" => bills::progress(scene, false, amount)?,
        "levels" => bills::progress(scene, true, amount)?,
        "jam" => events::jam(scene, amount)?,
        "boost_bill" => events::boost_bill(scene)?,
        "launch" => player::launch(scene)?,
        "push" => player::push(scene)?,
        "knock_down" => player::knock_down(scene, amount)?,
        "spin" => timed::spin(scene)?,
        "teleport" => player::teleport(scene)?,
        "to_start" => player::to_start(scene)?,
        "random_tool" => player::random_tool(scene)?,
        _ if events::start(scene, id, amount)? || gear::start(scene, id)? => {}
        _ => timed::start(scene, id, amount)?,
    }
    if helps(id) {
        off_the_boards()?;
    }
    Ok(())
}

/// Marks the run as one its developer cheated in, which the game keeps off its leaderboards
/// (`RunMath.LeaderboardEligible`). The game's own `DevCheatUse.Mark` doesn't reach the run.
fn off_the_boards() -> Result<(), String> {
    let stats: Obj = field!("Game.Finale", "RunStats", "<Instance>k__BackingField")?.get_static();
    if !unity::alive(stats) {
        return Ok(());
    }
    let run: Obj = field!("Game.Finale", "RunStats", "_data")?.get(stats);
    let marked = field!("Game.Finale", "RunData", "dev")?;
    if marked.get::<u8>(run) == 0 {
        marked.set(run, true);
        log!("A gift helped: this run no longer counts for the leaderboards.");
    }
    Ok(())
}

fn unknown(id: &str) -> Reply {
    Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))
}

/// What's spread over frames, after the frame's requests ran.
pub fn tick(_: Obj) {
    static TIMED: Once = Once::new();
    static BILLS: Once = Once::new();
    static JAM: Once = Once::new();
    // A failure that repeats every frame is logged once
    if let Err(e) = timed::tick() {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = bills::tick() {
        BILLS.log(&format!("Bills: {e}"));
    }
    if let Err(e) = events::tick() {
        JAM.log(&format!("The jam: {e}"));
    }
}

/// Drops the money still to move or to come down.
pub fn stop() {
    bills::stop();
}

/// After the game placed the camera and worked out what the player has unlocked, on every frame.
pub fn late_tick() {
    static VIEW: Once = Once::new();
    static GEAR: Once = Once::new();
    if gear::any() {
        if let Err(e) = Scene::find().and_then(|scene| scene.map_or(Ok(()), |scene| gear::apply(&scene))) {
            GEAR.log(&format!("The gear: {e}"));
        }
    }
    if let Err(e) = timed::late_tick() {
        VIEW.log(&format!("The view: {e}"));
    }
}

/// The vault being played. Its pointers are good for this frame only.
pub struct Scene {
    services: Obj,
    /// The player's PlayerController.
    pub player: Obj,
}

impl Scene {
    /// None on the title screen and while a vault loads.
    pub fn find() -> Result<Option<Scene>, String> {
        let services: Obj = field!("Game.Core", "Services", "Map")?.get_static();
        if services.is_null() {
            return Ok(None);
        }
        let title = method!("Game.Stream", "StreamSystem", "TitleScreen", 0)?.call(null_mut(), &mut [])?;
        if unbox_bool(title)? {
            return Ok(None);
        }
        let player = registered(services, class!("Game.Core", "IPlayer")?)?;
        Ok(unity::alive(player).then_some(Scene { services, player }))
    }

    /// A part of the game, by the interface it registers with.
    pub fn service(&self, interface: Class) -> Result<Obj, String> {
        let service = registered(self.services, interface)?;
        if service.is_null() {
            return Err(format!("The vault has no {}", interface.name()));
        }
        Ok(service)
    }

    /// The money in the vault (MoneyPile).
    pub fn pile(&self) -> Result<Obj, String> {
        self.service(class!("Game.Core", "IMoneyPile")?)
    }

    pub fn tools(&self) -> Result<Obj, String> {
        self.service(class!("Game.Core", "IToolService")?)
    }

    /// The shredder's intake (DepositService).
    pub fn deposits(&self) -> Result<Obj, String> {
        self.service(class!("Game.Core", "IDepositService")?)
    }

    pub fn economy(&self) -> Result<Obj, String> {
        self.service(class!("Game.Core", "IEconomy")?)
    }

    /// What throws a player around in co-op, and alone too (CoopFun).
    pub fn throws(&self) -> Result<Obj, String> {
        self.service(class!("Game.Core", "IPlayerLaunch")?)
    }

    /// The game's own effects for a LIVE's viewers (StreamActions). They're there in every run.
    pub fn viewers(&self) -> Result<Obj, String> {
        let system: Obj = field!("Game.Stream", "StreamSystem", "<Instance>k__BackingField")?.get_static();
        if !unity::alive(system) {
            return Err("The game has no StreamSystem".into());
        }
        Ok(field!("Game.Stream", "StreamSystem", "_actions")?.get(system))
    }

    /// Whether this game holds the vault: alone, or as the host.
    pub fn hosts(&self) -> Result<bool, String> {
        unbox_bool(method!("Game.UI.Screens", "DevActions", "get_HostOrSolo", 0)?.call(null_mut(), &mut [])?)
    }

    pub fn feet(&self) -> Result<Vec3, String> {
        unbox(method!("Game.Player", "PlayerController", "get_Position", 0)?.call(self.player, &mut [])?)
    }

    /// Whether the player can't act: paused, in a menu, or watching a scene.
    pub fn blocked(&self) -> Result<bool, String> {
        let locked = method!("Game.Player", "PlayerController", "get_InputLocked", 0)?.call(self.player, &mut [])?;
        if unbox_bool(locked)? {
            return Ok(true);
        }
        let menus: Obj = field!("Game.UI", "UIManager", "<Instance>k__BackingField")?.get_static();
        if !unity::alive(menus) {
            return Ok(false);
        }
        unbox_bool(method!("Game.UI", "UIManager", "get_AnyOpen", 0)?.call(menus, &mut [])?)
    }
}

/// What the registry has for an interface, or null.
fn registered(services: Obj, interface: Class) -> Result<Obj, String> {
    static GET: OnceLock<Result<Method, String>> = OnceLock::new();
    let get = GET.get_or_init(|| Class::of(services).method("TryGetValue", 2, &[])).clone()?;
    let mut found: Obj = null_mut();
    let there = get.call(services, &mut [interface.type_object(), arg(&mut found)])?;
    Ok(if unbox_bool(there)? { found } else { null_mut() })
}

/// The vault, for an action: `not_in_game` on the title screen, `busy` while the player can't act,
/// which ends by itself.
fn playing() -> Result<Scene, Reply> {
    let scene = Scene::find()?.ok_or_else(|| not_in_game("IPlayer"))?;
    if scene.blocked()? {
        return Err(busy("The game is paused, or a menu is open."));
    }
    Ok(scene)
}

/// Who set it off and with what ("Ana: Rose"), in the game's own messages.
fn notice(request: &Request) -> Result<(), String> {
    let Some(who) = &request.who else { return Ok(()) };
    let line = notice_line(who, request.cause.as_deref());
    // The key is what the next message like it replaces: each has its own
    let key = format!("tokio.{}", request.id);
    method!("Game.Core", "GameEvents", "RaiseToast", 2)?.call(null_mut(), &mut [string(&key), string(&line)])?;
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
    fn what_helps_is_in_the_catalog() {
        let ids: Vec<_> = catalog().iter().map(|(id, _)| *id).collect();
        assert!(HELPS.iter().all(|id| ids.contains(id)));
        assert!(helps("bills") && helps("frenzy") && helps("overdrive") && !helps("bills_back") && !helps("jam"));
    }

    #[test]
    fn a_notice_says_who_and_why_without_tags() {
        assert_eq!(notice_line("Ana", Some("Rose")), "Ana: Rose");
        assert_eq!(notice_line("<size=900>Ana", Some("<b>Rose</b>")), "size=900Ana: bRose/b");
        assert_eq!(notice_line("Ana", None), "Ana");
    }
}
