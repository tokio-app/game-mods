//! The coffee machine's and the fruit basket's boosts. The game's stations remove a boost themselves
//! when it runs out, so one given here is removed here, after the stations' fallback duration.

use super::{unity, Done};
use std::cell::RefCell;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{Reply, FAILED};
use tokio_mod_core::runtime::{class, method, read_string, string, Obj};

// The stations' defaults (CoffeeStation.DefaultTierEffectIds, FruitBasketStation.DefaultFruitEffectIds)
// and fallback durations in seconds. A plain "coffee" or "apple" isn't an effect the game knows.
const BOOSTS: &[(&str, &str, f32)] = &[
    ("coffee", "CoffeeBoost_Base", 60.0),
    ("apple", "FruitBoost_Apple", 90.0),
    ("banana", "FruitBoost_Banana", 90.0),
    ("lemon", "FruitBoost_Lemon", 90.0),
    ("pear", "FruitBoost_Pear", 90.0),
];

#[derive(Default)]
struct Boosts {
    // Each food's boost still on: the id RemoveStatusEffect takes, and when it ends in game time,
    // so a pause holds it as it holds the stations'
    active: Vec<(&'static str, String, f32)>,
    // The StatusService the boosts are in, compared only: a new shift has another
    service: usize,
}

thread_local! {
    static BOOSTS_ON: RefCell<Boosts> = RefCell::default();
}

fn remove(status: Obj, handle: &str) -> Result<(), String> {
    method!("TwoPixels.Services.Status", "StatusService", "RemoveStatusEffect", 1)?
        .call(status, &mut [string(handle)])?;
    Ok(())
}

pub fn eat(food: &str) -> Done {
    let status = unity::service(class!("TwoPixels.Services.Status", "StatusService"))?;
    let &(food, effect, seconds) = BOOSTS.iter().find(|b| b.0 == food).expect("foods are in the catalog");
    let old = BOOSTS_ON.with_borrow_mut(|b| {
        if b.service != status as usize {
            b.active.clear();
            b.service = status as usize;
        }
        // The same food again starts its boost over, as the stations do
        let i = b.active.iter().position(|a| a.0 == food)?;
        Some(b.active.remove(i).1)
    });
    if let Some(old) = old {
        remove(status, &old)?;
    }
    let handle = method!("TwoPixels.Services.Status", "StatusService", "ApplyStatusEffect", 1)?
        .call(status, &mut [string(effect)])?;
    // The stations read an empty id the same way: nothing was added
    let Some(handle) = read_string(handle).filter(|h| !h.is_empty()) else {
        return Err(Reply::fail(FAILED, format!("StatusService didn't apply \"{effect}\".")));
    };
    let until = unity::time()? + seconds;
    BOOSTS_ON.with_borrow_mut(|b| b.active.push((food, handle, until)));
    Ok(())
}

/// The boosts still on, and the seconds each has left.
pub fn running(now: f32) -> Vec<(&'static str, Left)> {
    let left = |until: f32| Left::Seconds(f64::from(until - now).max(0.0));
    BOOSTS_ON.with_borrow(|b| b.active.iter().map(|(food, _, until)| (*food, left(*until))).collect())
}

pub fn tick() -> Result<(), String> {
    if BOOSTS_ON.with_borrow(|b| b.active.is_empty()) {
        return Ok(());
    }
    let ended = (|| {
        let status = unity::find_any(class!("TwoPixels.Services.Status", "StatusService")?)?;
        // The shift ended, and its boosts with it
        if !unity::alive(status) || BOOSTS_ON.with_borrow(|b| b.service != status as usize) {
            BOOSTS_ON.with_borrow_mut(|b| b.active.clear());
            return Ok(());
        }
        let now = unity::time()?;
        let due: Vec<String> = BOOSTS_ON.with_borrow_mut(|b| {
            let (due, on) = std::mem::take(&mut b.active).into_iter().partition(|a| now >= a.2);
            b.active = on;
            due.into_iter().map(|a: (&str, String, f32)| a.1).collect()
        });
        for handle in due {
            remove(status, &handle)?;
        }
        Ok::<(), String>(())
    })();
    if let Err(e) = ended {
        // Forgetting them logs this once, instead of failing again every frame
        BOOSTS_ON.with_borrow_mut(|b| {
            tokio_mod_core::log!("Food boosts forgotten, {} may stay on: {e}", b.active.len());
            b.active.clear();
        });
    }
    Ok(())
}
