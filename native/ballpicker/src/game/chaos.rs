//! The actions done in one go: the balls thrown about, the bag emptied.

use super::{player, Done};
use tokio_mod_core::protocol::busy;
use tokio_mod_core::runtime::{arg, field, method, unbox_bool, Obj};
use tokio_mod_core::unity;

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
