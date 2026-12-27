//! What viewers do, on the screen: the core's notices, in the game's own font. Only the streamer sees them.

use super::{body, climber, status, timed, world};
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::runtime::{field, method, unbox_bool, Obj};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font,
    letters: 29.0,
    ink: Color::rgb(0xEFE9D2),
    numbers: 0xEFE9D2,
    paper: Color::rgba(0x2A2114, 0.66),
    edge: Color::rgb(0xE1DCC4),
    line: 3.0,
    corner: 15.0,
    ring: Color::rgb(0x6FC22B),
    track: Color::rgba(0xE1DCC4, 0.25),
    // Under the bar the game has there while the scout is out, and whom they're watching
    top: 165.0,
    up: 0.0,
};

pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = timed::running(now);
    running.extend(body::running(now));
    running.extend(world::running(now)?);
    if status::any_running() {
        if let Ok(me) = climber() {
            running.extend(status::running(&me)?);
        }
    }
    hud::tick(&LOOK, &running, island)
}

/// One of the island's own objects that never moves, during the climb. Not while the game's menu is open, which goes on
/// behind it.
fn island() -> Result<Option<Obj>, String> {
    if climber().is_err() || menu()? {
        return Ok(None);
    }
    let days: Obj = field!("", "DayNightManager", "instance")?.get_static();
    Ok(unity::alive(days).then_some(days))
}

fn menu() -> Result<bool, String> {
    let screen: Obj = field!("", "GUIManager", "instance")?.get_static();
    if !unity::alive(screen) {
        return Ok(false);
    }
    let menu: Obj = field!("", "GUIManager", "pauseMenu")?.get(screen);
    unbox_bool(method!("UnityEngine", "GameObject", "get_activeInHierarchy", 0)?.call(menu, &mut [])?)
}

fn font() -> Result<Obj, String> {
    let screen: Obj = field!("", "GUIManager", "instance")?.get_static();
    if !unity::alive(screen) {
        return Ok(screen);
    }
    hud::font_of(field!("", "GUIManager", "interactNameText")?.get(screen))
}
