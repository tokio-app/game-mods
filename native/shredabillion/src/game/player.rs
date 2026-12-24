//! What happens to the player at once: thrown, sent somewhere else, another tool in hand.

use super::bills::spot;
use super::Scene;
use std::f32::consts::TAU;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, method, unbox, unbox_bool};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

// Metres per second, and the seconds the player stays down after it. The game falls at 24 per second
const LAUNCH: (f32, f32) = (15.0, 0.5);
const PUSH: (f32, f32) = (11.0, 0.45);
const PUSH_HOP: f32 = 4.5;
const TRIP: f32 = 2.0;

/// Throws the player as the game does it when a friend shoves them: `busy` while they're down already.
fn throw(scene: &Scene, mut speed: Vec3, mut down: f32) -> Done {
    let throw = method!("Game.Net.Fun", "CoopFun", "ThrowSelf", 2)?;
    if !unbox_bool(throw.call(scene.throws()?, &mut [arg(&mut speed), arg(&mut down)])?)? {
        return Err(busy("The player is down already."));
    }
    Ok(())
}

/// A level direction, any.
fn any_way() -> Vec3 {
    let turn = unity::range(0.0, TAU);
    Vec3::new(turn.cos(), 0.0, turn.sin())
}

pub fn launch(scene: &Scene) -> Done {
    throw(scene, UP.scale(LAUNCH.0), LAUNCH.1)
}

pub fn push(scene: &Scene) -> Done {
    throw(scene, any_way().scale(PUSH.0).add(UP.scale(PUSH_HOP)), PUSH.1)
}

/// Down on the floor for so many seconds.
pub fn knock_down(scene: &Scene, seconds: i32) -> Done {
    throw(scene, any_way().add(UP).scale(TRIP), seconds as f32)
}

const TELEPORT: (f32, f32) = (8.0, 40.0);

/// Somewhere else on the money.
pub fn teleport(scene: &Scene) -> Done {
    let mut to = spot(scene, TELEPORT.0, TELEPORT.1)?.add(UP.scale(0.3));
    let mut turned = Quat::look_flat(any_way());
    method!("Game.Player", "PlayerController", "Teleport", 2)?
        .call(scene.player, &mut [arg(&mut to), arg(&mut turned)])?;
    Ok(())
}

/// Back to where the game puts a player who falls out of the vault.
pub fn to_start(scene: &Scene) -> Done {
    method!("Game.Player", "PlayerController", "Respawn", 0)?.call(scene.player, &mut [])?;
    Ok(())
}

pub const HANDS: i32 = 0;
// ToolId's values
const TOOLS: std::ops::Range<i32> = 0..5;

pub fn tool(scene: &Scene) -> Result<i32, String> {
    unbox(method!("Game.Tools", "ToolService", "get_Active", 0)?.call(scene.tools()?, &mut [])?)
}

pub fn select(scene: &Scene, mut tool: i32) -> Result<(), String> {
    method!("Game.Tools", "ToolService", "Select", 1)?.call(scene.tools()?, &mut [arg(&mut tool)])?;
    Ok(())
}

/// The tools the player could take in hand instead of this one: `not_now` when there are none yet.
pub fn others(scene: &Scene) -> Result<Vec<i32>, Reply> {
    let unlocked = method!("Game.Tools", "ToolService", "IsUnlocked", 1)?;
    let (tools, active) = (scene.tools()?, tool(scene)?);
    let mut others = Vec::new();
    for mut tool in TOOLS {
        if tool != active && unbox_bool(unlocked.call(tools, &mut [arg(&mut tool)])?)? {
            others.push(tool);
        }
    }
    if others.is_empty() {
        return Err(not_now("The player has no other tool yet."));
    }
    Ok(others)
}

pub fn random_tool(scene: &Scene) -> Done {
    Ok(select(scene, unity::pick(&others(scene)?))?)
}
