//! What happens to the player at once: launched, pushed, sent somewhere else, another tool in hand.

use super::pile::{self, Tide};
use super::Scene;
use std::f32::consts::TAU;
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, field, method, unbox, unbox_bool, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// Metres per second. The game's jump leaves the floor at 8.9 and falls at 24 per second
const LAUNCH: f32 = 20.0;
const PUSH: f32 = 22.0;
const PUSH_HOP: f32 = 5.0;

/// `busy` during a tool's own leap, which moves the player itself for a second or two.
fn on_their_feet(scene: &Scene) -> Done {
    let leaping = method!("GoldDigger", "FirstPersonController", "get_ToolSlamActive", 0)?;
    if unbox_bool(leaping.call(scene.movement, &mut [])?)? {
        return Err(busy("The player is in a tool's leap."));
    }
    Ok(())
}

fn rise(scene: &Scene, speed: f32) -> Result<(), String> {
    field!("GoldDigger", "FirstPersonController", "_verticalVelocity")?.set(scene.movement, speed);
    Ok(())
}

pub fn launch(scene: &Scene) -> Done {
    on_their_feet(scene)?;
    Ok(rise(scene, LAUNCH)?)
}

/// A level direction, any.
fn any_way() -> Vec3 {
    let turn = unity::range(0.0, TAU);
    Vec3::new(turn.cos(), 0.0, turn.sin())
}

/// A shove to a random side, through the speed the game's own tools give the player, which wears off.
pub fn push(scene: &Scene) -> Done {
    on_their_feet(scene)?;
    field!("GoldDigger", "FirstPersonController", "_toolImpulse")?.set(scene.movement, any_way().scale(PUSH));
    Ok(rise(scene, PUSH_HOP)?)
}

const TRIES: u32 = 24;
const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
// The deepest the vault goes, and then some
const DROP: f32 = 60.0;
// Kept from what's in the way
const GAP: f32 = 1.0;

/// The ground of somewhere with room to stand, `near` to `far` metres away in the player's sight, so
/// it's never behind a wall.
pub fn spot(scene: &Scene, near: f32, far: f32) -> Result<Option<Vec3>, String> {
    let eye = unity::position(unity::transform(scene.camera)?)?;
    for _ in 0..TRIES {
        let (way, mut reach) = (any_way(), unity::range(near, far));
        if let Some(hit) = unity::raycast_solid(eye, way, reach + GAP)? {
            reach = hit.sub(eye).sqr_len().sqrt() - GAP;
        }
        if reach < near {
            continue;
        }
        let Some(ground) = unity::raycast_solid(eye.add(way.scale(reach)), DOWN, DROP)? else { continue };
        if !taken(scene, ground)? {
            return Ok(Some(ground));
        }
    }
    Ok(None)
}

/// Whether something is where the player would stand.
fn taken(scene: &Scene, ground: Vec3) -> Result<bool, String> {
    let body: Obj = field!("GoldDigger", "FirstPersonController", "_controller")?.get(scene.movement);
    let mut radius: f32 = unbox(method!("UnityEngine", "CharacterController", "get_radius", 0)?.call(body, &mut [])?)?;
    let height: f32 = unbox(method!("UnityEngine", "CharacterController", "get_height", 0)?.call(body, &mut [])?)?;
    // Off the ground a little: coins aren't level
    let mut feet = ground.add(UP.scale(radius + 0.25));
    let mut head = ground.add(UP.scale(height.max(2.0 * radius) - radius + 0.25));
    let (mut layers, mut triggers) = (unity::DEFAULT_LAYERS, unity::IGNORE_TRIGGERS);
    let check = method!("UnityEngine", "Physics", "CheckCapsule", 5)?;
    let args = &mut [arg(&mut feet), arg(&mut head), arg(&mut radius), arg(&mut layers), arg(&mut triggers)];
    unbox_bool(check.call(null_mut(), args)?)
}

/// A collider's box (Bounds): its middle and half its size.
#[repr(C)]
#[derive(Clone, Copy)]
struct Bounds {
    center: Vec3,
    extents: Vec3,
}

/// Where the player's feet are.
pub fn feet(scene: &Scene) -> Result<Vec3, String> {
    let body: Obj = field!("GoldDigger", "FirstPersonController", "_controller")?.get(scene.movement);
    let bounds: Bounds = unbox(method!("UnityEngine", "Collider", "get_bounds", 0)?.call(body, &mut [])?)?;
    Ok(bounds.center.sub(UP.scale(bounds.extents.y)))
}

/// Stands the player on a place, by the game's own blink. Not while a tool or the lift moves them.
fn stand_on(scene: &Scene, ground: Vec3) -> Result<bool, String> {
    let above = unity::position(unity::transform(scene.movement)?)?.sub(feet(scene)?);
    let mut to = ground.add(above).add(UP.scale(0.1));
    let moved = method!("GoldDigger", "FirstPersonController", "BlinkTo", 1)?;
    unbox_bool(moved.call(scene.movement, &mut [arg(&mut to)])?)
}

const TELEPORT: (f32, f32) = (5.0, 25.0);

/// Somewhere else on this floor.
pub fn teleport(scene: &Scene) -> Done {
    on_their_feet(scene)?;
    let ground = spot(scene, TELEPORT.0, TELEPORT.1)?.ok_or_else(|| not_now("There's nowhere to go from here."))?;
    if !stand_on(scene, ground)? {
        return Err(busy("The player can't be moved now."));
    }
    Ok(moved_away(scene)?)
}

/// Keeps the player out of the coins that come back. They ride up on the ones that rise over their
/// feet, since the pile isn't solid from inside, and the ones that trap them under a gallery or the
/// platform send them back to the start.
pub fn keep_on_top(scene: &Scene, big: bool) -> Result<(), String> {
    let feet = feet(scene)?;
    match pile::tide(scene, feet, big)? {
        Tide::Low => {}
        Tide::Over(by) => {
            stand_on(scene, feet.add(UP.scale(by)))?;
        }
        Tide::Shut => {
            unstuck(scene)?;
        }
    }
    Ok(())
}

/// Back to where the run started.
pub fn to_start(scene: &Scene) -> Done {
    if !unstuck(scene)? {
        return Err(busy("The player can't be moved now."));
    }
    Ok(())
}

/// The game's own Unstuck, without the minute it adds to the run.
fn unstuck(scene: &Scene) -> Result<bool, String> {
    let back = method!("GoldDigger", "FirstPersonController", "ReturnToSpawn", 0)?.call(scene.movement, &mut [])?;
    if !unbox_bool(back)? {
        return Ok(false);
    }
    moved_away(scene)?;
    Ok(true)
}

/// What the game's Unstuck does after a move: the deposit stops, and the magnetic shoes don't count
/// the way there as walked.
fn moved_away(scene: &Scene) -> Result<(), String> {
    let deposit: Obj =
        field!("GoldDigger", "GameProgressManager", "<ActiveDeposit>k__BackingField")?.get(scene.progress);
    if unity::alive(deposit) {
        method!("GoldDigger", "DepositMachine", "CancelDeposit", 0)?.call(deposit, &mut [])?;
    }
    let shoes: Obj = field!("GoldDigger", "GoldDiggerHUD", "_salvageAutomation")?.get(scene.hud);
    if unity::alive(shoes) {
        method!("GoldDigger", "SalvageAutomation", "ResetTravelTracking", 0)?.call(shoes, &mut [])?;
    }
    Ok(())
}

pub const HANDS: i32 = 0;
// ToolId's values, which the game saves
const TOOLS: [i32; 17] = [HANDS, 1, 2, 3, 4, 10, 13, 16, 24, 26, 27, 29, 30, 32, 33, 35, 36];

pub fn tool(scene: &Scene) -> Result<i32, String> {
    Ok(field!("GoldDigger", "GameProgressManager", "<EquippedTool>k__BackingField")?.get(scene.progress))
}

pub fn select(scene: &Scene, mut tool: i32) -> Result<(), String> {
    method!("GoldDigger", "ToolController", "Select", 1, "ToolId")?.call(scene.tools, &mut [arg(&mut tool)])?;
    Ok(())
}

/// The tools the player could take in hand instead of this one: `not_now` when there are none yet.
pub fn others(scene: &Scene) -> Result<Vec<i32>, Reply> {
    let unlocked = method!("GoldDigger", "ToolController", "IsUnlocked", 1)?;
    let equipped = tool(scene)?;
    let mut others = Vec::new();
    for mut tool in TOOLS {
        if tool != equipped && unbox_bool(unlocked.call(scene.tools, &mut [arg(&mut tool)])?)? {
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
