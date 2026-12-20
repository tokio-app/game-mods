//! The game's own viewer effects, made for its Twitch integration (TwitchEffects): the game caps
//! their amounts (TwitchRules.MaxAmount) and names the viewer in its notice. Its queue runs them only
//! during its holiday event (TwitchEffects.Tick drops them otherwise), so each runs at once, as Tick
//! does when the game isn't busy. Its ball rains are left out: rain_balls and rain_golden are ours.

use super::{not_now, robots, unity, Done};
use crate::il2cpp::{arg, class, field, method, read_string, string, unbox, unbox_bool, Obj, Pin};
use crate::protocol::Request;
use std::cell::RefCell;
use std::ptr::null_mut;

pub struct Effect {
    pub id: &'static str,
    /// Its TwitchActionType.
    action: i32,
    pub amount: bool,
    // The holiday event's own, which need a run of it: outside one the game's queue drops them, and
    // run anyway the gold turn crashed the game in a room where the event's ball rain was set up but
    // not running. The cage releases itself outside one (TwitchCage.Update), and the bell's sounds
    // are the event's.
    holiday: bool,
}

const fn effect(id: &'static str, action: i32, amount: bool, holiday: bool) -> Effect {
    Effect { id, action, amount, holiday }
}

const ROBOT: i32 = 3;

pub const CATALOG: &[Effect] = &[
    effect("money_give", 0, true, false),
    effect("money_take", 1, true, false),
    effect("robots", ROBOT, true, false),
    effect("gingerbread_swarm", 5, false, true),
    effect("gift_drop", 6, false, true),
    effect("gold_turn", 7, false, true),
    effect("lights_out", 8, true, false),
    effect("vent_scare", 9, false, false),
    effect("bag_hole", 10, true, false),
    effect("cage", 11, true, true),
    effect("elves", 12, true, true),
    effect("scare_elves", 13, true, true),
    effect("fake_closing", 14, false, true),
    effect("robot_strike", 15, true, false),
    effect("noise", 16, true, true),
];

// TwitchEffect, a struct the game takes by value
#[repr(C)]
struct TwitchEffect {
    action: i32,
    amount: i32,
    who: Obj,
    cause: Obj,
    message: Obj,
    from_chat: bool,
}

thread_local! {
    // Ours, when the game has no Twitch host to run its own
    static OWN: RefCell<Option<Pin>> = const { RefCell::new(None) };
}

pub fn run(effect: &Effect, request: &Request, day: Obj) -> Done {
    let effects = instance(day)?;
    if effect.holiday
        && !unbox_bool(
            method!("TwoPixels.BackroomCleaner", "SeasonalEvent", "get_IsEventRun", 0)?.call(null_mut(), &mut [])?,
        )?
    {
        return Err(not_now("Only in a run of the game's holiday event"));
    }
    // Death, loading, a day changing: what Tick waits out, in the game's words
    let mut reason: Obj = null_mut();
    let busy = method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "IsBusy", 1)?
        .call(null_mut(), &mut [arg(&mut reason)])?;
    if unbox_bool(busy)? {
        return Err(not_now(format!("The game is busy: {}", read_string(reason).unwrap_or_default())));
    }
    let who = request.who.as_deref().unwrap_or("Tokio");
    let amount = if effect.amount { request.amount.clamp(1, max_amount(effect.action)?.max(1)) } else { 1 };
    // The game's robots are copies of one in the world; with none, the prefab is copied instead
    if effect.action == ROBOT && !robots::in_world()? {
        return robots::spawn(effects, amount, who);
    }
    // What the game's notice names: the viewer, and what they did
    let mut twitch = TwitchEffect {
        action: effect.action,
        amount,
        who: string(who),
        cause: string(request.cause.as_deref().unwrap_or("")),
        message: string(""),
        from_chat: false,
    };
    let outcome: i32 = unbox(
        method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "Execute", 1)?
            .call(effects, &mut [arg(&mut twitch)])?,
    )?;
    if outcome == 0 {
        return Ok(());
    }
    // Retry and Defer are the game's "not yet", which its queue would keep for later
    let last =
        method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "get_LastResult", 0)?.call(effects, &mut [])?;
    let outcome = if outcome == 1 { "Retry" } else { "Defer" };
    Err(not_now(format!("{outcome}: {}", read_string(last).unwrap_or_default())))
}

fn max_amount(mut action: i32) -> Result<i32, String> {
    unbox(
        method!("TwoPixels.BackroomCleaner.Twitch", "TwitchRules", "MaxAmount", 1)?
            .call(null_mut(), &mut [arg(&mut action)])?,
    )
}

// The game's own while its Twitch host is there; else ours
fn instance(day: Obj) -> Result<Obj, String> {
    let host =
        method!("TwoPixels.BackroomCleaner.Twitch", "TwitchHost", "get_Instance", 0)?.call(null_mut(), &mut [])?;
    if unity::alive(host) {
        let effects: Obj = field!("TwoPixels.BackroomCleaner.Twitch", "TwitchHost", "_effects")?.get(host);
        if !effects.is_null() {
            return Ok(effects);
        }
    }
    if let Some(own) = OWN.with_borrow(|o| o.as_ref().map(Pin::get)) {
        return Ok(own);
    }
    // Only the game's host loads its rules, and without them its effects run but skip their notice
    let rules = method!("TwoPixels.BackroomCleaner.Twitch", "TwitchRules", "get_Set", 0)?.call(null_mut(), &mut [])?;
    if rules.is_null() {
        method!("TwoPixels.BackroomCleaner.Twitch", "TwitchRules", "Load", 0)?.call(null_mut(), &mut [])?;
    }
    let class = class!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects")?;
    let own = class.new_object();
    // It runs its timed effects' coroutines on a MonoBehaviour: the shift's DayTimeService
    class.method(".ctor", 1, &["UnityEngine.MonoBehaviour"])?.call(own, &mut [day])?;
    OWN.set(Some(Pin::new(own)));
    Ok(own)
}

pub fn tick(day: Obj) -> Result<(), String> {
    let Some(own) = OWN.with_borrow(|o| o.as_ref().map(Pin::get)) else {
        return Ok(());
    };
    // Its MonoBehaviour went with the last shift: this shift's DayTimeService takes over
    let host = field!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "_host")?;
    if !unity::alive(host.get::<Obj>(own)) {
        host.set(own, day);
    }
    // Paused, Tick only hooks the new day and loading, which end timed effects like lights out
    let mut paused = true;
    method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "Tick", 1)?.call(own, &mut [arg(&mut paused)])?;
    Ok(())
}
