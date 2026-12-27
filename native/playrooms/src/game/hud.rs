//! What viewers do, on the screen: the core's notices, in the font of the game's own cash.

use super::{balls, creature, effects, foods, tools};
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::notice::Left;
use tokio_mod_core::runtime::{field, Obj};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font,
    letters: 27.0,
    ink: Color::rgb(0xFFFFFF),
    numbers: 0xFFD23E,
    paper: Color::rgba(0x0D0D12, 0.72),
    edge: Color::rgb(0),
    line: 0.0,
    corner: 10.0,
    ring: Color::rgb(0xFFFFFF),
    track: Color::rgba(0xFFFFFF, 0.22),
    top: 110.0,
    up: 0.0,
};

pub fn tick(day: Obj) -> Result<(), String> {
    let now = unity::time()?;
    let mut running = balls::running();
    running.extend(foods::running(now));
    running.extend(effects::running(now)?);
    running.extend(tools::running(now.into()));
    if creature::harmless() {
        running.push(("creature_harmless", Left::On));
    }
    // The game hides its own while it's paused, and its actions go on
    hud::tick(&LOOK, &running, || Ok((!unity::paused()?).then_some(day)))
}

fn font() -> Result<Obj, String> {
    let cash: Obj = field!("TwoPixels.UserInterfaces.HUD", "CashHUD", "<Main>k__BackingField")?.get_static();
    if !unity::alive(cash) {
        return Ok(cash);
    }
    hud::font_of(field!("TwoPixels.UserInterfaces.HUD", "CashHUD", "cashText")?.get(cash))
}
