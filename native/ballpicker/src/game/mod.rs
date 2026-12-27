//! Ball Picker's actions (Tokio's MOD_ACTIONS.ballpicker), run on the main thread from the per-frame
//! tick. The tick runs on every frame, menus included, so each action checks for a game session.

mod balls;
mod chaos;
mod hud;
mod timed;
mod tools;

use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, Done, Reply, Request, NOT_IN_GAME, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, class, field, method, unbox, unbox_bool, Obj};
use tokio_mod_core::unity;

/// Each action id, and whether it takes an amount. The timed ones take seconds. The tools' own follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    ("money_give", true),
    ("money_take", true),
    ("rain_balls", true),
    ("empty_bag", false),
    ("camera_shake", true),
    ("spin", false),
    ("teleport", false),
    ("cart_kick", false),
    ("cart_recall", false),
    ("fly", true),
    ("fast_walk", true),
    ("slow_walk", true),
    ("super_collect", true),
    ("tiny_bag", true),
    ("bare_hands", true),
    ("tool_jam", true),
    ("random_tool", false),
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    let tools = tools::actions().iter().map(|(id, timed)| (id.as_str(), *timed));
    ACTIONS.iter().copied().chain(tools).collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    let seconds = f64::from(request.amount);
    let done = match request.action.as_str() {
        "money_give" => money_give(request.amount),
        "money_take" => money_take(request.amount),
        "rain_balls" => playing().and_then(|s| balls::rain(s, request.amount)),
        "empty_bag" => playing().and_then(chaos::empty_bag),
        "teleport" => playing().and_then(chaos::teleport),
        "cart_kick" => playing().and_then(chaos::cart_kick),
        "cart_recall" => playing().and_then(chaos::cart_recall),
        "camera_shake" => playing().and_then(|s| timed::shake(s, seconds)),
        "spin" => playing().and_then(timed::spin),
        "fly" => playing().and_then(|s| timed::fly(s, seconds)),
        "bare_hands" => playing().and_then(|s| tools::bare_hands(s, seconds)),
        "tool_jam" => playing().and_then(|s| tools::jam(s, seconds)),
        "random_tool" => playing().and_then(tools::random_tool),
        id => match timed::BOOSTS.iter().find(|b| b.id == id) {
            Some(boost) => playing().and_then(|s| timed::boost(s, boost, seconds)),
            None => match playing().and_then(|s| tools::start(s, id, seconds)) {
                Ok(true) => Ok(()),
                Ok(false) => Err(Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))),
                Err(reply) => Err(reply),
            },
        },
    };
    match done {
        Ok(()) => {
            tokio_mod_core::hud::say(request);
            Reply::Done
        }
        Err(reply) => reply,
    }
}

/// The ball rain, the timed effects and the screen, after the frame's requests ran.
pub fn tick(_: Obj) {
    static RAIN: Once = Once::new();
    static TIMED: Once = Once::new();
    static TOOLS: Once = Once::new();
    static HUD: Once = Once::new();
    // A failure that repeats every frame is logged once
    if let Err(e) = timed::tick() {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = balls::tick() {
        RAIN.log(&format!("Ball rain: {e}"));
    }
    if let Err(e) = tools::tick() {
        TOOLS.log(&format!("Tools: {e}"));
    }
    if let Err(e) = hud::tick() {
        HUD.log(&format!("The screen: {e}"));
    }
}

/// Drops what's still to fall.
pub fn stop() {
    balls::stop();
}

fn ui_state(session: Obj) -> Result<i32, String> {
    unbox::<i32>(method!("GolfYard.Gameplay", "GameSession", "get_State", 0)?.call(session, &mut [])?)
}

fn at_main_menu(session: Obj) -> Result<bool, String> {
    Ok(ui_state(session)? == field!("GolfYard.Gameplay", "UiState", "MainMenu")?.get_static::<i32>())
}

/// The game session: `not_in_game` without one or at its main menu, `busy` while it sets up.
fn session() -> Result<Obj, Reply> {
    let session = unity::service(class!("GolfYard.Gameplay", "GameSession"))?;
    if at_main_menu(session)? {
        return Err(Reply::fail(NOT_IN_GAME, "At the main menu"));
    }
    if economy_of(session)?.is_null() {
        return Err(busy("The game session is loading."));
    }
    Ok(session)
}

/// The session, for what moves the player or the balls: `busy` while the game is paused (its
/// pause stops time) or plays its finale, which both end by themselves.
fn playing() -> Result<Obj, Reply> {
    let session = session()?;
    if unity::paused()? {
        return Err(busy("The game is paused."));
    }
    if ui_state(session)? == field!("GolfYard.Gameplay", "UiState", "Finale")?.get_static::<i32>() {
        return Err(busy("The game is playing its finale."));
    }
    Ok(session)
}

/// The session's player, a PlayerController.
fn player(session: Obj) -> Result<Obj, Reply> {
    let player: Obj = field!("GolfYard.Gameplay", "GameSession", "player")?.get(session);
    if unity::alive(player) {
        Ok(player)
    } else {
        Err(busy("The player isn't there yet."))
    }
}

fn economy_of(session: Obj) -> Result<Obj, String> {
    method!("GolfYard.Gameplay", "GameSession", "get_Economy", 0)?.call(session, &mut [])
}

fn economy() -> Result<Obj, Reply> {
    Ok(economy_of(session()?)?)
}

fn cents(dollars: i32) -> Result<i64, String> {
    let per_dollar = field!("GolfYard.Gameplay", "Economy", "CentsPerDollar")?.get_static::<i64>();
    if per_dollar <= 0 {
        return Err(format!("Economy.CentsPerDollar reads {per_dollar}"));
    }
    Ok(i64::from(dollars) * per_dollar)
}

fn money_give(dollars: i32) -> Done {
    let economy = economy()?;
    let mut cents = cents(dollars)?;
    method!("GolfYard.Gameplay", "Economy", "EarnCents", 1)?.call(economy, &mut [arg(&mut cents)])?;
    Ok(())
}

/// Takes what's there when the amount is more than the balance.
fn money_take(dollars: i32) -> Done {
    let economy = economy()?;
    let balance = unbox::<i64>(method!("GolfYard.Gameplay", "Economy", "get_Cents", 0)?.call(economy, &mut [])?)?;
    let mut take = cents(dollars)?.min(balance);
    if take <= 0 {
        return Ok(());
    }
    let spent = method!("GolfYard.Gameplay", "Economy", "TrySpendCents", 1)?.call(economy, &mut [arg(&mut take)])?;
    if !unbox_bool(spent)? {
        return Err(format!("Economy.TrySpendCents refused {take} cents").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_has_each_action_once() {
        let catalog = super::catalog();
        let mut ids: Vec<_> = catalog.iter().map(|(id, _)| *id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), catalog.len());
        // Tokio's MOD_ACTIONS.ballpicker
        assert_eq!(catalog.len(), 33);
    }

    #[test]
    fn every_boost_is_in_the_catalog_with_seconds() {
        for boost in super::timed::BOOSTS {
            assert!(super::catalog().contains(&(boost.id, true)), "{}", boost.id);
        }
    }
}
