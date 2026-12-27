//! What viewers do, on the screen: the core's notices, in the font and colors of the game's own.

use super::{events, gear, timed, Scene};
use std::ptr::null_mut;
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::runtime::{array_get, array_len, field, Class, Obj};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font,
    letters: 27.0,
    ink: Color::rgb(0xFFFFFF),
    numbers: 0xFFC83D,
    paper: Color::rgba(0x232129, 0.86),
    edge: Color::rgba(0x8F8C96, 0.55),
    line: 2.0,
    corner: 15.0,
    ring: Color::rgb(0x8CEB9B),
    track: Color::rgba(0xFFFFFF, 0.18),
    top: 100.0,
    up: 0.0,
};

pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = timed::running(now);
    running.extend(events::running(now));
    running.extend(gear::running(now));
    hud::tick(&LOOK, &running, vault)
}

/// An object that's there in every run, while the player can act.
fn vault() -> Result<Option<Obj>, String> {
    let Some(scene) = Scene::find()? else { return Ok(None) };
    if scene.blocked()? {
        return Ok(None);
    }
    scene.stream().map(Some)
}

/// The font of the game's own messages.
fn font() -> Result<Obj, String> {
    let feed: Obj = field!("Game.UI.Hud", "HudToastFeed", "<Instance>k__BackingField")?.get_static();
    if !unity::alive(feed) {
        return Ok(null_mut());
    }
    let rows: Obj = field!("Game.UI.Hud", "HudToastFeed", "rows")?.get(feed);
    if array_len(rows) == 0 {
        return Ok(null_mut());
    }
    let row = array_get(rows, 0);
    hud::font_of(Class::of(row).field("text")?.get(row))
}
