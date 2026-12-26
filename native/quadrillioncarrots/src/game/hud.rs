//! What viewers do, on the screen. What just happened goes in the game's own messages. What still runs has a
//! line with the seconds it has left and a clock that empties, a copy of the game's own for a bonus that ends
//! and in the same list. Both name the actions as Tokio does, in the streamer's language.

use super::{its, robots, taking, timed, tools, Scene};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::null_mut;
use tokio_mod_core::protocol::Request;
use tokio_mod_core::runtime::{
    arg, array_get, array_len, class, field, list_items, method, string, unbox, unbox_bool, Obj, Pin,
};
use tokio_mod_core::unity;

// UIMessageType.Gameplay and MessageAudioType.Silent
const GAMEPLAY: i32 = 1;
const SILENT: i32 = 1;

// The game shows one message at a time, for three seconds, and viewers' come together: the most at once, and the
// seconds each stays
const MESSAGES: usize = 6;
const STAYS: f32 = 5.0;

/// What happened, who set it off and with what ("Ana (Rose): Blackout 10 s"), in the game's own messages.
pub fn notice(request: &Request) -> Result<(), String> {
    if let Some(name) = &request.name {
        NAMES.with_borrow_mut(|names| names.insert(request.action.clone(), name.clone()));
    }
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
    let font = font(panel)?;
    let (who, cause) = (drawable(font, &request.who)?, drawable(font, &request.cause)?);
    // A SmartString: three words, the text among them
    let line = string(&notice_line(&Request { who, cause, ..request.clone() }));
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
    let label = there(field!("QuadrillionCarrots.UI", "MessageElement", "Text")?.get(message))?;
    there(method!("TMPro", "TMP_Text", "get_font", 0)?.call(label, &mut [])?)
}

/// What the game's font has of a text: the rest, emoji above all, would show as empty squares. None when
/// nothing's left.
fn drawable(font: Obj, text: &Option<String>) -> Result<Option<String>, String> {
    let has = method!("TMPro", "TMP_FontAsset", "HasCharacter", 3)?;
    let mut drawn = String::new();
    for c in text.iter().flat_map(|text| text.chars()) {
        // It takes a C# char, which holds no emoji
        let Ok(mut unit) = u16::try_from(u32::from(c)) else { continue };
        if c == ' ' || unbox_bool(has.call(font, &mut [arg(&mut unit), arg(&mut true), arg(&mut true)])?)? {
            drawn.push(c);
        }
    }
    let drawn = drawn.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok((!drawn.is_empty()).then_some(drawn))
}

fn notice_line(request: &Request) -> String {
    let what = request.text.clone().unwrap_or_else(|| in_words(&request.action));
    let line = match (&request.who, &request.cause) {
        (Some(who), Some(cause)) => format!("{who} ({cause}): {what}"),
        (Some(from), None) | (None, Some(from)) => format!("{from}: {what}"),
        (None, None) => what,
    };
    // The messages take rich text tags, which a viewer's name mustn't be able to write
    line.replace(['<', '>'], "")
}

/// An action Tokio sent without its name.
fn in_words(action: &str) -> String {
    action.replace('_', " ")
}

/// A running action's line.
struct Line {
    action: &'static str,
    // The game's BonusElement
    element: Pin,
    clock: Clock,
}

/// What a line shows.
#[derive(Default)]
struct Clock {
    // The most seconds it had left: it's full there
    whole: f64,
    // The seconds it says
    says: i64,
}

impl Clock {
    /// How full it is, and the seconds to say when they changed.
    fn turn(&mut self, left: f64) -> (f32, Option<i64>) {
        self.whole = self.whole.max(left);
        let says = left.ceil() as i64;
        let new = (says != self.says).then_some(says);
        self.says = says;
        ((left / self.whole) as f32, new)
    }
}

#[derive(Default)]
struct Hud {
    // The game's list of its own bonuses
    panel: Option<Pin>,
    lines: Vec<Line>,
}

thread_local! {
    static HUD: RefCell<Hud> = RefCell::default();
    // What Tokio calls each action, as it last sent it
    static NAMES: RefCell<HashMap<String, String>> = RefCell::default();
}

/// On every frame: a line for all that runs, and none for what ended.
pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = Vec::new();
    if let Some(scene) = Scene::find()? {
        running.extend(timed::running(now));
        running.extend(tools::running(&scene, now));
        running.extend(robots::running(now));
    }
    HUD.with_borrow_mut(|hud| if running.is_empty() && hud.lines.is_empty() { Ok(()) } else { hud.show(&running) })
}

impl Hud {
    fn show(&mut self, running: &[(&'static str, f64)]) -> Result<(), String> {
        let Some(panel) = self.panel()? else { return Ok(()) };
        for i in (0..self.lines.len()).rev() {
            let (action, element) = (self.lines[i].action, self.lines[i].element.get());
            let there = unity::alive(element);
            if !there || running.iter().all(|(id, _)| *id != action) {
                self.lines.remove(i).element.free();
                if there {
                    let object = unity::game_object(element)?;
                    method!("UnityEngine", "Object", "Destroy", 1)?.call(null_mut(), &mut [object])?;
                }
            }
        }
        for (action, left) in running {
            let at = match self.lines.iter().position(|line| line.action == *action) {
                Some(at) => at,
                None => {
                    self.lines.push(Line { action, element: Pin::new(copy(panel)?), clock: Clock::default() });
                    self.lines.len() - 1
                }
            };
            self.lines[at].show(*left)?;
        }
        // The game hides its list while it has no bonus of its own
        let theirs = field!("QuadrillionCarrots.UI", "BonusPanel", "_isVisible")?.get::<u8>(panel) != 0;
        let group: Obj = field!("QuadrillionCarrots.UI", "BonusPanel", "_canvasGroup")?.get(panel);
        let mut alpha = if theirs || !self.lines.is_empty() { 1.0f32 } else { 0.0 };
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

impl Line {
    fn show(&mut self, left: f64) -> Result<(), String> {
        let element = self.element.get();
        let (mut full, seconds) = self.clock.turn(left);
        let clock: Obj = field!("QuadrillionCarrots.UI", "BonusElement", "_timeFill")?.get(element);
        method!("UnityEngine.UI", "Image", "set_fillAmount", 1)?.call(clock, &mut [arg(&mut full)])?;
        if let Some(seconds) = seconds {
            let name = NAMES.with_borrow(|names| names.get(self.action).cloned());
            let text = format!("{} {seconds} s", name.unwrap_or_else(|| in_words(self.action)));
            let label: Obj = field!("QuadrillionCarrots.UI", "BonusElement", "_label")?.get(element);
            method!("TMPro", "TMP_Text", "set_text", 1)?.call(label, &mut [string(&text)])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_says_what_happened_who_did_it_and_why_without_tags() {
        let line = |who: Option<&str>, cause: Option<&str>, text: Option<&str>| {
            let some = |s: Option<&str>| s.map(String::from);
            let action = "carrot_rain".into();
            notice_line(&Request { action, who: some(who), cause: some(cause), text: some(text), ..Request::default() })
        };
        assert_eq!(line(Some("Ana"), Some("Rose"), Some("Carrot rain ×50")), "Ana (Rose): Carrot rain ×50");
        assert_eq!(line(Some("<size=900>Ana"), None, Some("Carrot rain")), "size=900Ana: Carrot rain");
        assert_eq!(line(None, Some("Music change"), Some("Carrot rain")), "Music change: Carrot rain");
        assert_eq!(line(None, None, None), "carrot rain");
    }

    #[test]
    fn a_clock_empties_and_fills_up_again_with_more_seconds() {
        let mut clock = Clock::default();
        assert_eq!(clock.turn(10.0), (1.0, Some(10)));
        assert_eq!(clock.turn(9.5), (0.95, None));
        assert_eq!(clock.turn(4.0), (0.4, Some(4)));
        // Three more seconds, then more than it ever had
        assert_eq!(clock.turn(7.0), (0.7, Some(7)));
        assert_eq!(clock.turn(20.0), (1.0, Some(20)));
        assert_eq!(clock.turn(0.0), (0.0, Some(0)));
    }
}
