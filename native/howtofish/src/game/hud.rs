//! What viewers do, on the screen: the core's notices, in the font of the game's own money.

use super::{fish, hands, timed, world, Me};
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::notice::Left;
use tokio_mod_core::runtime::{field, Obj};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font,
    letters: 28.0,
    ink: Color::rgb(0xFFFFFF),
    // As the game's own boxes: its tutorial's title, and the line around the money
    numbers: 0xFF7A3C,
    paper: Color::rgba(0x141822, 0.6),
    edge: Color::rgb(0xFFFFFF),
    line: 2.5,
    corner: 10.0,
    ring: Color::rgb(0xFF7A3C),
    track: Color::rgba(0xFFFFFF, 0.22),
    top: 110.0,
    up: 0.0,
};
// Under a boss's health at the top, and what the game counts down there before one leaves
const LOWER: Look = Look { top: 240.0, ..LOOK };

pub fn tick() -> Result<(), String> {
    let mut running: Vec<_> = timed::running().into_iter().map(|(id, left)| (id, Left::Seconds(left))).collect();
    running.extend(hands::running());
    running.extend(world::running());
    running.push(fish::running());
    hud::tick(if world::boss_there()?.is_null() { &LOOK } else { &LOWER }, &running, || {
        // The game hides its own behind a menu, and goes on
        let playing = Me::find()?.map_or(Ok(false), |me| me.blocked().map(|blocked| !blocked))?;
        let game: Obj = field!("", "GameInfo", "_instance")?.get_static();
        Ok((playing && unity::alive(game)).then_some(game))
    })
}

fn font() -> Result<Obj, String> {
    let screen: Obj = field!("", "PlayerUI", "_instance")?.get_static();
    if !unity::alive(screen) {
        return Ok(screen);
    }
    let money: Obj = field!("", "PlayerUI", "_moneyUI")?.get(screen);
    if !unity::alive(money) {
        return Ok(money);
    }
    hud::font_of(field!("", "MoneyUI", "_moneyText")?.get(money))
}
