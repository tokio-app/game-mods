//! What viewers do, on the screen: the core's notices, in the font and colors of the game's own panels, which it draws
//! without Unity's UI.

use super::{coins, timed, tools, Scene};
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::runtime::{field, Obj};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font: || Ok(field!("GoldDigger", "VaultUI", "_bold")?.get_static()),
    letters: 31.0,
    ink: Color::rgb(0xF3E7C8),
    numbers: 0xFFC233,
    paper: Color::rgba(0x2C2F28, 0.95),
    edge: Color::rgb(0x11110C),
    line: 4.0,
    corner: 9.0,
    ring: Color::rgb(0xFFC233),
    track: Color::rgb(0x55574C),
    top: 100.0,
    up: 0.0,
};

pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = timed::running(now);
    running.extend(tools::running(now));
    running.extend(coins::running());
    hud::tick(&LOOK, &running, vault)
}

/// The vault's own object, while the player can act.
fn vault() -> Result<Option<Obj>, String> {
    let Some(scene) = Scene::find()? else { return Ok(None) };
    Ok((!scene.blocked()?).then_some(scene.controller))
}
