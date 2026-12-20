//! Playrooms' actions (Tokio's MOD_ACTIONS.playrooms), run on the main thread from the per-frame
//! tick, which runs only while a shift's DayTimeService does.

mod balls;
mod clock;
mod creature;
mod effects;
mod foods;
mod jumpscare;
mod robots;
mod unity;

use crate::il2cpp::{arg, class, method, read_string, unbox_bool, Obj};
use crate::log::Once;
use crate::protocol::{Reply, Request, BUSY, FAILED, NOT_IN_GAME, NOT_NOW, UNKNOWN_ACTION};
use balls::{Kind, Place};
use std::ptr::null_mut;

/// Each action id, and whether it takes an amount. The game's viewer effects follow (`effects`).
const ACTIONS: &[(&str, bool)] = &[
    ("rain_balls", true),
    ("rain_balls_around", true),
    ("rain_golden", true),
    ("rain_rainbow", true),
    ("ball_burst", true),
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
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS.iter().copied().chain(effects::CATALOG.iter().map(|e| (e.id, e.amount))).collect()
}

/// What an action ends with: done, or the reply that says why not.
type Done = Result<(), Reply>;

// The game threw or a call it needs is missing
impl From<String> for Reply {
    fn from(detail: String) -> Reply {
        Reply::fail(FAILED, detail)
    }
}

fn not_in_game(what: &str) -> Reply {
    Reply::fail(NOT_IN_GAME, format!("{what} missing"))
}

fn not_now(detail: impl Into<String>) -> Reply {
    Reply::fail(NOT_NOW, detail)
}

fn busy(detail: impl Into<String>) -> Reply {
    Reply::fail(BUSY, detail)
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
    game_busy().and_then(|()| dispatch(request, day)).err().unwrap_or(Reply::Done)
}

fn dispatch(request: &Request, day: Obj) -> Done {
    let amount = request.amount;
    match request.action.as_str() {
        "rain_balls" => balls::rain(amount, Kind::Plain, Place::InView),
        "rain_balls_around" => balls::rain(amount, Kind::Plain, Place::Around),
        "rain_golden" => balls::rain(amount, Kind::Golden, Place::InView),
        "rain_rainbow" => balls::rain(amount, Kind::Rainbow, Place::InView),
        "ball_burst" => balls::rain(amount, Kind::Plain, Place::Burst),
        "clean_balls" => balls::clean(amount, false),
        "clean_balls_around" => balls::clean(amount, true),
        "add_time" => clock::shift(day, amount as f32),
        "remove_time" => clock::shift(day, -(amount as f32)),
        "sunrise" => call(day, method!("TwoPixels.DayTime", "DayTimeService", "WakeUp", 0)),
        "restart_day" => call(day, method!("TwoPixels.DayTime", "DayTimeService", "RestartDay", 0)),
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
        id => match effects::CATALOG.iter().find(|e| e.id == id) {
            Some(effect) => effects::run(effect, request, day),
            None => Err(Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))),
        },
    }
}

fn call(obj: Obj, method: Result<crate::il2cpp::Method, String>) -> Done {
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
    // A failure that repeats every frame is logged once
    let steps: [(&Once, &str, Step); 5] = [
        (&BALLS, "Balls", |_| balls::tick()),
        (&JUMPSCARE, "Jumpscare", jumpscare::tick),
        (&FOODS, "Foods", |_| foods::tick()),
        (&EFFECTS, "Viewer effects", effects::tick),
        (&CREATURE, "Creature", |_| creature::tick()),
    ];
    for (once, name, step) in steps {
        if let Err(e) = step(day) {
            once.log(&format!("{name}: {e}"));
        }
    }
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
        assert_eq!(catalog.len(), 37);
    }
}
