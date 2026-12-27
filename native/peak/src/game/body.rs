//! What happens to the scout at once: falls, launches, balloons, warps, passing out, death and revival.

use super::items::component;
use super::world::spawn;
use super::{dead, flag, status, Me};
use std::cell::Cell;
use std::ptr::null_mut;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, class, field, list_items, method, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

const TRIP_SECONDS: f32 = 2.5;
// The scout cannon's own is 500 to 2,000, by its prefab
const LAUNCH_FORCE: f32 = 1800.0;
// What the landing may take of the stamina bar, for so many seconds: it hurts, but can't kill alone
const LANDING_CAP: (f32, f32) = (0.3, 15.0);
const MAX_BALLOONS: i32 = 10;
const BALLOON_COLORS: i32 = 5;

fn let_go(me: &Me) -> Result<(), String> {
    let climbing = me.part(field!("", "Character/CharacterRefs", "climbing"))?;
    method!("", "CharacterClimbing", "StopAnyClimbing", 0)?.call(climbing, &mut [])?;
    Ok(())
}

fn fall(me: &Me, mut seconds: f32, mut shake: f32) -> Result<(), String> {
    let_go(me)?;
    method!("", "Character", "Fall", 2)?.call(me.character, &mut [arg(&mut seconds), arg(&mut shake)])?;
    Ok(())
}

pub fn trip(me: &Me) -> Done {
    Ok(fall(me, TRIP_SECONDS, 5.0)?)
}

/// Straight up, as the scout cannon does it.
pub fn launch(me: &Me) -> Done {
    fall(me, 1.0, 5.0)?;
    let movement = me.part(field!("", "Character/CharacterRefs", "movement"))?;
    let (mut cap, mut seconds) = LANDING_CAP;
    method!("", "CharacterMovement", "CapFallDamage", 2)?.call(movement, &mut [arg(&mut cap), arg(&mut seconds)])?;
    let (mut force, mut min, mut max) = (UP.scale(LAUNCH_FORCE), 1f32, 1f32);
    method!("", "Character", "AddForce", 3)?
        .call(me.character, &mut [arg(&mut force), arg(&mut min), arg(&mut max)])?;
    Ok(())
}

pub fn balloons(me: &Me, count: i32) -> Done {
    let balloons = me.part(field!("", "Character/CharacterRefs", "balloons"))?;
    for i in 0..count.min(MAX_BALLOONS) {
        let mut color = i % BALLOON_COLORS;
        method!("", "CharacterBalloons", "TieNewBalloon", 1)?.call(balloons, &mut [arg(&mut color)])?;
    }
    Ok(())
}

/// The game wakes them up after 3 seconds, unless their statuses fill the bar.
pub fn pass_out(me: &Me) -> Done {
    method!("", "Character", "PassOutInstantly", 0)?.call(me.character, &mut [])?;
    Ok(())
}

/// The game's own death, which a checkpoint flag still prevents.
pub fn kill(me: &Me) -> Done {
    method!("", "Character", "DieInstantly", 0)?.call(me.character, &mut [])?;
    Ok(())
}

/// A dead scout is back where they died, with the curse the game gives for it. One who only passed out
/// is healed, and the game wakes them: its own revival would warp them to where they last died.
pub fn revive(me: &Me) -> Done {
    if dead(me.data)? {
        method!("", "Character", "Revive", 0)?.call(null_mut(), &mut [])?;
        return Ok(());
    }
    if !flag(me, field!("", "CharacterData", "passedOut"))? {
        return Err(not_now("The player is up."));
    }
    status::heal(me)
}

/// An extra life: the game's checkpoint flag, planted where the scout is. The next death brings them
/// back to it, alone too.
pub fn checkpoint(me: &Me) -> Done {
    let grounded = flag(me, field!("", "CharacterData", "isGrounded"))?;
    let at = if grounded { field!("", "CharacterData", "groundPos")?.get::<Vec3>(me.data) } else { me.center()? };
    let planted = component(spawn("Flag_planted_checkpoint", at)?, class!("", "CheckpointFlag"))?;
    method!("", "CheckpointFlag", "Initialize", 1)?.call(planted, &mut [me.character])?;
    Ok(())
}

// Seconds a passed-out scout has before dying while a friend is up. With nobody up, the game gives 10
const LAST_MINUTE: f64 = 60.0;

thread_local! {
    // When the scout passed out, in game time, and where the game's countdown to death (0 to 1) was
    static PASSED_OUT: Cell<Option<(f64, f32)>> = const { Cell::new(None) };
}

/// With nobody up, ten seconds are too few for a viewer's help to arrive, so on a stream the scout gets
/// the minute they'd have with friends. Holding the interact key still gives up at once.
pub fn last_minute(me: &Me) -> Result<(), String> {
    let input: Obj = field!("", "Character", "input")?.get(me.character);
    let giving_up = field!("", "CharacterInput", "interactIsPressed")?.get::<u8>(input) != 0;
    if dead(me.data)? || giving_up || !flag(me, field!("", "CharacterData", "fullyPassedOut"))? {
        PASSED_OUT.set(None);
        return Ok(());
    }
    let countdown = field!("", "CharacterData", "deathTimer")?;
    let (now, at) = (f64::from(unity::time()?), countdown.get::<f32>(me.data));
    let Some((since, from)) = PASSED_OUT.get() else {
        PASSED_OUT.set(Some((now, at)));
        return Ok(());
    };
    let most = countdown_at(from, now - since);
    if at > most {
        countdown.set(me.data, most);
    }
    Ok(())
}

fn countdown_at(from: f32, seconds: f64) -> f32 {
    from + (seconds / LAST_MINUTE) as f32
}

fn warp(me: &Me, mut to: Vec3) -> Result<(), String> {
    let mut poof = true;
    method!("", "Character", "WarpPlayer", 2)?.call(me.character, &mut [arg(&mut to), arg(&mut poof)])?;
    Ok(())
}

/// Back to the last campfire, or the beach before the first one.
pub fn warp_camp(me: &Me) -> Done {
    let camp = method!("", "MapHandler", "get_CurrentBaseCampSpawnPoint", 0)?.call(null_mut(), &mut [])?;
    if !unity::alive(camp) {
        return Err(busy("The island is loading."));
    }
    Ok(warp(me, unity::position(camp)?.add(UP))?)
}

/// To a random friend who's alive.
pub fn warp_friend(me: &Me) -> Done {
    let mut friends: Vec<Obj> = Vec::new();
    for other in list_items(field!("", "Character", "AllCharacters")?.get_static())? {
        if other != me.character && unity::alive(other) && !dead(Me::of(other)?.data)? {
            friends.push(other);
        }
    }
    if friends.is_empty() {
        return Err(not_now("Nobody else is climbing."));
    }
    Ok(warp(me, Me::of(unity::pick(&friends))?.center()?.add(UP))?)
}

pub fn camera_shake(seconds: i32) -> Done {
    let feel: Obj = field!("", "GamefeelHandler", "instance")?.get_static();
    if !unity::alive(feel) {
        return Err(busy("The camera isn't there yet."));
    }
    let (mut amount, mut seconds, mut scale) = (4f32, seconds as f32, 15f32);
    method!("", "GamefeelHandler", "AddPerlinShake", 3)?
        .call(feel, &mut [arg(&mut amount), arg(&mut seconds), arg(&mut scale)])?;
    // One more shakes along with it, not after it
    SHAKES.set(SHAKES.get().max(f64::from(unity::time()? + seconds)));
    Ok(())
}

thread_local! {
    // Until when the camera shakes, in game time
    static SHAKES: Cell<f64> = const { Cell::new(0.0) };
}

pub fn running(now: f64) -> Option<(&'static str, Left)> {
    let left = SHAKES.get() - now;
    (left > 0.0).then_some(("camera_shake", Left::Seconds(left)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_scout_has_a_minute_from_where_the_countdown_was() {
        assert_eq!(countdown_at(0.0, 0.0), 0.0);
        assert!((countdown_at(0.0, 30.0) - 0.5).abs() < 1e-6);
        // Half given up already: half a minute is left
        assert!((countdown_at(0.5, 30.0) - 1.0).abs() < 1e-6);
    }
}
