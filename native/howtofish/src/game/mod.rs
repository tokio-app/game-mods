//! How to Fish's actions (Tokio's MOD_ACTIONS.howtofish), run on the main thread from the per-frame tick. The tick runs
//! on every frame, menus included, so each action checks for a game being played itself.
//!
//! Up to four people play together, and one of them hosts. What happens to the streamer's own body and view works for
//! all of them. Money, health and what appears in the world are the host's to decide, so those need the streamer to
//! host, or to play alone.

mod boat;
mod body;
mod fish;
mod fishing;
mod hands;
mod hud;
mod money;
mod player;
mod timed;
mod tuned;
mod view;
mod world;

use money::Money;
use std::cell::Cell;
use std::ptr::null_mut;
use tokio_mod_core::log::Once;
use tokio_mod_core::protocol::{busy, not_in_game, not_now, Done, Reply, Request, NOT_IN_GAME, UNKNOWN_ACTION};
use tokio_mod_core::runtime::{field, method, unbox, unbox_bool, Field, Obj};
use tokio_mod_core::unity::{self, Vec3};

/// Each action id, and whether it takes an amount. The timed effects follow (`catalog`).
const ACTIONS: &[(&str, bool)] = &[
    ("give_money", true),
    ("steal_money", true),
    ("cash", true),
    ("robbery", true),
    ("give_euros", true),
    ("steal_euros", true),
    ("heal", true),
    ("hurt", true),
    ("feed", true),
    ("starve", true),
    ("poison", false),
    ("fire", false),
    ("cleanse", false),
    ("kill", false),
    ("revive", false),
    ("launch", false),
    ("push", false),
    ("spin", false),
    ("teleport", false),
    ("to_start", false),
    ("next_island", false),
    ("last_island", false),
    ("volcano", false),
    ("fish_rain", true),
    ("giant_fish", true),
    ("tiny_fish", true),
    ("gulls", true),
    ("dynamite", true),
    ("boss_heal", true),
    ("boss_hurt", true),
    ("line_snap", false),
    ("give_bait", true),
    ("steal_bait", true),
    ("cook_fish", false),
    ("burn_fish", false),
    ("boat_launch", false),
    ("boat_push", false),
    ("boat_spin", false),
    ("drop_item", false),
    ("throw_item", false),
    ("drop_items", false),
    ("random_item", false),
    ("random_tool", false),
    ("random_skin", false),
    ("ammo_full", false),
    ("ammo_empty", false),
];

/// Every action id Tokio may send, and whether it takes an amount.
pub fn catalog() -> Vec<(&'static str, bool)> {
    let creatures = world::CREATURES.iter().map(|(id, _)| (*id, true));
    let bosses = world::BOSSES.iter().map(|(id, _)| (*id, false));
    let effects = timed::EFFECTS.iter().map(|e| (e.id, true));
    ACTIONS.iter().copied().chain(creatures).chain(bosses).chain(hands::actions()).chain(effects).collect()
}

/// Runs one request.
pub fn run(request: &Request, _: Obj) -> Reply {
    match dispatch(request) {
        Ok(()) => {
            tokio_mod_core::hud::say(request);
            Reply::Done
        }
        Err(reply) => reply,
    }
}

fn dispatch(request: &Request) -> Done {
    let (id, amount) = (request.action.as_str(), request.amount);
    if id == "revive" {
        return player::revive(&in_game()?);
    }
    let me = playing()?;
    if let Some((action, kinds)) = world::CREATURES.iter().find(|(action, _)| *action == id) {
        return world::creatures(&me, action, kinds, amount);
    }
    if let Some((_, boss)) = world::BOSSES.iter().find(|(action, _)| *action == id) {
        return world::boss(&me, *boss);
    }
    match id {
        "give_money" => money::give(&me, Money::Dollars, amount),
        "steal_money" => money::take(&me, Money::Dollars, amount),
        "give_euros" => money::give(&me, Money::Euros, amount),
        "steal_euros" => money::take(&me, Money::Euros, amount),
        "cash" => money::cash(&me, amount),
        "robbery" => money::robbery(&me, amount),
        "heal" => body::heal(&me, amount),
        "hurt" => body::hurt(&me, amount),
        "feed" => body::feed(&me, amount),
        "starve" => body::starve(&me, amount),
        "poison" => body::poison(&me),
        "fire" => body::fire(&me),
        "cleanse" => body::cleanse(&me),
        "kill" => body::kill(&me),
        "launch" => player::launch(&me),
        "push" => player::push(&me),
        "spin" => timed::spin(&me),
        "teleport" => player::teleport(&me),
        "to_start" => player::to_start(&me),
        "next_island" => world::island(&me, false),
        "last_island" => world::island(&me, true),
        "volcano" => world::volcano(&me),
        "fish_rain" => fish::rain(&me, amount),
        "giant_fish" => world::odd_fish(&me, true, amount),
        "tiny_fish" => world::odd_fish(&me, false, amount),
        "gulls" => world::gulls(&me, amount),
        "dynamite" => world::dynamite(&me, amount),
        "boss_heal" => world::boss_health(&me, amount, true),
        "boss_hurt" => world::boss_health(&me, amount, false),
        "line_snap" => fishing::snap(&me),
        "give_bait" => fishing::give_bait(&me, amount),
        "steal_bait" => fishing::take_bait(&me, amount),
        "cook_fish" => hands::cook(&me, false),
        "burn_fish" => hands::cook(&me, true),
        "boat_launch" => boat::launch(&me),
        "boat_push" => boat::push(&me),
        "boat_spin" => boat::spin(&me),
        "drop_item" => hands::drop_it(&me),
        "throw_item" => hands::throw_it(&me),
        "drop_items" => hands::drop_all(&me),
        "random_item" => hands::random_thing(&me),
        "random_tool" => hands::swap(&me),
        "random_skin" => hands::paint(&me),
        "ammo_full" => hands::ammo(&me, true),
        "ammo_empty" => hands::ammo(&me, false),
        _ if hands::start(&me, id, amount)? => Ok(()),
        _ => timed::start(&me, id, amount),
    }
}

fn unknown(id: &str) -> Reply {
    Reply::fail(UNKNOWN_ACTION, format!("Unknown action \"{id}\"."))
}

/// Drops what's still to come.
pub fn stop() {
    fish::stop();
    world::stop();
}

thread_local! {
    static CLOCK: Cell<f64> = const { Cell::new(0.0) };
}

/// Real seconds, for all that lasts a while: some effects change how fast the game's own go by. Without the ones the
/// player couldn't act in: this game goes on behind its menus.
pub fn clock() -> f64 {
    CLOCK.get()
}

/// Moves the clock on: the seconds of this frame, none while the player can't act.
fn pass() -> Result<f32, String> {
    let can_act = Me::find()?.map_or(Ok(false), |me| Ok::<_, String>(!me.blocked()? && !me.dead()?))?;
    if !can_act {
        return Ok(0.0);
    }
    let real: f32 = unbox(method!("UnityEngine", "Time", "get_unscaledDeltaTime", 0)?.call(null_mut(), &mut [])?)?;
    // Not past a tenth of a second: the game may have been out of sight
    let seconds = real.min(0.1);
    CLOCK.set(CLOCK.get() + f64::from(seconds));
    Ok(seconds)
}

/// What's spread over frames, after the frame's requests ran.
pub fn tick(_: Obj) {
    static TIME: Once = Once::new();
    static TIMED: Once = Once::new();
    static FISH: Once = Once::new();
    static WORLD: Once = Once::new();
    static HANDS: Once = Once::new();
    static BOAT: Once = Once::new();
    static HUD: Once = Once::new();
    // A failure that repeats every frame is logged once
    let seconds = pass().unwrap_or_else(|e| {
        TIME.log(&format!("The clock: {e}"));
        0.0
    });
    if let Err(e) = timed::tick(seconds) {
        TIMED.log(&format!("Timed effects: {e}"));
    }
    if let Err(e) = fish::tick() {
        FISH.log(&format!("The fish: {e}"));
        fish::stop();
    }
    if let Err(e) = world::tick() {
        WORLD.log(&format!("The creatures: {e}"));
        world::stop();
    }
    if let Err(e) = hands::tick() {
        HANDS.log(&format!("What's lent: {e}"));
    }
    if let Err(e) = boat::tick(seconds) {
        BOAT.log(&format!("The boat: {e}"));
    }
    if let Err(e) = hud::tick() {
        HUD.log(&format!("The screen: {e}"));
    }
}

/// The streamer's own player. Its pointers are good for this frame only.
pub struct Me {
    pub player: Obj,
}

impl Me {
    /// None at the main menu and while a game loads.
    pub fn find() -> Result<Option<Me>, String> {
        let player: Obj = field!("", "Player", "LocalPlayer")?.get_static();
        let there = unity::alive(player) && !on(field!("", "MainMenuManager", "IsInMenu"))?;
        Ok(there.then_some(Me { player }))
    }

    /// One of the player's own components, a field of `Player`.
    pub fn part(&self, part: Result<Field, String>) -> Result<Obj, String> {
        let part: Obj = part?.get(self.player);
        if unity::alive(part) {
            Ok(part)
        } else {
            Err("The player has lost one of their parts".into())
        }
    }

    pub fn movement(&self) -> Result<Obj, String> {
        self.part(field!("", "Player", "_movement"))
    }

    /// Where the player's body is: the middle of it.
    pub fn at(&self) -> Result<Vec3, String> {
        unity::position(self.part(field!("", "Player", "_transform"))?)
    }

    pub fn camera(&self) -> Result<Obj, String> {
        self.part(field!("", "Player", "_camera"))
    }

    /// Which way they look. The player's own piece for the camera doesn't turn with it.
    pub fn looks(&self) -> Result<Vec3, String> {
        let camera: Obj = field!("", "GameInfo", "<CurCamera>k__BackingField")?.get_static();
        unity::forward(unity::transform(camera)?)
    }

    pub fn vitals(&self) -> Result<Obj, String> {
        self.part(field!("", "Player", "_playerVitals"))
    }

    pub fn dead(&self) -> Result<bool, String> {
        let dying = self.part(field!("", "Player", "_playerDying"))?;
        Ok(field!("", "PlayerDying", "<IsDead>k__BackingField")?.get::<u8>(dying) != 0)
    }

    /// Whether a menu or a scene keeps the player from acting.
    pub fn blocked(&self) -> Result<bool, String> {
        Ok(on(field!("", "PauseManager", "<IsPaused>k__BackingField"))?
            || on(field!("", "PlayerThinking", "<IsThinking>k__BackingField"))?
            || on(field!("", "SelfDrivingBoat", "<IsDriving>k__BackingField"))?
            || on(field!("", "EndGameEffects", "<IsShowingEndGame>k__BackingField"))?)
    }

    /// `not_now` in somebody else's game: only the host's decides on this.
    pub fn hosting(&self) -> Done {
        if unbox_bool(
            method!("FishNet.Object", "NetworkBehaviour", "get_IsServerInitialized", 0)?.call(self.player, &mut [])?,
        )? {
            Ok(())
        } else {
            Err(not_now("Only the host of the game can do this."))
        }
    }
}

/// One of the game's static yes-or-no fields.
fn on(field: Result<Field, String>) -> Result<bool, String> {
    Ok(field?.get_static::<u8>() != 0)
}

/// The player, dead or alive: `not_in_game` at the main menu, `busy` for a moment that ends by itself.
fn in_game() -> Result<Me, Reply> {
    let me = Me::find()?.ok_or_else(|| not_in_game("Player.LocalPlayer"))?;
    if on(field!("", "EndGameEffects", "<IsShowingEndGame>k__BackingField"))? {
        return Err(Reply::fail(NOT_IN_GAME, "The game is over."));
    }
    if on(field!("", "IslandManager", "<IsLoading>k__BackingField"))? {
        return Err(busy("An island is loading."));
    }
    if me.blocked()? {
        return Err(busy("The game is paused, or a menu is open."));
    }
    Ok(me)
}

/// The player, for an action they have to feel.
fn playing() -> Result<Me, Reply> {
    let me = in_game()?;
    if me.dead()? {
        return Err(busy("The player is dead."));
    }
    Ok(me)
}

/// The layers of the ground: the islands, without the people, the boat and the things on them.
fn ground() -> Result<i32, String> {
    tokio_mod_core::runtime::unbox(method!("", "GameInfo", "get_LevelLayer", 0)?.call(null_mut(), &mut [])?)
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
}
