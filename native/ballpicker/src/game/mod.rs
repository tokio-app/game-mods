//! Ball Picker's actions (Tokio's MOD_ACTIONS.ballpicker), run on the main thread from the per-frame
//! tick. The tick runs on every frame, menus included, so each action checks for a game session.

use tokio_mod_core::protocol::{busy, Done, Reply, Request, NOT_IN_GAME, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, class, field, method, unbox, unbox_bool, Obj};
use tokio_mod_core::unity;

/// Each action id, and whether it takes an amount.
const ACTIONS: &[(&str, bool)] = &[("money_give", true), ("money_take", true)];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS.to_vec()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    let done = match request.action.as_str() {
        "money_give" => money_give(request.amount),
        "money_take" => money_take(request.amount),
        id => Err(Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))),
    };
    done.err().unwrap_or(Reply::Done)
}

/// The work spread over frames: none yet.
pub fn tick(_: Obj) {}

/// The session's Economy: `not_in_game` without a session or at its main menu, `busy` while the
/// session sets up.
fn economy() -> Result<Obj, Reply> {
    let session = unity::service(class!("GolfYard.Gameplay", "GameSession"))?;
    let state = unbox::<i32>(method!("GolfYard.Gameplay", "GameSession", "get_State", 0)?.call(session, &mut [])?)?;
    if state == field!("GolfYard.Gameplay", "UiState", "MainMenu")?.get_static::<i32>() {
        return Err(Reply::fail(NOT_IN_GAME, "At the main menu"));
    }
    let economy = method!("GolfYard.Gameplay", "GameSession", "get_Economy", 0)?.call(session, &mut [])?;
    if economy.is_null() {
        return Err(busy("The game session is loading."));
    }
    Ok(economy)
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
        assert_eq!(catalog, [("money_give", true), ("money_take", true)]);
    }
}
