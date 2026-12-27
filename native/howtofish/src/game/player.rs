//! What throws the player about, and where it puts them. The game moves them on their own computer, so all of this works
//! in anybody's game.

use super::{ground, timed, Me};
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, field, method, unbox, unbox_bool, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// Metres per second. The game pulls down harder than gravity
const LAUNCH: f32 = 22.0;

/// Up into the air.
pub fn launch(me: &Me) -> Done {
    on_foot(me)?;
    let mut up = UP.scale(LAUNCH);
    method!("", "PlayerMovement", "Knockback", 1)?.call(me.movement()?, &mut [arg(&mut up)])?;
    Ok(())
}

/// A shove to a random side.
pub fn push(me: &Me) -> Done {
    on_foot(me)?;
    let (x, z) = unity::range(0.0, std::f32::consts::TAU).sin_cos();
    timed::shove(me, Vec3::new(x, 0.0, z))
}

/// The game holds the player at the boat's wheel: they let go of it, and the action comes again in a moment.
pub fn on_foot(_: &Me) -> Done {
    if !unbox_bool(method!("", "Boat", "get_IsDrivingLocally", 0)?.call(null_mut(), &mut [])?)? {
        return Ok(());
    }
    method!("", "Server", "SetDriver", 1)?.call(server()?, &mut [null_mut()])?;
    Err(busy("The player is letting go of the boat's wheel."))
}

/// What everybody's game asks the host's through.
pub fn server() -> Result<Obj, String> {
    let server: Obj = field!("", "Server", "<Instance>k__BackingField")?.get_static();
    if unity::alive(server) {
        Ok(server)
    } else {
        Err("The game has no Server".into())
    }
}

// Metres around the player to look for a place in, and from how high
const NEAR: f32 = 8.0;
const FAR: f32 = 70.0;
const SKY: f32 = 60.0;
// From the ground to the middle of the player's body
const HALF: f32 = 1.2;
// The smallest island is a few metres in a lot of sea
const TRIES: u32 = 400;

/// Somewhere else on the island.
pub fn teleport(me: &Me) -> Done {
    on_foot(me)?;
    let from = me.at()?;
    let (layers, water) = (ground()?, water()?);
    for _ in 0..TRIES {
        let (x, z) = unity::range(0.0, std::f32::consts::TAU).sin_cos();
        let far = unity::range(NEAR, FAR);
        let over = from.add(Vec3::new(x * far, SKY, z * far));
        let Some(there) = unity::raycast_on(layers, over, UP.scale(-1.0), 2.0 * SKY)? else { continue };
        // The sea has a ground too
        if there.y > water + 0.5 {
            return Ok(put(me, there.add(UP.scale(HALF)), unity::range(0.0, 360.0))?);
        }
    }
    Err(busy("There's no other land nearby."))
}

/// Back to where the game has players appear on this island.
pub fn to_start(me: &Me) -> Done {
    on_foot(me)?;
    let mut from = Vec3::default();
    let at: Vec3 =
        unbox(method!("", "SpawnManager", "GetPlayerSpawnPos", 1)?.call(null_mut(), &mut [arg(&mut from)])?)?;
    let way: f32 =
        unbox(method!("", "SpawnManager", "GetPlayerSpawnRot", 1)?.call(null_mut(), &mut [arg(&mut from)])?)?;
    Ok(put(me, at, way)?)
}

/// Up again right where they fell, with all they carry.
pub fn revive(me: &Me) -> Done {
    me.hosting()?;
    if !me.dead()? {
        return Err(not_now("The player is alive."));
    }
    let dying = me.part(field!("", "Player", "_playerDying"))?;
    let body: Obj = field!("", "PlayerDying", "_deadPlayer")?.get(dying);
    if !unity::alive(body) {
        return Err(busy("The player is still falling."));
    }
    // With nobody else alive, the game would have them start over
    field!("", "PlayerDying", "_waitingForTpOnRespawn")?.set(dying, 0u8);
    method!("", "Server", "ResurrectPlayer", 2)?.call(server()?, &mut [me.player, body])?;
    Ok(())
}

fn put(me: &Me, mut at: Vec3, mut way: f32) -> Result<(), String> {
    method!("", "Player", "LocalTeleport", 3)?.call(me.player, &mut [arg(&mut at), arg(&mut way), arg(&mut true)])?;
    Ok(())
}

/// How high the sea is, without its waves.
pub fn water() -> Result<f32, String> {
    unbox(method!("", "WaterManager", "get_WaterHeight", 0)?.call(null_mut(), &mut [])?)
}
