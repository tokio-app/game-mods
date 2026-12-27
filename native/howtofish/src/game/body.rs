//! The player's health and hunger, which the host's game keeps: both go from 0 to 100.

use super::Me;
use tokio_mod_core::protocol::{not_now, Done};
use tokio_mod_core::runtime::{arg, field, method, unbox, Class, Obj};
use tokio_mod_core::unity::{self, Vec3};

/// The value of one of the game's numbers it shares with everybody (a SyncVar).
fn shared(number: Obj) -> Result<i32, String> {
    unbox(Class::of(number).method("get_Value", 0, &[])?.call(number, &mut [])?)
}

fn set_shared(number: Obj, mut value: i32) -> Result<(), String> {
    Class::of(number).method("set_Value", 1, &[])?.call(number, &mut [arg(&mut value)])?;
    Ok(())
}

pub fn heal(me: &Me, mut percent: i32) -> Done {
    me.hosting()?;
    let vitals = me.vitals()?;
    if shared(field!("", "PlayerVitals", "_syncedHealth")?.get(vitals))? >= 100 {
        return Err(not_now("The player has all their health."));
    }
    method!("", "PlayerVitals", "Heal", 1)?.call(vitals, &mut [arg(&mut percent)])?;
    Ok(())
}

/// Takes so much of the player's health, which kills them with none left.
pub fn hurt(me: &Me, percent: i32) -> Done {
    me.hosting()?;
    damage(me, percent)
}

pub fn kill(me: &Me) -> Done {
    me.hosting()?;
    // More than any difficulty can soften
    damage(me, 100_000)
}

fn damage(me: &Me, mut amount: i32) -> Done {
    // Even right after another hit
    let (mut at, mut push, mut always) = (Vec3::default(), Vec3::default(), true);
    method!("", "PlayerVitals", "TakeDamage", 4)?
        .call(me.vitals()?, &mut [arg(&mut amount), arg(&mut at), arg(&mut push), arg(&mut always)])?;
    Ok(())
}

pub fn feed(me: &Me, mut percent: i32) -> Done {
    me.hosting()?;
    let vitals = me.vitals()?;
    if shared(field!("", "PlayerVitals", "_syncedFullness")?.get(vitals))? >= 100 {
        return Err(not_now("The player is full."));
    }
    method!("", "PlayerVitals", "RestoreFullness", 1)?.call(vitals, &mut [arg(&mut percent)])?;
    Ok(())
}

pub fn starve(me: &Me, mut percent: i32) -> Done {
    me.hosting()?;
    let vitals = me.vitals()?;
    if shared(field!("", "PlayerVitals", "_syncedFullness")?.get(vitals))? <= 0 {
        return Err(not_now("The player is starving already."));
    }
    method!("", "PlayerVitals", "LowerFullness", 1)?.call(vitals, &mut [arg(&mut percent)])?;
    Ok(())
}

/// The game's own poison, which wears off by itself.
pub fn poison(me: &Me) -> Done {
    me.hosting()?;
    method!("", "PlayerVitals", "ApplyNewPoison", 0)?.call(me.vitals()?, &mut [])?;
    Ok(())
}

/// Sets the player on fire, which burns out by itself.
pub fn fire(me: &Me) -> Done {
    me.hosting()?;
    method!("", "PlayerVitals", "ApplyNewFire", 0)?.call(me.vitals()?, &mut [])?;
    Ok(())
}

/// No poison and no fire.
pub fn cleanse(me: &Me) -> Done {
    me.hosting()?;
    let vitals = me.vitals()?;
    let mut any = false;
    for number in [field!("", "PlayerVitals", "_syncedPoison")?, field!("", "PlayerVitals", "_syncedFire")?] {
        let number: Obj = number.get(vitals);
        if shared(number)? > 0 {
            set_shared(number, 0)?;
            any = true;
        }
    }
    if any {
        Ok(())
    } else {
        Err(not_now("The player is neither poisoned nor on fire."))
    }
}

/// Keeps every harm away for a moment. On every frame of it.
pub fn shield(me: &Me) -> Result<(), String> {
    let vitals = me.vitals()?;
    field!("", "PlayerVitals", "_invulnerableUntil")?.set(vitals, unity::time()? + 0.5);
    // These two hurt all the same
    for number in [field!("", "PlayerVitals", "_syncedPoison")?, field!("", "PlayerVitals", "_syncedFire")?] {
        let number: Obj = number.get(vitals);
        if shared(number)? > 0 {
            set_shared(number, 0)?;
        }
    }
    Ok(())
}
