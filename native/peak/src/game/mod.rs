//! PEAK's actions (Tokio's MOD_ACTIONS.peak), run on the main thread from the per-frame tick. The
//! tick runs on every frame, menus included, so each action checks for a climb itself.
//!
//! Everything happens to the streamer's own scout (`Me`), whose statuses, falls and items the game
//! sends to the rest of the lobby by itself. What's in the world (creatures, weather) is everyone's.

mod body;
mod items;
mod status;
mod timed;
mod world;

use std::cell::RefCell;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use tokio_mod_core::connection::connected;
use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, Done, Reply, Request, NOT_IN_GAME, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{class, field, list_items, method, string, unbox, unbox_bool, Field, Obj};
use tokio_mod_core::unity::{self, Vec3};

/// Each action id, and whether it takes an amount. The tables' own follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    // The body
    ("thorns", true),
    ("web", false),
    ("shuffle_status", false),
    ("heal", false),
    ("bonus_stamina", true),
    ("drain_stamina", false),
    ("trip", false),
    ("launch", false),
    ("balloons", true),
    ("pass_out", false),
    ("kill", false),
    ("revive", false),
    ("checkpoint", false),
    ("warp_camp", false),
    ("warp_friend", false),
    ("camera_shake", true),
    // For some seconds, timed by the mod
    ("slow", true),
    ("reverse_controls", true),
    ("upside_down", true),
    ("tunnel_vision", true),
    ("skeleton", true),
    // Items
    ("random_item", false),
    ("random_food", false),
    ("mystery_mushroom", false),
    ("drop_items", false),
    ("luggage", false),
    ("banana_peels", true),
    ("dynamite", true),
    // The world
    ("bees", true),
    ("scorpions", true),
    ("beetles", true),
    ("zombies", true),
    ("tumbleweeds", true),
    ("tornado", false),
    ("scoutmaster", true),
    ("storm", true),
    ("night", false),
    ("day", false),
    ("fog", false),
    ("next_area", false),
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    let amounts = status::STATUSES.iter().chain(status::AFFLICTIONS).map(|&(id, _)| (id, true));
    let gifts = items::GIFTS.iter().map(|&(id, _)| (id, false));
    ACTIONS.iter().copied().chain(amounts).chain(gifts).collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    match dispatch(request) {
        Ok(()) => {
            static FAILED: Once = Once::new();
            if let Err(e) = notice(request) {
                FAILED.log(&format!("Notices: {e}"));
            }
            Reply::Done
        }
        Err(reply) => reply,
    }
}

fn dispatch(request: &Request) -> Done {
    let me = climber()?;
    let (id, amount) = (request.action.as_str(), request.amount);
    match id {
        "revive" => return body::revive(&me),
        // Also wakes a scout who passed out
        "heal" => return alive(&me).and_then(|()| status::heal(&me)),
        _ => awake(&me)?,
    }
    if let Some(&(_, kind)) = status::STATUSES.iter().find(|(action, _)| *action == id) {
        return status::add(&me, kind, amount);
    }
    if let Some(&(_, kind)) = status::AFFLICTIONS.iter().find(|(action, _)| *action == id) {
        return status::afflict(&me, kind, amount as f32);
    }
    if let Some(&(_, item)) = items::GIFTS.iter().find(|(action, _)| *action == id) {
        return items::give(&me, item);
    }
    match id {
        "thorns" => status::thorns(&me, amount),
        "web" => status::web(&me),
        "shuffle_status" => status::shuffle(&me),
        "bonus_stamina" => status::bonus_stamina(&me, amount),
        "drain_stamina" => status::drain_stamina(&me),
        "trip" => body::trip(&me),
        "launch" => body::launch(&me),
        "balloons" => body::balloons(&me, amount),
        "pass_out" => body::pass_out(&me),
        "kill" => body::kill(&me),
        "checkpoint" => body::checkpoint(&me),
        "warp_camp" => body::warp_camp(&me),
        "warp_friend" => body::warp_friend(&me),
        "camera_shake" => body::camera_shake(amount),
        "slow" => timed::slow(&me, amount),
        "reverse_controls" => timed::reverse_controls(&me, amount),
        "upside_down" => timed::upside_down(&me, amount),
        "tunnel_vision" => timed::tunnel_vision(&me, amount),
        "skeleton" => timed::skeleton(&me, amount),
        "random_item" => items::random_item(&me),
        "random_food" => items::give(&me, unity::pick(items::FOODS)),
        "mystery_mushroom" => items::give(&me, unity::pick(items::MUSHROOMS)),
        "drop_items" => items::drop_all(&me),
        "luggage" => items::luggage(&me),
        "banana_peels" => items::banana_peels(&me, amount),
        "dynamite" => items::dynamite(&me, amount),
        "bees" => world::bees(&me, amount),
        "scorpions" => world::mobs(&me, "scorpion", amount),
        "beetles" => world::mobs(&me, "beetle", amount),
        "zombies" => world::zombies(&me, amount),
        "tumbleweeds" => world::tumbleweeds(&me, amount),
        "tornado" => world::tornado(&me),
        "scoutmaster" => world::scoutmaster(&me, amount),
        "storm" => world::storm(amount),
        "night" => world::time_of_day(false),
        "day" => world::time_of_day(true),
        "fog" => world::fog(),
        "next_area" => world::next_area(),
        _ => Err(Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))),
    }
}

/// What's spread over frames, after the frame's requests ran.
pub fn tick(_: Obj) {
    static TIMED: Once = Once::new();
    static STORM: Once = Once::new();
    static LAST_MINUTE: Once = Once::new();
    // A failure that repeats every frame is logged once
    if let Err(e) = timed::tick() {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = world::tick() {
        STORM.log(&format!("The storm: {e}"));
    }
    if let (true, Ok(me)) = (connected(), climber()) {
        if let Err(e) = body::last_minute(&me) {
            LAST_MINUTE.log(&format!("The last minute: {e}"));
        }
    }
}

/// The streamer's own scout. Its pointers are good for this frame only.
pub struct Me {
    pub character: Obj,
    pub data: Obj,
    refs: Obj,
}

impl Me {
    fn of(character: Obj) -> Result<Me, String> {
        Ok(Me {
            character,
            data: field!("", "Character", "data")?.get(character),
            refs: field!("", "Character", "refs")?.get(character),
        })
    }

    /// One of the scout's own components (a field of Character.refs).
    pub fn part(&self, part: Result<Field, String>) -> Result<Obj, String> {
        Ok(part?.get(self.refs))
    }

    pub fn afflictions(&self) -> Result<Obj, String> {
        self.part(field!("", "Character/CharacterRefs", "afflictions"))
    }

    pub fn center(&self) -> Result<Vec3, String> {
        unbox(method!("", "Character", "get_Center", 0)?.call(self.character, &mut [])?)
    }
}

/// Whether the climb has ended, won or lost. The game marks it on the host's scout, and shows its end
/// screen until everyone is back in the airport.
fn over() -> Result<bool, String> {
    let game_over = field!("", "Character", "gameOver")?;
    let scouts = list_items(field!("", "Character", "AllCharacters")?.get_static())?;
    Ok(scouts.into_iter().any(|scout| unity::alive(scout) && game_over.get::<u8>(scout) != 0))
}

/// The streamer's scout on the island: `not_in_game` at the main menu, in the airport and once the
/// climb is over.
fn climber() -> Result<Me, Reply> {
    let character: Obj = field!("", "Character", "localCharacter")?.get_static();
    if !unity::alive(character) {
        return Err(not_in_game("Character.localCharacter"));
    }
    if unbox_bool(method!("", "Character", "get_inAirport", 0)?.call(character, &mut [])?)? {
        return Err(Reply::fail(NOT_IN_GAME, "In the airport."));
    }
    if over()? {
        return Err(Reply::fail(NOT_IN_GAME, "The climb is over."));
    }
    Ok(Me::of(character)?)
}

fn dead(data: Obj) -> Result<bool, String> {
    unbox_bool(method!("", "CharacterData", "get_dead", 0)?.call(data, &mut [])?)
}

/// One of the scout's own yes-or-no fields (CharacterData).
fn flag(me: &Me, field: Result<Field, String>) -> Result<bool, String> {
    Ok(field?.get::<u8>(me.data) != 0)
}

/// `busy` for a dead scout, until a friend revives them or the climb ends in the airport.
fn alive(me: &Me) -> Done {
    if dead(me.data)? {
        return Err(busy("The player is dead."));
    }
    Ok(())
}

/// `busy` for a scout who can't feel it now: dead, passed out, carried, being warped or still waking
/// up on the beach, or in a paused game. All of them clear by themselves.
fn awake(me: &Me) -> Done {
    alive(me)?;
    if flag(me, field!("", "CharacterData", "passedOut"))? || flag(me, field!("", "CharacterData", "fullyPassedOut"))? {
        return Err(busy("The player passed out."));
    }
    if flag(me, field!("", "CharacterData", "isCarried"))? {
        return Err(busy("A friend is carrying the player."));
    }
    if field!("", "CharacterData", "passedOutOnTheBeach")?.get::<f32>(me.data) > 0.0 {
        return Err(busy("The player is waking up on the beach."));
    }
    if unbox_bool(method!("", "Character", "get_warping", 0)?.call(me.character, &mut [])?)? {
        return Err(busy("The player is being warped."));
    }
    if unbox::<f32>(method!("UnityEngine", "Time", "get_timeScale", 0)?.call(null_mut(), &mut [])?)? <= 0.0 {
        return Err(busy("The game is paused."));
    }
    Ok(())
}

// The same line again this soon is a gift's streak, and lines closer than the other would fill the log
const SAME_NOTICE: Duration = Duration::from_secs(3);
const NEXT_NOTICE: Duration = Duration::from_millis(300);

/// Who set it off and with what ("Ana: Rose"), in the game's own message log, where it says who
/// joined. Only the streamer sees it.
fn notice(request: &Request) -> Result<(), String> {
    thread_local! {
        static LAST: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
    }
    let Some(who) = &request.who else { return Ok(()) };
    let line = notice_line(who, request.cause.as_deref());
    let now = Instant::now();
    let shown = LAST.with_borrow(|last| {
        last.as_ref().is_some_and(|(text, at)| now - *at < if *text == line { SAME_NOTICE } else { NEXT_NOTICE })
    });
    if shown {
        return Ok(());
    }
    let log = unity::find_any(class!("", "PlayerConnectionLog")?)?;
    if unity::alive(log) {
        method!("", "PlayerConnectionLog", "AddMessage", 1)?.call(log, &mut [string(&line)])?;
        LAST.set(Some((line, now)));
    }
    Ok(())
}

// The log takes TextMeshPro's tags, which a viewer's name mustn't be able to write
fn notice_line(who: &str, cause: Option<&str>) -> String {
    let plain = |s: &str| s.replace(['<', '>'], "");
    match cause {
        Some(cause) => format!("{}: {}", plain(who), plain(cause)),
        None => plain(who),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_has_each_action_once() {
        let mut ids: Vec<_> = catalog().iter().map(|(id, _)| *id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn a_viewers_name_cant_write_tags() {
        assert_eq!(notice_line("Ana", Some("Rose")), "Ana: Rose");
        assert_eq!(notice_line("<size=900>Ana", Some("<b>Rose</b>")), "size=900Ana: bRose/b");
        assert_eq!(notice_line("Ana", None), "Ana");
    }
}
