//! What happens to the player at once: thrown, bonked, sent somewhere else.

use super::{field, Scene};
use std::f32::consts::TAU;
use tokio_mod_core::protocol::{not_now, Done};
use tokio_mod_core::runtime::{arg, array_get, array_len, class, method, unbox, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// Metres per second. The game falls at 25 per second
const LAUNCH: f32 = 20.0;
const PUSH: f32 = 14.0;
const PUSH_HOP: f32 = 6.0;
// Seconds the movement library doesn't hold the player to the ground, or they'd never leave it
const OFF_GROUND: f32 = 0.2;

/// Throws the player, whatever they were doing.
pub fn throw(player: Obj, mut speed: Vec3, mut sideways: bool) -> Result<(), String> {
    method!("ECM2", "Character", "PauseGroundConstraint", 1)?.call(player, &mut [arg(&mut { OFF_GROUND })])?;
    method!("ECM2", "Character", "LaunchCharacter", 3)?
        .call(player, &mut [arg(&mut speed), arg(&mut true), arg(&mut sideways)])?;
    Ok(())
}

/// A level direction, any.
pub fn any_way() -> Vec3 {
    let turn = unity::range(0.0, TAU);
    Vec3::new(turn.cos(), 0.0, turn.sin())
}

pub fn launch(scene: &Scene) -> Done {
    Ok(throw(scene.player, UP.scale(LAUNCH), false)?)
}

pub fn push(scene: &Scene) -> Done {
    Ok(throw(scene.player, any_way().scale(PUSH).add(UP.scale(PUSH_HOP)), true)?)
}

/// The game's own rake, stepped on.
pub fn bonk(scene: &Scene) -> Done {
    let rakes = unity::find_all(class!("", "RakeTrapBonkV3")?)?;
    if array_len(rakes) == 0 {
        return Err(not_now("There's no rake in this world."));
    }
    method!("", "RakeTrapBonkV3", "Bonk", 1)?.call(array_get(rakes, 0), &mut [scene.player])?;
    Ok(())
}

pub fn feet(player: Obj) -> Result<Vec3, String> {
    unbox(method!("ECM2", "Character", "GetPosition", 0)?.call(player, &mut [])?)
}

fn send(player: Obj, mut to: Vec3) -> Result<(), String> {
    method!("QuadrillionCarrots", "PlayerCharacter", "Teleport", 1, "Vector3")?.call(player, &mut [arg(&mut to)])?;
    Ok(())
}

/// Somewhere else in the field they're in, or in the nearest one they may enter.
pub fn teleport(scene: &Scene) -> Done {
    let feet = feet(scene.player)?;
    let to = field::spot(scene, feet)?.ok_or_else(|| not_now("There's nowhere to go in this field."))?;
    Ok(send(scene.player, to.add(UP.scale(0.2)))?)
}

/// Back to where the player started from.
pub fn to_start(scene: &Scene) -> Done {
    Ok(send(scene.player, scene.start()?)?)
}

// How near the player something of ours appears, in metres: seen coming, with time to run
const NEAREST: f32 = 6.0;
const FARTHEST: f32 = 9.0;
const TRIES: u32 = 24;
// The player's eyes, and how much higher or lower than the ground they're over the spot may be
const EYES: f32 = 1.6;
const STEP: f32 = 2.0;
// How high over it a jump or a launch may have them
const HIGH: f32 = 60.0;

/// Ground near the player, in the sight of someone standing where they are.
pub fn near(feet: Vec3) -> Result<Option<Vec3>, String> {
    let feet = unity::raycast_solid(feet.add(UP), UP.scale(-1.0), HIGH)?.unwrap_or(feet);
    let eyes = feet.add(UP.scale(EYES));
    for _ in 0..TRIES {
        let over = feet.add(any_way().scale(unity::range(NEAREST, FARTHEST))).add(UP.scale(STEP));
        let Some(ground) = unity::raycast_solid(over, UP.scale(-1.0), 2.0 * STEP)? else { continue };
        if unity::linecast(eyes, ground.add(UP.scale(0.5)))?.is_none() {
            return Ok(Some(ground));
        }
    }
    Ok(None)
}
