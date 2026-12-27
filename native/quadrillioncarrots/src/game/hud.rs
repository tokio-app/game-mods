//! What viewers do, on the screen. What just happened goes in the game's own messages. What still runs has a
//! line with the seconds it has left, or how much of it is still to come, and a clock that empties: a copy of the
//! game's own for a bonus that ends, and in the same list. Both name the actions as Tokio does, in the streamer's
//! language. The carrots still to pick up are on the core's counter, at the top.

use super::{carrots, its, robots, taking, timed, tools, Scene};
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::notice::{self, Left, Line, COUNTER};
use tokio_mod_core::protocol::Request;
use tokio_mod_core::runtime::{
    arg, array_get, array_items, array_len, class, field, list_items, method, string, unbox, Obj, Pin,
};
use tokio_mod_core::unity;

// UIMessageType.Gameplay and MessageAudioType.Silent
const GAMEPLAY: i32 = 1;
const SILENT: i32 = 1;

// The game shows one message at a time, for three seconds, and viewers' come together: the most at once, and the
// seconds each stays
const MESSAGES: usize = 6;
const STAYS: f32 = 5.0;

// The counter, as the game's own for the player's coins
const LOOK: Look = Look {
    font: coins_font,
    letters: 25.0,
    ink: Color::rgb(0x395D3F),
    numbers: 0x395D3F,
    paper: Color::rgb(0xF2F3DE),
    edge: Color::rgb(0xB0C18C),
    line: 3.0,
    corner: 35.0,
    // Its messages and lines are the game's
    ring: Color::rgb(0),
    track: Color::rgb(0),
    top: 106.0,
    up: 0.0,
};
// Under the game's own at the top (`covered`)
const LOWER: Look = Look { top: LOOK.top + 82.0, ..LOOK };
const BOLD: usize = 7;

/// What happened, who set it off and with what ("Ana (Rose): Blackout 10 s"), in the game's own messages.
pub fn notice(request: &Request) -> Result<(), String> {
    let ui: Obj = field!("QuadrillionCarrots", "Game", "<UI>k__BackingField")?.get_static();
    if ui.is_null() {
        return Ok(());
    }
    let manager = there(its!(ui, "_messageManager")?.get(ui))?;
    let panels: Obj = field!("QuadrillionCarrots.UI", "MessageManager", "_panels")?.get(manager);
    if array_len(panels) <= GAMEPLAY as usize {
        return Err("The game has no list of messages".into());
    }
    let panel = there(array_get(panels, GAMEPLAY as usize))?;
    make_room(panel)?;
    // A SmartString: three words, the text among them. The messages take rich text tags
    let line = string(&notice::plain(&hud::what(font(panel)?, request)?));
    let text = method!("TryMyGames.Common", "SmartString", "FromString", 1)?.call(null_mut(), &mut [line])?;
    let mut text: [usize; 3] = unbox(text)?;
    taking!(ui, "SmartString", "UIMessageType", "MessageAudioType")?
        .call(ui, &mut [arg(&mut text), arg(&mut { GAMEPLAY }), arg(&mut { SILENT })])?;
    Ok(())
}

/// One of the game's own pieces of the screen: nothing can be read from one that's gone.
fn there(piece: Obj) -> Result<Obj, String> {
    if unity::alive(piece) {
        Ok(piece)
    } else {
        Err("A piece of the game's screen is gone".into())
    }
}

/// Has the game's list show several messages, and the oldest leave when there are too many.
fn make_room(panel: Obj) -> Result<(), String> {
    // Its layout is off, for the one: more would lie on top of each other. And once it's full, the game takes out
    // the newest: this one never is
    let layout = class!("UnityEngine.UI", "VerticalLayoutGroup")?;
    let layout = there(unity::get_component(unity::game_object(panel)?, layout)?)?;
    method!("UnityEngine", "Behaviour", "set_enabled", 1)?.call(layout, &mut [arg(&mut true)])?;
    field!("QuadrillionCarrots.UI", "MessagePanel", "_maxDisplayCount")?.set(panel, i32::MAX);
    field!("QuadrillionCarrots.UI", "MessagePanel", "_displayTime")?.set(panel, STAYS);
    let shown = list_items(field!("QuadrillionCarrots.UI", "MessagePanel", "_activeMessages")?.get(panel))?;
    for old in shown.iter().rev().skip(MESSAGES - 1) {
        field!("QuadrillionCarrots.UI", "MessageElement", "DespawnTime")?.set(*old, 0f32);
    }
    Ok(())
}

/// The font the messages are in.
fn font(panel: Obj) -> Result<Obj, String> {
    let message = there(field!("QuadrillionCarrots.UI", "MessagePanel", "_textPrefab")?.get(panel))?;
    there(hud::font_of(field!("QuadrillionCarrots.UI", "MessageElement", "Text")?.get(message))?)
}

/// The game's screen while playing, null at the main menu.
fn screen() -> Result<Obj, String> {
    unity::find_any(class!("QuadrillionCarrots.UI", "HUDScreen")?)
}

/// Whether the game shows something at the top itself: its tutorial, or how much health a boss has left.
fn covered() -> Result<bool, String> {
    let screen = screen()?;
    if !unity::alive(screen) {
        return Ok(false);
    }
    let tutorial = there(field!("QuadrillionCarrots.UI", "HUDScreen", "_tutorialPanel")?.get(screen))?;
    let boss = field!("QuadrillionCarrots.UI", "HUDScreen", "_bossHealthBar")?.get(screen);
    for piece in [unity::game_object(tutorial)?, there(boss)?] {
        if unity::is_active(piece)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The font of the player's coins at the top: the bold one of the text's own, where there is one.
fn coins_font() -> Result<Obj, String> {
    let screen = screen()?;
    if !unity::alive(screen) {
        return Ok(null_mut());
    }
    let coins = there(field!("QuadrillionCarrots.UI", "HUDScreen", "_coinCounter")?.get(screen))?;
    let font = there(hud::font_of(field!("QuadrillionCarrots.UI", "ResourceCounterElement", "_amount")?.get(coins))?)?;
    // By weight in hundreds, each upright and in italics
    let weights = method!("TMPro", "TMP_FontAsset", "get_fontWeightTable", 0)?.call(font, &mut [])?;
    let bold = if array_len(weights) > BOLD {
        unsafe { array_items::<[Obj; 2]>(weights).add(BOLD).read()[0] }
    } else {
        null_mut()
    };
    Ok(if unity::alive(bold) { bold } else { font })
}

/// A line of ours in the game's list.
struct Row {
    action: &'static str,
    // The game's BonusElement
    element: Pin,
    // The amount it says
    amount: Option<String>,
}

#[derive(Default)]
struct Hud {
    // The game's list of its own bonuses
    panel: Option<Pin>,
    rows: Vec<Row>,
}

thread_local! {
    static HUD: RefCell<Hud> = RefCell::default();
}

/// On every frame: a line for all that runs, and none for what ended.
pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = Vec::new();
    if let Some(scene) = Scene::find()? {
        let timed = timed::running(now).into_iter().chain(tools::running(&scene, now)).chain(robots::running(now));
        running.extend(timed.map(|(action, left)| (action, Left::Seconds(left))));
        running.extend(carrots::running());
    }
    let (counter, lines): (Vec<Line>, Vec<Line>) =
        notice::lines(&running).into_iter().partition(|line| line.action == COUNTER);
    let look = if !counter.is_empty() && covered()? { &LOWER } else { &LOOK };
    hud::draw(look, counter, || {
        let Some(scene) = Scene::find()? else { return Ok(None) };
        // The game hides its own while the player can't act
        Ok((!scene.blocked()?).then_some(scene.player))
    })?;
    HUD.with_borrow_mut(|hud| if lines.is_empty() && hud.rows.is_empty() { Ok(()) } else { hud.show(&lines) })
}

impl Hud {
    fn show(&mut self, lines: &[Line]) -> Result<(), String> {
        let Some(panel) = self.panel()? else { return Ok(()) };
        for i in (0..self.rows.len()).rev() {
            let (action, element) = (self.rows[i].action, self.rows[i].element.get());
            let there = unity::alive(element);
            if !there || lines.iter().all(|line| line.action != action) {
                self.rows.remove(i).element.free();
                if there {
                    let object = unity::game_object(element)?;
                    method!("UnityEngine", "Object", "Destroy", 1)?.call(null_mut(), &mut [object])?;
                }
            }
        }
        for line in lines {
            let at = match self.rows.iter().position(|row| row.action == line.action) {
                Some(at) => at,
                None => {
                    self.rows.push(Row { action: line.action, element: Pin::new(copy(panel)?), amount: None });
                    self.rows.len() - 1
                }
            };
            self.rows[at].show(line)?;
        }
        // The game hides its list while it has no bonus of its own
        let theirs = field!("QuadrillionCarrots.UI", "BonusPanel", "_isVisible")?.get::<u8>(panel) != 0;
        let group: Obj = field!("QuadrillionCarrots.UI", "BonusPanel", "_canvasGroup")?.get(panel);
        let mut alpha = if theirs || !self.rows.is_empty() { 1.0f32 } else { 0.0 };
        method!("UnityEngine", "CanvasGroup", "set_alpha", 1)?.call(group, &mut [arg(&mut alpha)])?;
        Ok(())
    }

    fn panel(&mut self) -> Result<Option<Obj>, String> {
        if let Some(panel) = self.panel.as_ref().map(Pin::get).filter(|panel| unity::alive(*panel)) {
            return Ok(Some(panel));
        }
        let found = unity::first_in(unity::find_all(class!("QuadrillionCarrots.UI", "BonusPanel")?)?, |_| Ok(true))?;
        if let Some(old) = std::mem::replace(&mut self.panel, found.map(Pin::new)) {
            old.free();
        }
        Ok(found)
    }
}

/// A new line at the end of the game's list.
fn copy(panel: Obj) -> Result<Obj, String> {
    let line = there(field!("QuadrillionCarrots.UI", "BonusPanel", "_bonusPrefab")?.get(panel))?;
    let list = there(field!("QuadrillionCarrots.UI", "BonusPanel", "_content")?.get(panel))?;
    // Found before the copy is made, or there'd be one more on every frame
    let set_enabled = method!("UnityEngine", "Behaviour", "set_enabled", 1)?;
    let copy = method!("UnityEngine", "Object", "Instantiate", 3, "UnityEngine.Object", "Transform", "Boolean")?
        .call(null_mut(), &mut [line, list, arg(&mut false)])?;
    // It would look for the bonus it's about
    set_enabled.call(copy, &mut [arg(&mut false)])?;
    Ok(copy)
}

impl Row {
    fn show(&mut self, line: &Line) -> Result<(), String> {
        let element = self.element.get();
        let clock: Obj = field!("QuadrillionCarrots.UI", "BonusElement", "_timeFill")?.get(element);
        method!("UnityEngine.UI", "Image", "set_fillAmount", 1)?.call(clock, &mut [arg(&mut { line.full })])?;
        if self.amount.as_ref() != Some(&line.amount) {
            self.amount = Some(line.amount.clone());
            let label: Obj = field!("QuadrillionCarrots.UI", "BonusElement", "_label")?.get(element);
            let text = string(&format!("{} {}", line.name, line.amount));
            method!("TMPro", "TMP_Text", "set_text", 1)?.call(label, &mut [text])?;
        }
        Ok(())
    }
}
