//! The creature turned harmless, kept so. EnemyService and the creature it spawns (EnemyController)
//! each have an IsHarmless of their own, and a creature spawned for the night starts dangerous, so
//! both are set, again on every frame, until it's turned dangerous or the shift ends.

use super::{unity, Done};
use std::cell::Cell;
use tokio_mod_core::runtime::{arg, class, field, method, unbox_bool, Method, Obj};

thread_local! {
    static HARMLESS: Cell<bool> = const { Cell::new(false) };
    // The EnemyService of the shift it was turned harmless in, compared only
    static SERVICE: Cell<usize> = const { Cell::new(0) };
}

pub fn set_harmless(harmless: bool) -> Done {
    let enemies = unity::service(class!("TwoPixels.Enemy", "EnemyService"))?;
    HARMLESS.set(harmless);
    SERVICE.set(enemies as usize);
    apply(enemies, harmless)?;
    Ok(())
}

pub fn harmless() -> bool {
    HARMLESS.get()
}

pub fn tick() -> Result<(), String> {
    if !HARMLESS.get() {
        return Ok(());
    }
    let enemies = unity::find_any(class!("TwoPixels.Enemy", "EnemyService")?)?;
    // A new shift starts with the game's own creature
    if !unity::alive(enemies) || enemies as usize != SERVICE.get() {
        HARMLESS.set(false);
        return Ok(());
    }
    apply(enemies, true)
}

fn apply(enemies: Obj, harmless: bool) -> Result<(), String> {
    let service = (
        method!("TwoPixels.Enemy", "EnemyService", "get_IsHarmless", 0)?,
        method!("TwoPixels.Enemy", "EnemyService", "set_IsHarmless", 1)?,
    );
    set(enemies, harmless, service)?;
    let creature: Obj = field!("TwoPixels.Enemy", "EnemyService", "_activeEnemy")?.get(enemies);
    if unity::alive(creature) {
        let controller = (
            method!("TwoPixels.Enemy", "EnemyController", "get_IsHarmless", 0)?,
            method!("TwoPixels.Enemy", "EnemyController", "set_IsHarmless", 1)?,
        );
        set(creature, harmless, controller)?;
    }
    Ok(())
}

// Writes IsHarmless only when it differs
fn set(obj: Obj, mut harmless: bool, (get, put): (Method, Method)) -> Result<(), String> {
    if unbox_bool(get.call(obj, &mut [])?)? != harmless {
        put.call(obj, &mut [arg(&mut harmless)])?;
    }
    Ok(())
}
