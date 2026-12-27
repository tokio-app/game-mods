//! The player's tools: which ones they have, as viewers have it.
//!
//! What viewers hand over or take away lasts until the shift ends, or for some seconds. The game saves which tools were
//! bought as statistics (`tool_shovel` at 1), so those are never touched. Each tool keeps its own reference to the
//! StatisticService and asks it that one thing. So while viewers have a say, the tools have a stand-in for it, which knows
//! about tools only and answers as viewers have it. The game's own list of what the keys and the wheel go through is made
//! again with the stand-in's answers, and its tool bar follows that list.

use super::{balls, not_now, unity, Done};
use std::cell::RefCell;
use std::sync::OnceLock;
use tokio_mod_core::lent::{self, Said, WAYS};
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::Reply;
use tokio_mod_core::runtime::{
    arg, class, field, list_items, method, read_string, string, unbox, unbox_bool, Class, Obj, Pin,
};
use tokio_mod_core::timer::Timer;

/// What viewers hand over and take away: the statistic that says it was bought, the class that asks for it, and what its
/// actions start with. The game calls its push broom a shovel inside.
const LENT: [(&str, &str, &str); 4] = [
    ("tool_shovel", "ShovelBehaviour", "broom"),
    ("tool_handvac", "HandVacuumBehaviour", "hand_vacuum"),
    ("tool_flashlight", "FlashlightBehaviour", "flashlight"),
    ("tool_scanner", "ScannerBehaviour", "scanner"),
];
// The one with the list of the tools that go in hand
const LIST: &str = "ToolBehaviour";

type Has = [bool; LENT.len()];

#[derive(Default)]
struct Tools {
    // The player's PlayerBehaviourController, compared only: another shift has another
    player: usize,
    each: [Said; LENT.len()],
    // Until when the player has bare hands, and picks nothing up
    bare: Timer,
    jam: Timer,
    // The tools' StatisticService while viewers have a say, and what it says
    stand_in: Option<Pin>,
    told: Has,
    // The game's list of tools as we left it (List._version): it makes it again when one is bought
    version: i32,
    // When the game was last asked what the player bought
    asked: f64,
}

impl Tools {
    fn idle(&self) -> bool {
        self.stand_in.is_none()
            && !self.bare.on()
            && !self.jam.on()
            && self.each.iter().all(|said| said.has().is_none())
    }

    /// Which tools the player has, by what they bought.
    fn has(&self, bought: Has) -> Has {
        let away = self.bare.on() || self.jam.on();
        std::array::from_fn(|i| !away && self.each[i].has().unwrap_or(bought[i]))
    }
}

thread_local! {
    static TOOLS: RefCell<Tools> = RefCell::default();
}

/// The actions that hand a tool over or take it away, and whether each takes an amount: its seconds.
pub fn actions() -> &'static [(String, bool)] {
    static IDS: OnceLock<Vec<(String, bool)>> = OnceLock::new();
    IDS.get_or_init(|| lent::actions(LENT.map(|(_, _, name)| name)))
}

/// The player (PlayerBehaviourController), with what was said in another shift forgotten.
fn player() -> Result<Obj, Reply> {
    let player = unity::service(class!("TwoPixels.Player", "PlayerBehaviourController"))?;
    if TOOLS.with_borrow(|tools| tools.player != player as usize) {
        TOOLS.set(Tools { player: player as usize, ..Tools::default() });
    }
    Ok(player)
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(id: &str, seconds: i32) -> Result<bool, Reply> {
    let Some(at) = actions().iter().position(|(action, _)| action == id) else { return Ok(false) };
    let (i, (_, on, timed)) = (at / WAYS.len(), WAYS[at % WAYS.len()]);
    let player = player()?;
    let (bought, now) = (bought()?, f64::from(unity::time()?));
    TOOLS.with_borrow_mut(|tools| {
        let said = &mut tools.each[i];
        if !said.changes(said.has().unwrap_or(bought[i]), on, timed) {
            return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
        }
        said.say(on, timed.then_some((now, f64::from(seconds))));
        Ok(())
    })?;
    settle(player, bought)?;
    if on && TOOLS.with_borrow(|tools| tools.told[i]) {
        // Only the ones that go in hand do
        method!("TwoPixels.Player", "ToolBehaviour", "EquipToolForStatistic", 1)?
            .call(behaviour(player, LIST)?, &mut [string(LENT[i].0)])?;
    }
    Ok(true)
}

pub fn bare_hands(seconds: i32) -> Done {
    let (player, now) = (player()?, f64::from(unity::time()?));
    TOOLS.with_borrow_mut(|tools| tools.bare.add(now, seconds.into()));
    Ok(settle(player, bought()?)?)
}

/// Neither the tools nor the hands pick anything up.
pub fn jam(seconds: i32) -> Done {
    let (player, now) = (player()?, f64::from(unity::time()?));
    TOOLS.with_borrow_mut(|tools| tools.jam.add(now, seconds.into()));
    Ok(settle(player, bought()?)?)
}

/// Another of the player's tools in hand.
pub fn random_tool() -> Done {
    let list = behaviour(player()?, LIST)?;
    let hand = method!("TwoPixels.Player", "ToolBehaviour", "get_EquippedToolId", 0)?.call(list, &mut [])?;
    let hand = read_string(hand);
    let others: Vec<i32> =
        (0..).zip(available(list)?).filter(|(_, tool)| read_string(*tool) != hand).map(|(i, _)| i).collect();
    if others.is_empty() {
        return Err(not_now("The player has no other tool."));
    }
    let mut other = unity::pick(&others);
    method!("TwoPixels.Player", "ToolBehaviour", "Equip", 1)?.call(list, &mut [arg(&mut other)])?;
    Ok(())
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

// How often the game is asked what the player bought: a tool bought while viewers have a say counts too
const ASK: f64 = 0.5;

/// On every frame: ends what viewers said for now, and has the game's own changes go by them too.
pub fn tick() -> Result<(), String> {
    if TOOLS.with_borrow(Tools::idle) {
        return Ok(());
    }
    let player = unity::find_any(class!("TwoPixels.Player", "PlayerBehaviourController")?)?;
    // The shift ended, and its tools with it
    if !unity::alive(player) || TOOLS.with_borrow(|tools| tools.player != player as usize) {
        if let Some(gone) = TOOLS.take().stand_in {
            gone.free();
        }
        return Ok(());
    }
    let now = f64::from(unity::time()?);
    let (jammed, over, due) = TOOLS.with_borrow_mut(|tools| {
        let said = tools.each.iter_mut().fold(false, |over, said| said.over(now) | over);
        let over = tools.bare.ended(now) | tools.jam.ended(now) | said;
        (tools.jam.on(), over, now - tools.asked >= ASK || now < tools.asked)
    });
    if jammed {
        balls::hold(now)?;
    }
    if over || due || version(behaviour(player, LIST)?)? != TOOLS.with_borrow(|tools| tools.version) {
        settle(player, bought()?)?;
    }
    Ok(())
}

/// Has the game go by what viewers said, or by its own books again once they said nothing.
fn settle(player: Obj, bought: Has) -> Result<(), String> {
    let list = behaviour(player, LIST)?;
    let now = f64::from(unity::time()?);
    let (has, ours) = TOOLS.with_borrow_mut(|tools| {
        tools.asked = now;
        (tools.has(bought), tools.each.iter().any(|said| said.has().is_some()) || tools.bare.on() || tools.jam.on())
    });
    let (told, version_then, there) =
        TOOLS.with_borrow(|tools| (tools.told, tools.version, tools.stand_in.as_ref().map(Pin::get)));
    if ours && there.is_some() && told == has && version(list)? == version_then {
        return Ok(());
    }
    let theirs = statistics()?;
    let answers = if ours {
        let stand_in = match there {
            Some(stand_in) => stand_in,
            None => stand_in(theirs)?,
        };
        answer(stand_in, has)?;
        stand_in
    } else {
        theirs
    };
    // A light that's on would stay on
    if told[2] && !has[2] {
        light_off(player)?;
    }
    for (_, asks, _) in LENT {
        ask(behaviour(player, asks)?, answers)?;
    }
    // The list listens to the game's service for what's bought, so it has ours only while it's made
    ask(list, answers)?;
    let made = method!("TwoPixels.Player", "ToolBehaviour", "RebuildAvailableTools", 0)?.call(list, &mut []);
    ask(list, theirs)?;
    made?;
    let version = version(list)?;
    let gone = TOOLS.with_borrow_mut(|tools| {
        (tools.told, tools.version) = (has, version);
        if ours {
            tools.stand_in.replace(Pin::new(answers))
        } else {
            tools.stand_in.take()
        }
    });
    if let Some(gone) = gone {
        gone.free();
    }
    Ok(())
}

/// Has a tool, or the list of them, ask a service from now on.
fn ask(tool: Obj, service: Obj) -> Result<(), String> {
    Class::of(tool).field("_statisticService")?.set(tool, service);
    Ok(())
}

fn statistics() -> Result<Obj, String> {
    let service = unity::find_any(class!("TwoPixels.Services.Statistic", "StatisticService")?)?;
    if unity::alive(service) {
        Ok(service)
    } else {
        Err("The game has no StatisticService".into())
    }
}

/// What the player bought, by the game's books.
fn bought() -> Result<Has, String> {
    let (service, mut kept) = (statistics()?, 0i32);
    let get = method!("TwoPixels.Services.Statistic", "StatisticService", "GetStatistic", 2)?;
    let mut has = [false; LENT.len()];
    for (has, (key, _, _)) in has.iter_mut().zip(LENT) {
        *has = unbox::<i32>(get.call(service, &mut [string(key), arg(&mut kept)])?)? >= 1;
    }
    Ok(has)
}

/// A service that knows about tools only. It's there for Unity as long as the game's own is.
fn stand_in(theirs: Obj) -> Result<Obj, String> {
    let service = class!("TwoPixels.Services.Statistic", "StatisticService")?.new_object();
    let native = field!("UnityEngine", "Object", "m_CachedPtr")?;
    native.set(service, native.get::<usize>(theirs));
    let books = field!("TwoPixels.Services.Statistic", "StatisticService", "<Statistics>k__BackingField")?;
    let kind = Class::of(books.get(theirs));
    let own = kind.new_object();
    kind.method(".ctor", 0, &[])?.call(own, &mut [])?;
    books.set(service, own);
    Ok(service)
}

fn answer(stand_in: Obj, has: Has) -> Result<(), String> {
    let books: Obj =
        field!("TwoPixels.Services.Statistic", "StatisticService", "<Statistics>k__BackingField")?.get(stand_in);
    let set = Class::of(books).method("set_Item", 2, &[])?;
    for (has, (key, _, _)) in has.into_iter().zip(LENT) {
        set.call(books, &mut [string(key), arg(&mut i32::from(has))])?;
    }
    Ok(())
}

/// One of the player's behaviours, by its class.
fn behaviour(player: Obj, name: &str) -> Result<Obj, String> {
    let all = method!("TwoPixels.Player", "PlayerBehaviourController", "get_Behaviours", 0)?.call(player, &mut [])?;
    let found = list_items(all)?.into_iter().find(|one| Class::of(*one).name() == name);
    found.ok_or_else(|| format!("The player has no {name}"))
}

/// The ids of the tools the keys and the wheel go through, the hands first.
fn available(list: Obj) -> Result<Vec<Obj>, String> {
    list_items(tools_list(list)?)
}

fn tools_list(list: Obj) -> Result<Obj, String> {
    let state = method!("TwoPixels.Player", "ToolBehaviour", "get_ToolBehaviourState", 0)?.call(list, &mut [])?;
    method!("TwoPixels.Player", "ToolBehaviourState", "get_AvailableTools", 0)?.call(state, &mut [])
}

fn version(list: Obj) -> Result<i32, String> {
    let tools = tools_list(list)?;
    Ok(Class::of(tools).field("_version")?.get(tools))
}

fn light_off(player: Obj) -> Result<(), String> {
    let light = behaviour(player, "FlashlightBehaviour")?;
    let state =
        method!("TwoPixels.Player", "FlashlightBehaviour", "get_FlashlightBehaviourState", 0)?.call(light, &mut [])?;
    if unbox_bool(method!("TwoPixels.Player", "FlashlightBehaviourState", "get_IsOn", 0)?.call(state, &mut [])?)? {
        method!("TwoPixels.Player", "FlashlightBehaviour", "Toggle", 0)?.call(light, &mut [])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_viewers_said_goes_over_what_was_bought() {
        let mut tools = Tools::default();
        assert!(tools.idle());
        let bought = [true, false, false, true];
        assert_eq!(tools.has(bought), bought);
        tools.each[0].say(false, None);
        tools.each[2].say(true, Some((0.0, 10.0)));
        assert_eq!(tools.has(bought), [false, false, true, true]);
        assert!(!tools.idle());
        // Bare hands put them all away, for as long as they last
        tools.bare.add(0.0, 5.0);
        assert_eq!(tools.has(bought), [false; 4]);
        assert!(tools.bare.ended(5.0));
        assert_eq!(tools.has(bought), [false, false, true, true]);
    }

    #[test]
    fn each_tool_has_its_four_actions() {
        assert_eq!(actions().len(), 16);
        assert!(actions().contains(&("hand_vacuum_lend".into(), true)));
        assert!(actions().contains(&("broom_off".into(), false)));
    }
}
