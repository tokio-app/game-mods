//! Playrooms' actions (Tokio's MOD_ACTIONS.playrooms), run on the main thread from the per-frame
//! tick, which runs only while a shift's DayTimeService does.

mod balls;
mod clock;
mod creature;
mod effects;
mod foods;
mod hud;
mod jumpscare;
mod robots;
mod tools;

use std::ptr::null_mut;
use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, not_now, Done, Reply, Request, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{arg, class, method, read_string, unbox_bool, Obj};
use tokio_mod_core::unity;

/// Each action id, and whether it takes an amount. The ball rains (`balls`), the game's viewer effects (`effects`) and
/// the tools' own (`tools`) follow.
const ACTIONS: &[(&str, bool)] = &[
    ("clean_balls", true),
    ("clean_balls_around", true),
    ("add_time", true),
    ("remove_time", true),
    ("sunrise", false),
    ("blackout", false),
    ("restart_day", false),
    ("creature_harmless", false),
    ("creature_dangerous", false),
    ("creature_leaves", false),
    ("coffee", false),
    ("apple", false),
    ("banana", false),
    ("lemon", false),
    ("pear", false),
    ("jumpscare", false),
    ("creature_kill", false),
    ("bare_hands", true),
    ("tool_jam", true),
    ("random_tool", false),
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    let rains = balls::RAINS.iter().map(|rain| (rain.id, true));
    let effects = effects::CATALOG.iter().map(|e| (e.id, e.amount));
    let tools = tools::actions().iter().map(|(id, timed)| (id.as_str(), *timed));
    ACTIONS.iter().copied().chain(rains).chain(effects).chain(tools).collect()
}

/// What the game's own Twitch queue waits out: loading, the day's banner and change, death, a
/// checkpoint. Skipped if a game update took the check away.
fn game_busy() -> Done {
    let Ok(is_busy) = method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "IsBusy", 1) else {
        return Ok(());
    };
    let mut reason: Obj = null_mut();
    if unbox_bool(is_busy.call(null_mut(), &mut [arg(&mut reason)])?)? {
        return Err(busy(format!("The game is busy: {}", read_string(reason).unwrap_or_default())));
    }
    Ok(())
}

/// Runs one request. `day` is the shift's DayTimeService, whose Update is ticking.
pub fn run(request: &Request, day: Obj) -> Reply {
    match game_busy().and_then(|()| dispatch(request, day)) {
        Ok(()) => {
            tokio_mod_core::hud::say(request);
            Reply::Done
        }
        Err(reply) => reply,
    }
}

fn dispatch(request: &Request, day: Obj) -> Done {
    let amount = request.amount;
    if let Some(rain) = balls::RAINS.iter().find(|rain| rain.id == request.action) {
        return balls::rain(rain, amount);
    }
    match request.action.as_str() {
        "clean_balls" => balls::clean(amount, false),
        "clean_balls_around" => balls::clean(amount, true),
        "add_time" => clock::shift(day, amount as f32),
        "remove_time" => clock::shift(day, -(amount as f32)),
        "sunrise" => clock::sunrise(day),
        "restart_day" => clock::restart(day),
        "blackout" => unity::service(class!("TwoPixels.LightSystem", "LightSystemService")).and_then(|lights| {
            call(lights, method!("TwoPixels.LightSystem", "LightSystemService", "EnterTurningOff", 0))
        }),
        "creature_harmless" => creature::set_harmless(true),
        "creature_dangerous" => creature::set_harmless(false),
        "creature_leaves" => unity::service(class!("TwoPixels.Enemy", "EnemyService"))
            .and_then(|enemies| call(enemies, method!("TwoPixels.Enemy", "EnemyService", "StandDownForNight", 0))),
        "coffee" | "apple" | "banana" | "lemon" | "pear" => foods::eat(&request.action),
        "jumpscare" => jumpscare::start(day),
        "creature_kill" => jumpscare::kill(),
        "bare_hands" => tools::bare_hands(amount),
        "tool_jam" => tools::jam(amount),
        "random_tool" => tools::random_tool(),
        id if tools::start(id, amount)? => Ok(()),
        id => match effects::CATALOG.iter().find(|e| e.id == id) {
            Some(effect) => effects::run(effect, request, day),
            None => Err(Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))),
        },
    }
}

fn call(obj: Obj, method: Result<tokio_mod_core::runtime::Method, String>) -> Done {
    method?.call(obj, &mut [])?;
    Ok(())
}

type Step = fn(Obj) -> Result<(), String>;

/// The work spread over frames, after the frame's requests ran.
pub fn tick(day: Obj) {
    static BALLS: Once = Once::new();
    static JUMPSCARE: Once = Once::new();
    static FOODS: Once = Once::new();
    static EFFECTS: Once = Once::new();
    static CREATURE: Once = Once::new();
    static TOOLS: Once = Once::new();
    static HUD: Once = Once::new();
    // A failure that repeats every frame is logged once
    let steps: [(&Once, &str, Step); 7] = [
        (&BALLS, "Balls", |_| balls::tick()),
        (&JUMPSCARE, "Jumpscare", jumpscare::tick),
        (&FOODS, "Foods", |_| foods::tick()),
        (&EFFECTS, "Viewer effects", effects::tick),
        (&CREATURE, "Creature", |_| creature::tick()),
        (&TOOLS, "Tools", |_| tools::tick()),
        (&HUD, "The screen", hud::tick),
    ];
    for (once, name, step) in steps {
        if let Err(e) = step(day) {
            once.log(&format!("{name}: {e}"));
        }
    }
}

/// Drops the balls still to fall or to be cleaned.
pub fn stop() {
    balls::stop();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_has_each_action_once() {
        let catalog = super::catalog();
        let mut ids: Vec<_> = catalog.iter().map(|(id, _)| *id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), catalog.len());
        // Tokio's MOD_ACTIONS.playrooms
        assert_eq!(catalog.len(), 56);
    }
}
