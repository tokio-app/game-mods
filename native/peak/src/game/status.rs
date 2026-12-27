//! What fills or frees the stamina bar: the game's statuses, and its afflictions, the effects it
//! times, stacks and shows on screen by itself.

use super::Me;
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, class, field, method, unbox_bool, Obj};

/// Action id and CharacterAfflictions.STATUSTYPE. The amount is a percentage of a full stamina bar.
pub const STATUSES: &[(&str, &str)] = &[
    ("poison", "Poison"),
    ("cold", "Cold"),
    ("heat", "Hot"),
    ("drowsy", "Drowsy"),
    ("hunger", "Hunger"),
    ("injury", "Injury"),
    ("spores", "Spores"),
    ("curse", "Curse"),
    ("petrify", "Petrify"),
];

/// Action id and Affliction.AfflictionType. The amount is in seconds.
pub const AFFLICTIONS: &[(&str, &str)] = &[
    ("infinite_stamina", "InfiniteStamina"),
    ("invincible", "Invincibility"),
    ("fast", "FasterBoi"),
    ("low_gravity", "LowGravity"),
    ("blind", "Blind"),
    ("numb", "Numb"),
];

// What a spider's web gives (Spider.webDamage), which the player has to struggle out of
const WEB: f32 = 0.25;
// Thorns stick to places on the model, which run out
const MAX_THORNS: i32 = 20;

pub fn add(me: &Me, kind: &str, percent: i32) -> Done {
    add_share(me, kind, percent.min(100) as f32 / 100.0)
}

pub fn web(me: &Me) -> Done {
    add_share(me, "Web", WEB)
}

fn add_share(me: &Me, kind: &str, mut share: f32) -> Done {
    // Invincibility ends by itself, so nothing a viewer sent is lost to it
    if field!("", "CharacterData", "isInvincible")?.get::<u8>(me.data) != 0 && !["Curse", "Petrify"].contains(&kind) {
        return Err(busy("The player is invincible."));
    }
    let mut status: i32 = class!("", "CharacterAfflictions/STATUSTYPE")?.field(kind)?.get_static();
    // fromRPC, playEffects, notify, ignoreInvincibility, ignoreSkeleton: as the game's own debug commands
    let (mut no, mut yes) = (false, true);
    let added = method!("", "CharacterAfflictions", "AddStatus", 7)?.call(
        me.afflictions()?,
        &mut [
            arg(&mut status),
            arg(&mut share),
            arg(&mut no),
            arg(&mut yes),
            arg(&mut yes),
            arg(&mut no),
            arg(&mut no),
        ],
    )?;
    if !unbox_bool(added)? {
        return Err(not_now(format!("The game refused {kind}, as it does for a skeleton.")));
    }
    Ok(())
}

pub fn thorns(me: &Me, count: i32) -> Done {
    // 0 is a thorn, 1 an arrow
    let (mut kind, mut count) = (0, count.min(MAX_THORNS));
    method!("", "CharacterAfflictions", "AddThorns", 2)?
        .call(me.afflictions()?, &mut [arg(&mut kind), arg(&mut count)])?;
    Ok(())
}

/// Clears what the game lets anything cure, and pulls out the thorns. Curse and stone stay.
pub fn heal(me: &Me) -> Done {
    let (mut keep_curse, mut keep_petrify) = (true, true);
    let afflictions = me.afflictions()?;
    method!("", "CharacterAfflictions", "ClearAllStatus", 2)?
        .call(afflictions, &mut [arg(&mut keep_curse), arg(&mut keep_petrify)])?;
    method!("", "CharacterAfflictions", "RemoveAllThorns", 0)?.call(afflictions, &mut [])?;
    Ok(())
}

pub fn bonus_stamina(me: &Me, percent: i32) -> Done {
    let mut share = percent.min(100) as f32 / 100.0;
    method!("", "Character", "AddExtraStamina", 1)?.call(me.character, &mut [arg(&mut share)])?;
    Ok(())
}

/// Uses up all the stamina, the bonus too: a climber lets go of the wall.
pub fn drain_stamina(me: &Me) -> Done {
    let mut none = 0f32;
    method!("", "Character", "SetExtraStamina", 1)?.call(me.character, &mut [arg(&mut none)])?;
    method!("", "CharacterData", "set_currentStamina", 1)?.call(me.data, &mut [arg(&mut none)])?;
    Ok(())
}

fn affliction(kind: &str) -> Result<(i32, Obj), String> {
    let mut kind: i32 = class!("Peak.Afflictions", "Affliction/AfflictionType")?.field(kind)?.get_static();
    let made = method!("Peak.Afflictions", "Affliction", "CreateBlankAffliction", 1)?
        .call(null_mut(), &mut [arg(&mut kind)])?;
    if made.is_null() {
        return Err(format!("The game made no affliction {kind}"));
    }
    Ok((kind, made))
}

fn apply(me: &Me, affliction: Obj) -> Result<(), String> {
    let mut from_rpc = false;
    method!("", "CharacterAfflictions", "AddAffliction", 2)?
        .call(me.afflictions()?, &mut [affliction, arg(&mut from_rpc)])?;
    Ok(())
}

thread_local! {
    // The ones viewers started: the action, and its AfflictionType
    static STARTED: RefCell<Vec<(&'static str, i32)>> = const { RefCell::new(Vec::new()) };
}

/// The scout's affliction of a kind (an AfflictionType), while it's on.
fn on(me: &Me, mut kind: i32) -> Result<Option<Obj>, String> {
    let mut running: Obj = null_mut();
    let has = method!("", "CharacterAfflictions", "HasAfflictionType", 2)?
        .call(me.afflictions()?, &mut [arg(&mut kind), arg(&mut running)])?;
    Ok((unbox_bool(has)? && !running.is_null()).then_some(running))
}

/// One of the game's timed effects. The game keeps the longer of two, so one that's running gets the
/// seconds added instead: every gift counts.
pub fn afflict(me: &Me, action: &'static str, kind: &str, seconds: f32) -> Done {
    let total = field!("Peak.Afflictions", "Affliction", "totalTime")?;
    let (id, made) = affliction(kind)?;
    match on(me, id)? {
        Some(running) => total.set(running, total.get::<f32>(running) + seconds),
        None => {
            total.set(made, seconds);
            apply(me, made)?;
        }
    }
    STARTED.with_borrow_mut(|started| {
        started.retain(|(other, _)| *other != action);
        started.push((action, id));
    });
    Ok(())
}

pub fn any_running() -> bool {
    !STARTED.with_borrow(Vec::is_empty)
}

/// The game's timed effects that viewers started, and the seconds each has left.
pub fn running(me: &Me) -> Result<Vec<(&'static str, Left)>, String> {
    let (total, elapsed) = (
        field!("Peak.Afflictions", "Affliction", "totalTime")?,
        field!("Peak.Afflictions", "Affliction", "timeElapsed")?,
    );
    let mut running = Vec::new();
    for (action, kind) in STARTED.take() {
        if let Some(affliction) = on(me, kind)? {
            let left = total.get::<f32>(affliction) - elapsed.get::<f32>(affliction);
            running.push((action, Left::Seconds(left.max(0.0).into())));
            STARTED.with_borrow_mut(|started| started.push((action, kind)));
        }
    }
    Ok(running)
}

/// Pandora's Lunchbox: every status cleared, then random ones for about half the bar.
pub fn shuffle(me: &Me) -> Done {
    let (_, chaos) = affliction("Chaos")?;
    for (name, value) in [
        ("statusAmountAverage", 0.5f32),
        ("statusAmountStandardDeviation", 0.15),
        ("averageBonusStamina", 0.2),
        ("standardDeviationBonusStamina", 0.2),
    ] {
        class!("Peak.Afflictions", "Affliction_Chaos")?.field(name)?.set(chaos, value);
    }
    Ok(apply(me, chaos)?)
}
