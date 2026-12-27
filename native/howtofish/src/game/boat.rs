//! What viewers do to the boat, while the player is on it. The host's game moves it, and it takes everybody along.

use super::Me;
use std::cell::Cell;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, field, method, unbox, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

// Metres per second
const LAUNCH: f32 = 14.0;
const PUSH: f32 = 22.0;
// Radians per second, and the seconds it's kept up: the water stops a boat within half a turn
const SPIN: f32 = 6.5;
const KEPT: f32 = 1.6;

thread_local! {
    // The seconds a spin still has, below zero for one to the left
    static TURNING: Cell<f32> = const { Cell::new(0.0) };
}

/// Up into the air.
pub fn launch(me: &Me) -> Done {
    let (_, body) = boat(me)?;
    Ok(speed(body, UP.scale(LAUNCH))?)
}

/// Ahead, with a shove.
pub fn push(me: &Me) -> Done {
    let (boat, body) = boat(me)?;
    let motor: Obj = field!("", "Boat", "_curMotor")?.get(boat);
    // Away from its motor, which is at the back
    let ahead = place(body)?.sub(place(motor)?).flat();
    Ok(speed(body, ahead.scale(PUSH))?)
}

/// Twice around, to either side. Another one goes on the same way.
pub fn spin(me: &Me) -> Done {
    boat(me)?;
    let now = TURNING.get();
    let way = if now != 0.0 {
        now.signum()
    } else if unity::random() < 0.5 {
        1.0
    } else {
        -1.0
    };
    TURNING.set(now + way * KEPT);
    Ok(())
}

/// On every frame, with its seconds.
pub fn tick(seconds: f32) -> Result<(), String> {
    let left = TURNING.get();
    if left == 0.0 || seconds == 0.0 {
        return Ok(());
    }
    TURNING.set(if left.abs() > seconds { left - left.signum() * seconds } else { 0.0 });
    let Some(boat) = there()? else {
        TURNING.set(0.0);
        return Ok(());
    };
    let body: Obj = field!("", "Boat", "<HiddenPhysicsRig>k__BackingField")?.get(boat);
    let mut turn = UP.scale(left.signum() * SPIN);
    method!("UnityEngine", "Rigidbody", "set_angularVelocity", 1)?.call(body, &mut [arg(&mut turn)]).map(drop)
}

/// The boat everybody in the game shares.
pub fn there() -> Result<Option<Obj>, String> {
    let boat: Obj = field!("", "BoatManager", "<Boat>k__BackingField")?.get_static();
    Ok(unity::alive(boat).then_some(boat))
}

/// The boat the player is on, and the body the game moves it by.
fn boat(me: &Me) -> Result<(Obj, Obj), Reply> {
    me.hosting()?;
    let Some(boat) = there()? else { return Err(not_now("There's no boat.")) };
    let aboard: Obj = field!("", "Boat", "<LocalPlayerOnBoat>k__BackingField")?.get(boat);
    if !unity::alive(aboard) {
        return Err(busy("The player isn't on the boat."));
    }
    Ok((boat, field!("", "Boat", "<HiddenPhysicsRig>k__BackingField")?.get(boat)))
}

fn place(piece: Obj) -> Result<Vec3, String> {
    unity::position(unity::transform(piece)?)
}

/// Adds to how fast a body goes.
fn speed(body: Obj, more: Vec3) -> Result<(), String> {
    let now: Vec3 = unbox(method!("UnityEngine", "Rigidbody", "get_linearVelocity", 0)?.call(body, &mut [])?)?;
    method!("UnityEngine", "Rigidbody", "set_linearVelocity", 1)?.call(body, &mut [arg(&mut now.add(more))])?;
    Ok(())
}
