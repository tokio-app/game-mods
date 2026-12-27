//! The game's tools and its cart: which ones the player has, as viewers have it, and what one of them does to the player.
//!
//! What viewers hand over or take away lasts until the save is loaded again, or for some seconds. The game may save at
//! any moment, and it saves which tools the player bought (`ToolBelt.OwnedMask`), so that's never touched: nothing is
//! bought for them, and nothing they bought is lost. The game goes by it when the player picks a tool, so ours comes right
//! after, in the same frame: a lent tool goes in hand, and a confiscated one out of it. The tool bar is told the same way.

use super::{playing, Done};
use std::cell::RefCell;
use std::sync::OnceLock;
use tokio_mod_core::lent::{self, Said, WAYS};
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{not_now, Reply};
use tokio_mod_core::runtime::{arg, array_get, array_items, array_len, class, field, method, unbox_bool, Obj, Pin};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity;

// The game's ToolSlot. The cart is none
const HAND: i32 = 0;
const CART: i32 = -1;

/// What viewers hand over and take away: the game's slot of each, and what its actions start with.
const LENT: [(i32, &str); 4] = [(1, "sweeper"), (2, "picker"), (4, "vacuum"), (CART, "cart")];

#[derive(Default)]
struct Tools {
    // The GameSession they're in, compared only: loaded again, the player has what they bought
    session: usize,
    each: [Said; LENT.len()],
    // Until when the player has bare hands, and nothing works
    bare: Timer,
    jam: Timer,
    // Whether it's us who locked the tools, and the one that was in hand
    locked: Option<i32>,
    // The tool in hand on the last frame
    hand: i32,
    // Whether the tool bar shows ours
    shown: bool,
}

impl Tools {
    /// Nothing said, and nothing left to put back.
    fn idle(&self) -> bool {
        !self.shown && self.locked.is_none() && !self.bare.on() && !self.jam.on() && !self.said()
    }

    fn said(&self) -> bool {
        self.each.iter().any(|said| said.has().is_some())
    }

    /// Whether the player has something, if viewers said.
    fn ours(&self, slot: i32) -> Option<bool> {
        if self.bare.on() && slot != CART {
            return Some(false);
        }
        LENT.iter().zip(&self.each).find(|((lent, _), _)| *lent == slot).and_then(|(_, said)| said.has())
    }
}

thread_local! {
    static TOOLS: RefCell<Tools> = RefCell::default();
    // The game's screen (NoesisGameUI)
    static SCREEN: RefCell<Option<Pin>> = const { RefCell::new(None) };
}

/// The actions that hand something over or take it away, and whether each takes an amount: its seconds.
pub fn actions() -> &'static [(String, bool)] {
    static IDS: OnceLock<Vec<(String, bool)>> = OnceLock::new();
    IDS.get_or_init(|| lent::actions(LENT.map(|(_, name)| name)))
}

/// The session's tools, with what was said in another forgotten.
fn with<T>(session: Obj, change: impl FnOnce(&mut Tools) -> T) -> T {
    TOOLS.with_borrow_mut(|tools| {
        if tools.session != session as usize {
            *tools = Tools { session: session as usize, ..Tools::default() };
        }
        change(tools)
    })
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(session: Obj, id: &str, seconds: f64) -> Result<bool, Reply> {
    let Some(at) = actions().iter().position(|(action, _)| action == id) else { return Ok(false) };
    let ((slot, _), (_, on, timed)) = (LENT[at / WAYS.len()], WAYS[at % WAYS.len()]);
    if !there(session, slot)? {
        return Err(not_now("The game has no such tool."));
    }
    let (has, now) = (has(session, slot)?, f64::from(unity::time()?));
    with(session, |tools| {
        let said = &mut tools.each[at / WAYS.len()];
        if !said.changes(has, on, timed) {
            return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
        }
        said.say(on, timed.then_some((now, seconds)));
        Ok(())
    })?;
    if on && slot != CART && with(session, |tools| tools.locked.is_none() && !tools.bare.on()) && !locked(session)? {
        apply(session, slot)?;
    }
    settle(session)?;
    Ok(true)
}

pub fn bare_hands(session: Obj, seconds: f64) -> Done {
    let now = f64::from(unity::time()?);
    with(session, |tools| tools.bare.add(now, seconds));
    Ok(settle(session)?)
}

/// Neither the tools nor the hands pick anything up.
pub fn jam(session: Obj, seconds: f64) -> Done {
    let now = f64::from(unity::time()?);
    with(session, |tools| tools.jam.add(now, seconds));
    Ok(())
}

/// Another of the player's tools in hand.
pub fn random_tool(session: Obj) -> Done {
    if locked(session)? {
        return Err(not_now("The player can't change tools now."));
    }
    let now = in_hand(session)?;
    let mut others = Vec::new();
    for slot in order(session)? {
        if slot != now && has(session, slot)? && there(session, slot)? {
            others.push(slot);
        }
    }
    if others.is_empty() {
        return Err(not_now("The player has no other tool."));
    }
    Ok(apply(session, unity::pick(&others))?)
}

/// What's lent, taken or stopped for now, and the seconds it has left.
pub fn running(now: f64) -> Vec<(&'static str, Left)> {
    TOOLS.with_borrow(|tools| {
        let lent = tools.each.iter().enumerate().filter_map(|(at, said)| {
            let (way, left) = said.left(now)?;
            Some((actions()[at * WAYS.len() + way].0.as_str(), left))
        });
        let stopped = [("bare_hands", &tools.bare), ("tool_jam", &tools.jam)];
        let stopped = stopped.into_iter().filter_map(|(id, timer)| Some((id, timer.left(now)?)));
        lent.chain(stopped).map(|(id, left)| (id, Left::Seconds(left))).collect()
    })
}

/// On every frame, after the game had its own.
pub fn tick() -> Result<(), String> {
    if TOOLS.with_borrow(Tools::idle) {
        return Ok(());
    }
    let session = unity::find_any(class!("GolfYard.Gameplay", "GameSession")?)?;
    // What viewers said goes with the session, and the main menu ends it
    if !unity::alive(session) || super::at_main_menu(session)? {
        TOOLS.take();
        return Ok(());
    }
    let playing = playing().is_ok();
    let now = f64::from(unity::time()?);
    // Another session has none of it
    let jammed = with(session, |tools| {
        tools.each.iter_mut().for_each(|said| _ = said.over(now));
        tools.bare.ended(now);
        tools.jam.ended(now);
        tools.jam.on()
    });
    lock(session, jammed)?;
    if playing && !locked(session)? {
        if let Some(slot) = picked(session)? {
            if slot != in_hand(session)? && has(session, slot)? && there(session, slot)? {
                apply(session, slot)?;
                hush()?;
            }
        }
    }
    settle(session)
}

/// Locks everything the player picks balls up with, as the game does in the cart, or gives it back.
fn lock(session: Obj, jammed: bool) -> Result<(), String> {
    let ours = with(session, |tools| tools.locked);
    // Getting out of the cart unlocks them too
    if jammed && !locked(session)? {
        let hand = in_hand(session)?;
        with(session, |tools| tools.locked.get_or_insert(hand).to_owned());
        set_locked(session, true)?;
    }
    if let (false, Some(hand)) = (jammed, ours) {
        with(session, |tools| tools.locked = None);
        if !driving(session)? {
            set_locked(session, false)?;
            if hand != HAND && has(session, hand)? {
                apply(session, hand)?;
            }
        }
    }
    Ok(())
}

/// Has the player's hand, the tool bar and the cart match what viewers said.
fn settle(session: Obj) -> Result<(), String> {
    let hand = in_hand(session)?;
    if hand != HAND && !has(session, hand)? {
        // Picked by its key: back to the one they had
        let last = with(session, |tools| tools.hand);
        let back = if last != hand && has(session, last)? { last } else { HAND };
        apply(session, back)?;
    }
    let hand = in_hand(session)?;
    let ours = with(session, |tools| {
        tools.hand = hand;
        tools.said() || tools.bare.on()
    });
    if ours || with(session, |tools| tools.shown) {
        show(session, hand)?;
        with(session, |tools| tools.shown = ours);
    }
    cart_there(session)
}

/// The tool the player picked on this frame, by its key or with the wheel.
fn picked(session: Obj) -> Result<Option<i32>, String> {
    let (belt, order) = (belt(session)?, order(session)?);
    let keys: Obj = field!("GolfYard.Gameplay", "ToolBelt", "_slots")?.get(belt);
    for (i, slot) in order.iter().enumerate().take(array_len(keys)) {
        if pressed(array_get(keys, i))? {
            return Ok(Some(*slot));
        }
    }
    let back = pressed(field!("GolfYard.Gameplay", "ToolBelt", "_prev")?.get(belt))?;
    if !back && !pressed(field!("GolfYard.Gameplay", "ToolBelt", "_next")?.get(belt))? {
        return Ok(None);
    }
    let mut has_each = Vec::new();
    for slot in &order {
        has_each.push(*slot == HAND || (has(session, *slot)? && there(session, *slot)?));
    }
    Ok(next(&order, &has_each, with(session, |tools| tools.hand), back))
}

/// The next tool the player has, one way or the other, as the game goes through them.
fn next(order: &[i32], has: &[bool], hand: i32, back: bool) -> Option<i32> {
    let at = order.iter().position(|slot| *slot == hand).unwrap_or(0);
    let step = if back { order.len() - 1 } else { 1 };
    (1..=order.len()).map(|i| (at + i * step) % order.len()).find(|i| has[*i]).map(|i| order[i])
}

fn pressed(action: Obj) -> Result<bool, String> {
    if action.is_null() {
        return Ok(false);
    }
    unbox_bool(method!("UnityEngine.InputSystem", "InputAction", "WasPressedThisFrame", 0)?.call(action, &mut [])?)
}

/// The session's ToolBelt.
fn belt(session: Obj) -> Result<Obj, String> {
    let belt: Obj = field!("GolfYard.Gameplay", "GameSession", "toolBelt")?.get(session);
    if unity::alive(belt) {
        Ok(belt)
    } else {
        Err("The player has no ToolBelt".into())
    }
}

/// The tools in the order of their keys, the hand first.
fn order(session: Obj) -> Result<Vec<i32>, String> {
    belt(session)?;
    let order: Obj = field!("GolfYard.Gameplay", "ToolBelt", "KeyOrder")?.get_static();
    Ok(unsafe { std::slice::from_raw_parts(array_items::<i32>(order), array_len(order)) }.to_vec())
}

fn in_hand(session: Obj) -> Result<i32, String> {
    Ok(field!("GolfYard.Gameplay", "ToolBelt", "<Current>k__BackingField")?.get(belt(session)?))
}

/// Whether the game has it at all.
fn there(session: Obj, mut slot: i32) -> Result<bool, String> {
    if slot == HAND || slot == CART {
        return Ok(slot == HAND || unity::alive(cart(session)?));
    }
    let get = method!("GolfYard.Gameplay", "ToolBelt", "GetTool", 1)?;
    Ok(unity::alive(get.call(belt(session)?, &mut [arg(&mut slot)])?))
}

/// Whether the player has it: what viewers said last, or what they earned in the game.
fn has(session: Obj, mut slot: i32) -> Result<bool, String> {
    if let Some(ours) = with(session, |tools| tools.ours(slot)) {
        return Ok(ours);
    }
    match slot {
        HAND => Ok(true),
        CART => {
            let earned = method!("GolfYard.Gameplay", "GameSession", "get_CartRewardUnlocked", 0)?;
            unbox_bool(earned.call(session, &mut [])?)
        }
        _ => {
            let owned = method!("GolfYard.Gameplay", "ToolBelt", "IsOwned", 1)?;
            unbox_bool(owned.call(belt(session)?, &mut [arg(&mut slot)])?)
        }
    }
}

/// Puts a tool in the player's hands, bought or not.
fn apply(session: Obj, mut slot: i32) -> Result<(), String> {
    method!("GolfYard.Gameplay", "ToolBelt", "Apply", 1)?.call(belt(session)?, &mut [arg(&mut slot)])?;
    Ok(())
}

fn locked(session: Obj) -> Result<bool, String> {
    Ok(field!("GolfYard.Gameplay", "ToolBelt", "_locked")?.get::<u8>(belt(session)?) != 0)
}

fn set_locked(session: Obj, mut on: bool) -> Result<(), String> {
    method!("GolfYard.Gameplay", "ToolBelt", "set_Locked", 1)?.call(belt(session)?, &mut [arg(&mut on)])?;
    Ok(())
}

fn cart(session: Obj) -> Result<Obj, String> {
    Ok(field!("GolfYard.Gameplay", "GameSession", "cart")?.get(session))
}

fn driving(session: Obj) -> Result<bool, String> {
    let cart = cart(session)?;
    if !unity::alive(cart) {
        return Ok(false);
    }
    unbox_bool(method!("GolfYard.Gameplay", "CartController", "get_IsDriving", 0)?.call(cart, &mut [])?)
}

/// Has the cart there or not. It takes the player out first, where the game's own exit puts them.
fn cart_there(session: Obj) -> Result<(), String> {
    let cart = cart(session)?;
    if !unity::alive(cart) {
        return Ok(());
    }
    let object = unity::game_object(cart)?;
    let there = unbox_bool(method!("UnityEngine", "GameObject", "get_activeSelf", 0)?.call(object, &mut [])?)?;
    let wanted = has(session, CART)?;
    if there == wanted {
        return Ok(());
    }
    if !wanted && driving(session)? {
        method!("GolfYard.Gameplay", "CartController", "Exit", 0)?.call(cart, &mut [])?;
    }
    unity::set_active(object, wanted)
}

fn screen() -> Result<Option<Obj>, String> {
    if let Some(screen) = SCREEN.with_borrow(|screen| screen.as_ref().map(Pin::get)).filter(|it| unity::alive(*it)) {
        return Ok(Some(screen));
    }
    let screen = unity::find_any(class!("GolfYard.UI", "NoesisGameUI")?)?;
    if !unity::alive(screen) {
        return Ok(None);
    }
    if let Some(old) = SCREEN.replace(Some(Pin::new(screen))) {
        old.free();
    }
    Ok(Some(screen))
}

/// Shows the player's tools as viewers left them in the game's tool bar.
fn show(session: Obj, mut hand: i32) -> Result<(), String> {
    let Some(screen) = screen()? else { return Ok(()) };
    let all: Obj = field!("GolfYard.UI", "NoesisGameUI", "_root")?.get(screen);
    if all.is_null() {
        return Ok(());
    }
    let bar = method!("GolfYard.UI", "GameUiViewModel", "get_Tools", 0)?.call(all, &mut [])?;
    let (mut sweeper, mut picker, mut vacuum) = (has(session, 1)?, has(session, 2)?, has(session, 4)?);
    method!("GolfYard.UI", "ToolBeltViewModel", "Apply", 4)?
        .call(bar, &mut [arg(&mut hand), arg(&mut sweeper), arg(&mut picker), arg(&mut vacuum)])?;
    Ok(())
}

/// Takes back what the game just said about a tool the player didn't buy: they have it.
fn hush() -> Result<(), String> {
    if let Some(screen) = screen()? {
        field!("GolfYard.UI", "NoesisGameUI", "_toastUntil")?.set(screen, 0f32);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_viewers_said_is_about_their_tools_only() {
        let mut tools = Tools::default();
        assert!(tools.idle());
        tools.each[0].say(false, None);
        assert_eq!((tools.ours(1), tools.ours(2), tools.ours(HAND)), (Some(false), None, None));
        // Bare hands put them all away, but for the cart
        tools.each[3].say(true, None);
        tools.bare.add(0.0, 5.0);
        assert_eq!((tools.ours(1), tools.ours(4), tools.ours(CART)), (Some(false), Some(false), Some(true)));
    }

    #[test]
    fn the_wheel_goes_through_the_tools_the_player_has() {
        let order = [0, 1, 2, 4];
        let has = [true, false, true, true];
        assert_eq!(next(&order, &has, 0, false), Some(2));
        assert_eq!(next(&order, &has, 4, false), Some(0));
        assert_eq!(next(&order, &has, 0, true), Some(4));
        assert_eq!(next(&order, &has, 2, true), Some(0));
        // Only the hand
        assert_eq!(next(&order, &[true, false, false, false], 0, false), Some(0));
    }
}
