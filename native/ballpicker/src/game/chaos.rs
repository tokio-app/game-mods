//! The actions done in one go: the balls thrown about, the bag emptied, the player sent home, the
//! cart left or called back.

use super::{player, Done};
use tokio_mod_core::protocol::{busy, not_now, Reply};
use tokio_mod_core::runtime::{arg, field, method, unbox_bool, Obj};
use tokio_mod_core::unity::{self, Vec3};

// Metres around the player, and the speeds the balls get in m/s: (outward min, max, up min, max).
// The game's sand piles burst at 0.6-1.8 and 1.6-2.6 (SandPileLayout's defaults); this is wilder.
const BURST_RADIUS: f32 = 5.0;
const BURST_IMPULSE: [f32; 4] = [2.0, 4.5, 3.0, 5.5];

/// Throws the balls around the player up and out, with the sim's own burst (the one that digs out a
/// sand pile).
pub fn ball_burst(session: Obj) -> Done {
    let sim: Obj = field!("GolfYard.Gameplay", "GameSession", "sim")?.get(session);
    if !unity::alive(sim) || !unbox_bool(method!("GolfYard.Sim", "BallSimSystem", "get_Ready", 0)?.call(sim, &mut [])?)?
    {
        return Err(busy("The balls aren't loaded yet."));
    }
    let at = unity::position(unity::transform(player(session)?)?)?;
    // A Vector2 (x, z) and a Vector4 are passed as their floats
    let mut center = [at.x, at.z];
    let (mut radius, mut seed, mut impulse) = (BURST_RADIUS, unity::range(1.0, 10_000.0).floor(), BURST_IMPULSE);
    method!("GolfYard.Sim", "BallSimSystem", "SandBurst", 4)?
        .call(sim, &mut [arg(&mut center), arg(&mut radius), arg(&mut seed), arg(&mut impulse)])?;
    Ok(())
}

/// Empties the bag: its balls are lost, neither paid nor dropped back on the field.
pub fn empty_bag(session: Obj) -> Done {
    let bag = method!("GolfYard.Gameplay", "GameSession", "get_Bag", 0)?.call(session, &mut [])?;
    if bag.is_null() {
        return Err(busy("The game session is loading."));
    }
    method!("GolfYard.Gameplay", "Bag", "Clear", 0)?.call(bag, &mut [])?;
    Ok(())
}

/// The game's own Unstuck: out of the cart, the player back where the session started, the cart
/// back to its start, with the game's "unstuck" notice.
pub fn teleport(session: Obj) -> Done {
    let player = player(session)?;
    method!("GolfYard.Gameplay", "GameSession", "Unstuck", 0)?.call(session, &mut [])?;
    // The game's rescue leaves a flying player where they are
    let flying = unbox_bool(method!("GolfYard.Gameplay", "PlayerController", "get_GodFly", 0)?.call(player, &mut [])?)?;
    if flying && field!("GolfYard.Gameplay", "GameSession", "_rescueHomeSet")?.get::<u8>(session) != 0 {
        let mut home: Vec3 = field!("GolfYard.Gameplay", "GameSession", "_playerHomePos")?.get(session);
        let mut yaw: f32 = field!("GolfYard.Gameplay", "GameSession", "_playerHomeYaw")?.get(session);
        let mut pitch = 0.0f32;
        method!("GolfYard.Gameplay", "PlayerController", "WarpTo", 1)?.call(player, &mut [arg(&mut home)])?;
        method!("GolfYard.Gameplay", "PlayerController", "SetLookDirection", 2)?
            .call(player, &mut [arg(&mut yaw), arg(&mut pitch)])?;
    }
    Ok(())
}

/// The session's cart, once it's unlocked: `not_now` before.
fn cart(session: Obj) -> Result<Obj, Reply> {
    let cart: Obj = field!("GolfYard.Gameplay", "GameSession", "cart")?.get(session);
    let unlocked = unity::alive(cart)
        && unbox_bool(
            method!("UnityEngine", "GameObject", "get_activeSelf", 0)?.call(unity::game_object(cart)?, &mut [])?,
        )?;
    if unlocked {
        Ok(cart)
    } else {
        Err(not_now("The player has no cart yet."))
    }
}

fn driving(cart: Obj) -> Result<bool, String> {
    unbox_bool(method!("GolfYard.Gameplay", "CartController", "get_IsDriving", 0)?.call(cart, &mut [])?)
}

/// Gets the player out of the cart, where the game's own exit puts them.
pub fn cart_kick(session: Obj) -> Done {
    let cart = cart(session)?;
    if !driving(cart)? {
        return Err(not_now("The player isn't in the cart."));
    }
    method!("GolfYard.Gameplay", "CartController", "Exit", 0)?.call(cart, &mut [])?;
    Ok(())
}

/// Sends the cart back to its start, as the game's recall does, with its notice.
pub fn cart_recall(session: Obj) -> Done {
    let cart = cart(session)?;
    // The game refuses it then too
    if driving(cart)? {
        return Err(not_now("The player is in the cart."));
    }
    method!("GolfYard.Gameplay", "GameSession", "RecallCart", 0)?.call(session, &mut [])?;
    Ok(())
}
