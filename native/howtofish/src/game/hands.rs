//! What the player holds and carries. The game keeps weapons and tools as things: one that viewers give is the player's
//! for good, and one they lend goes away again, wherever it is by then. A lent one that the player drops stays where
//! it falls: nobody brings it back.

use super::player::server;
use super::timed::On;
use super::{clock, world, Me};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, field, list_items, method, string, unbox, unbox_bool, Class, Obj, Pin};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity::{self, Vec3, UP};

/// What viewers hand over: what its actions start with, and the game's number of it.
const THINGS: [(&str, u8); 11] = [
    ("pistol", 66),
    ("shotgun", 68),
    ("smg", 69),
    ("rifle", 54),
    ("sniper", 70),
    ("bow", 86),
    ("knife", 63),
    ("knuckles", 57),
    ("rod", 61),
    ("beer", 56),
    ("dynamite", 60),
];
// Gone once it's used: nobody takes it back
const USED_UP: [&str; 2] = ["beer", "dynamite"];

/// The actions that hand something over, and whether each takes an amount: its seconds.
pub fn actions() -> Vec<(&'static str, bool)> {
    static IDS: std::sync::OnceLock<Vec<(String, bool)>> = std::sync::OnceLock::new();
    let ids = IDS.get_or_init(|| {
        let ways = |(thing, _): (&str, u8)| {
            let lend = (!USED_UP.contains(&thing)).then(|| (format!("{thing}_lend"), true));
            [(format!("{thing}_give"), false)].into_iter().chain(lend)
        };
        THINGS.into_iter().flat_map(ways).collect()
    });
    ids.iter().map(|(id, timed)| (id.as_str(), *timed)).collect()
}

/// Something lent, until its time is up.
struct Lent {
    action: &'static str,
    until: Timer,
    thing: Pin,
}

// What the game multiplies a lent thing's worth by: next to nothing, or the player could sell it. It's saved with the
// thing, and no other has it
const LENT_WORTH: f32 = 1.2345e-7;

thread_local! {
    static LENT: RefCell<Vec<Lent>> = RefCell::default();
    // When to look at what the player carries again
    static LOOK: Cell<f64> = const { Cell::new(0.0) };
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(me: &Me, id: &str, seconds: i32) -> Result<bool, Reply> {
    let Some((action, timed)) = actions().into_iter().find(|(action, _)| *action == id) else { return Ok(false) };
    let name = action.rsplit_once('_').map_or(action, |(name, _)| name);
    let Some((_, thing)) = THINGS.into_iter().find(|(thing, _)| *thing == name) else { return Ok(false) };
    me.hosting()?;
    let more = timed
        && LENT.with_borrow_mut(|lent| {
            let there = lent.iter_mut().find(|lent| lent.action == action);
            there.map(|lent| lent.until.add(clock(), f64::from(seconds))).is_some()
        });
    if more {
        return Ok(true);
    }
    let thing = hand_over(me, thing, timed)?;
    if timed {
        let mut until = Timer::default();
        until.add(clock(), f64::from(seconds));
        LENT.with_borrow_mut(|lent| lent.push(Lent { action, until, thing: Pin::new(thing) }));
    }
    Ok(true)
}

/// Into the player's hands, as when they buy it: what they held goes into a pocket, or to the ground when those are
/// full. The game's own way does it a moment later, and by then a second thing that came with it would be lost.
fn hand_over(me: &Me, id: u8, lent: bool) -> Result<Obj, String> {
    let hold = method!("", "PlayerHolding", "SetHeldItem", 1)?;
    let belong = method!("", "Item", "SetSyncedHolder", 2)?;
    let hands = me.part(field!("", "Player", "_holding"))?;
    let before = held(me)?;
    if !before.is_null() {
        let store = method!("", "PlayerInventory", "ServerTryStoreHeldItem", 1)?;
        if !unbox_bool(store.call(me.part(field!("", "Player", "_inventory"))?, &mut [before])?)? {
            belong.call(before, &mut [null_mut(), arg(&mut false)])?;
        }
        hold.call(hands, &mut [null_mut()])?;
    }
    let thing = world::spawn(id, me.at()?, |thing| {
        if lent {
            let worth: Obj = field!("", "Item", "_bettingMultiplier")?.get(thing);
            Class::of(worth).method("set_Value", 1, &[])?.call(worth, &mut [arg(&mut { LENT_WORTH })])?;
        }
        belong.call(thing, &mut [me.player, arg(&mut false)]).map(drop)
    })?;
    hold.call(hands, &mut [thing])?;
    Ok(thing)
}

/// What the player has in their hands, null for nothing.
pub fn held(me: &Me) -> Result<Obj, String> {
    let item: Obj = field!("", "PlayerHolding", "_heldItem")?.get(me.part(field!("", "Player", "_holding"))?);
    Ok(if unity::alive(item) { item } else { null_mut() })
}

fn holding(me: &Me) -> Result<Obj, Reply> {
    let item = held(me)?;
    if item.is_null() {
        return Err(busy("The player's hands are empty."));
    }
    Ok(item)
}

/// What's in the player's pockets, and in which each is.
fn pockets(me: &Me) -> Result<Vec<(u8, Obj)>, String> {
    let pockets: Obj = field!("", "PlayerInventory", "_items")?.get(me.part(field!("", "Player", "_inventory"))?);
    let count: i32 = unbox(Class::of(pockets).method("get_Count", 0, &[])?.call(pockets, &mut [])?)?;
    let pocket = Class::of(pockets).method("get_Item", 1, &[])?;
    let mut things = Vec::new();
    for mut at in 0..count as u8 {
        let thing = pocket.call(pockets, &mut [arg(&mut at)])?;
        if unity::alive(thing) {
            things.push((at, thing));
        }
    }
    Ok(things)
}

/// What the player has on them: in their hands and in their pockets.
fn carried(me: &Me) -> Result<Vec<Obj>, String> {
    let mut things: Vec<_> = pockets(me)?.into_iter().map(|(_, thing)| thing).collect();
    let item = held(me)?;
    if !item.is_null() && !things.contains(&item) {
        things.push(item);
    }
    Ok(things)
}

/// What's lent, and the seconds each has left.
pub fn running() -> Vec<(&'static str, Left)> {
    LENT.with_borrow(|lent| {
        lent.iter().filter_map(|lent| Some((lent.action, Left::Seconds(lent.until.left(clock())?)))).collect()
    })
}

pub fn tick() -> Result<(), String> {
    let over: Vec<_> = LENT.with_borrow_mut(|lent| {
        let (over, there) = std::mem::take(lent).into_iter().partition(|lent| {
            let mut until = lent.until;
            until.ended(clock()) || !unity::alive(lent.thing.get())
        });
        *lent = there;
        over
    });
    for lent in over {
        let thing = lent.thing.get();
        lent.thing.free();
        if unity::alive(thing) {
            vanish(thing)?;
        }
    }
    if clock() < LOOK.get() {
        return Ok(());
    }
    LOOK.set(clock() + 1.0);
    // The game saves what's lent with the rest: after it was closed meanwhile, nothing else would take it back
    let Some(me) = Me::find()? else { return Ok(()) };
    if me.hosting().is_err() {
        return Ok(());
    }
    for thing in carried(&me)? {
        let worth: f32 = unbox(method!("", "Item", "get_BettingMultiplier", 0)?.call(thing, &mut [])?)?;
        let ours = (worth - LENT_WORTH).abs() < LENT_WORTH * 0.01;
        if ours && LENT.with_borrow(|lent| lent.iter().all(|lent| lent.thing.get() != thing)) {
            vanish(thing)?;
        }
    }
    Ok(())
}

/// Takes a thing out of the world, or out of somebody's hands.
pub fn vanish(thing: Obj) -> Result<(), String> {
    const AT_ONCE: u8 = 7;
    let (mut why, mut nobody) = (AT_ONCE, u8::MAX);
    method!("", "Item", "DestroyItem", 2)?.call(thing, &mut [arg(&mut why), arg(&mut nobody)])?;
    Ok(())
}

/// Out of the player's hands, onto the ground.
pub fn drop_it(me: &Me) -> Done {
    let_go(holding(me)?, Vec3::default(), Vec3::default())
}

// Metres and turns per second
const THROW: f32 = 22.0;
const TUMBLE: f32 = 12.0;

/// Out of the player's hands, and far away.
pub fn throw_it(me: &Me) -> Done {
    let item = holding(me)?;
    let way = me.looks()?.flat().scale(THROW).add(UP.scale(THROW * 0.4));
    let turn = Vec3::new(unity::range(-1.0, 1.0), unity::range(-1.0, 1.0), unity::range(-1.0, 1.0)).scale(TUMBLE);
    let_go(item, way, turn)
}

fn let_go(item: Obj, mut way: Vec3, mut turn: Vec3) -> Done {
    method!("", "Item", "Drop", 3)?.call(item, &mut [arg(&mut true), arg(&mut way), arg(&mut turn)])?;
    Ok(())
}

/// Everything the player carries falls to the ground around them.
pub fn drop_all(me: &Me) -> Done {
    me.hosting()?;
    if carried(me)?.is_empty() {
        return Err(busy("The player carries nothing."));
    }
    let (mut at, mut turn) = (me.at()?.add(UP), unity::Quat::IDENTITY);
    method!("", "Server", "DropAllItems", 3)?.call(server()?, &mut [me.player, arg(&mut at), arg(&mut turn)])?;
    Ok(())
}

/// Any of the game's things that a player can use, into their hands.
pub fn random_thing(me: &Me) -> Done {
    me.hosting()?;
    let (_, id) = unity::pick(&THINGS);
    hand_over(me, id, false)?;
    Ok(())
}

/// Something else of what the player carries, into their hands.
pub fn swap(me: &Me) -> Done {
    let item = held(me)?;
    let others: Vec<_> = pockets(me)?.into_iter().filter(|(_, thing)| *thing != item).collect();
    if others.is_empty() {
        return Err(busy("The player has nothing else in their pockets."));
    }
    Ok(choose(me, i32::from(unity::pick(&others).0))?)
}

/// As the key of a pocket does: what's in it comes to the player's hands, and what they held goes away. -1 for none.
fn choose(me: &Me, mut pocket: i32) -> Result<(), String> {
    let inventory = me.part(field!("", "Player", "_inventory"))?;
    method!("", "PlayerInventory", "LocalTrySelectSlot", 1)?.call(inventory, &mut [arg(&mut pocket)]).map(drop)
}

/// The fish in the player's hands, just as it sells best or burnt.
pub fn cook(me: &Me, burnt: bool) -> Done {
    me.hosting()?;
    let item = holding(me)?;
    let fish: Obj = field!("", "Item", "_creature")?.get(item);
    if !unity::alive(fish) {
        return Err(busy("The player holds no fish."));
    }
    let done: f32 = unbox(method!("", "Item", "get_Cookness", 0)?.call(item, &mut [])?)?;
    let more = if burnt { 2.0 } else { 1.0 } - done;
    if more <= 0.0 {
        return Err(not_now("The fish has been on the fire long enough already."));
    }
    method!("", "Item", "CookItem", 1)?.call(item, &mut [arg(&mut { more })])?;
    // The game's own puff and hiss
    method!("", "Item", "CookWithLavaEffects", 0)?.call(item, &mut [])?;
    Ok(())
}

/// Another look for what the player holds, of those the game has for it.
pub fn paint(me: &Me) -> Done {
    let item = holding(me)?;
    let looks: Obj = field!("", "Item", "_skinPreset")?.get(item);
    let count =
        if unity::alive(looks) { list_items(field!("", "SkinPreset", "_skins")?.get(looks))?.len() as u8 } else { 0 };
    let now: u8 = unbox(method!("", "Item", "get_CurSkin", 0)?.call(item, &mut [])?)?;
    let others: Vec<_> = (0..count).filter(|look| *look != now).collect();
    if others.is_empty() {
        return Err(busy("What the player holds has no other look."));
    }
    let mut look = unity::pick(&others);
    method!("", "Server", "SetItemSkin", 2)?.call(server()?, &mut [item, arg(&mut look)])?;
    Ok(())
}

/// What effects keep the player's hands from.
#[derive(Default)]
pub struct Kept {
    // Whether we turned their click off
    jammed: bool,
    // When to empty their hands again: it takes the game a moment
    next: f64,
}

impl Kept {
    pub fn idle(&self) -> bool {
        !self.jammed
    }

    pub fn tick(&mut self, me: &Me, on: &On) -> Result<(), String> {
        self.jam(on.is("tool_jam"))?;
        if on.is("bare_hands") && clock() >= self.next && !held(me)?.is_null() {
            self.next = clock() + 0.2;
            choose(me, -1)?;
        }
        Ok(())
    }

    /// Shots, hits, the reel: all of it is the same click.
    pub fn jam(&mut self, jam: bool) -> Result<(), String> {
        if !jam && !self.jammed {
            return Ok(());
        }
        let keys: Obj = field!("", "GameInfo", "_playerInput")?.get(field!("", "GameInfo", "_instance")?.get_static());
        let keys = method!("UnityEngine.InputSystem", "PlayerInput", "get_actions", 0)?.call(keys, &mut [])?;
        let find = method!("UnityEngine.InputSystem", "InputActionAsset", "FindAction", 2, "String", "Boolean")?;
        let click = find.call(keys, &mut [string("PlayerLeftClick"), arg(&mut true)])?;
        let works =
            unbox_bool(method!("UnityEngine.InputSystem", "InputAction", "get_enabled", 0)?.call(click, &mut [])?)?;
        if jam && works {
            method!("UnityEngine.InputSystem", "InputAction", "Disable", 0)?.call(click, &mut [])?;
        } else if !jam && !works {
            method!("UnityEngine.InputSystem", "InputAction", "Enable", 0)?.call(click, &mut [])?;
        }
        self.jammed = jam;
        Ok(())
    }
}

/// The weapon in the player's hands, with a full magazine or none of it.
pub fn ammo(me: &Me, full: bool) -> Done {
    let item = holding(me)?;
    let weapon: Obj = field!("", "Item", "_weapon")?.get(item);
    if !unity::alive(weapon) {
        return Err(busy("The player holds no weapon that shoots."));
    }
    let extras: Obj = field!("", "Weapon", "_attachments")?.get(weapon);
    let most: i32 = unbox(method!("", "Attachments", "get_AmmoPerMag", 0)?.call(extras, &mut [])?)?;
    field!("", "Weapon", "<Ammo>k__BackingField")?.set(weapon, if full { most } else { 0 });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_given_and_all_that_lasts_lent() {
        let actions = actions();
        assert_eq!(actions.len(), THINGS.len() * 2 - USED_UP.len());
        assert!(actions.contains(&("sniper_lend", true)) && actions.contains(&("beer_give", false)));
        assert!(!actions.contains(&("beer_lend", true)));
    }
}
