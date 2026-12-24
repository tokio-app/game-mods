//! The player's coins. They go up without end as the game goes on, so an amount is a percentage of what
//! the player has.

use super::{its, Scene};
use tokio_mod_core::protocol::{not_now, Done};
use tokio_mod_core::runtime::{arg, field, unbox, Obj};

/// So much more of the player's coins.
pub fn cash(scene: &Scene, percent: i32) -> Done {
    change(scene, f64::from(percent))
}

/// So much of the player's coins gone.
pub fn robbery(scene: &Scene, percent: i32) -> Done {
    change(scene, -f64::from(percent.min(100)))
}

/// Takes what so many carrots sell for out of the player's pocket, as far as it's there.
pub fn refund(scene: &Scene, carrots: i32) -> Result<(), String> {
    let price: f32 = its!(scene.world, "<CarrotSellPrice>k__BackingField")?.get(scene.world);
    let (coins, now) = coins(scene)?;
    put(coins, (now - f64::from(price) * f64::from(carrots)).max(0.0))
}

fn change(scene: &Scene, percent: f64) -> Done {
    let (coins, now) = coins(scene)?;
    if now <= 0.0 {
        return Err(not_now("The player has no coins."));
    }
    Ok(put(coins, after(now, percent))?)
}

/// The player's coins, and how many they are.
fn coins(scene: &Scene) -> Result<(Obj, f64), String> {
    let coins: Obj = field!("QuadrillionCarrots", "Inventory", "Coins")?.get(scene.inventory()?);
    Ok((coins, unbox(its!(coins, "get_Value", 0)?.call(coins, &mut [])?)?))
}

/// The game's own setter: it keeps the number the way its anti-cheat wants it, and tells the screen.
fn put(coins: Obj, mut value: f64) -> Result<(), String> {
    its!(coins, "set_Value", 1)?.call(coins, &mut [arg(&mut value)])?;
    Ok(())
}

fn after(coins: f64, percent: f64) -> f64 {
    (coins * (1.0 + percent / 100.0)).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::after;

    #[test]
    fn a_percentage_of_what_the_player_has() {
        assert_eq!(after(200.0, 50.0), 300.0);
        assert_eq!(after(200.0, -25.0), 150.0);
        assert_eq!(after(200.0, -100.0), 0.0);
        assert_eq!(after(1e15, 50.0), 1.5e15);
    }
}
