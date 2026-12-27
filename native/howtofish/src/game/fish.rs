//! The fish that viewers rain down, dead and ready to sell: the kinds the player's own bait catches. The ones nobody sold
//! yet are on the counter.

use super::world::{near, over, put, spawn};
use super::{clock, Me};
use std::cell::RefCell;
use std::collections::VecDeque;
use tokio_mod_core::notice::{Left, COUNTER};
use tokio_mod_core::protocol::Done;
use tokio_mod_core::runtime::{arg, field, list_items, method, unbox, Class, Obj, Pin};
use tokio_mod_core::unity::{self, Vec3};

// What falls when the bait brings nothing: a cod
const COD: u8 = 20;
// One in so many shines, as in the water
const SHINY: f32 = 0.1;
// The most lying around at once: each is a thing of its own with bones, which everybody's game has to move. The oldest
// don't go: the rest of a rain waits until the player sold some
const MOST: usize = 80;
// How many fall in a second, and from how high
const PER_SECOND: f64 = 12.0;
const HIGH: f32 = 9.0;

#[derive(Default)]
struct Fish {
    // The player they fall for, compared only
    player: usize,
    raining: i64,
    next: f64,
    // The ones that fell, until they're sold or gone
    lying: VecDeque<Pin>,
}

thread_local! {
    static FISH: RefCell<Fish> = RefCell::default();
}

pub fn rain(me: &Me, count: i32) -> Done {
    me.hosting()?;
    FISH.with_borrow_mut(|fish| {
        if fish.player != me.player as usize {
            fish.reset();
            fish.player = me.player as usize;
        }
        fish.raining += i64::from(count);
    });
    Ok(())
}

impl Fish {
    fn reset(&mut self) {
        self.lying.drain(..).for_each(Pin::free);
        *self = Fish::default();
    }

    /// Forgets the ones that were sold, eaten or taken by a bird.
    fn count(&mut self) {
        for _ in 0..self.lying.len() {
            if let Some(one) = self.lying.pop_front() {
                if unity::alive(one.get()) {
                    self.lying.push_back(one);
                } else {
                    one.free();
                }
            }
        }
    }
}

/// How many are still to be sold, the ones that haven't fallen yet too.
pub fn running() -> (&'static str, Left) {
    (COUNTER, Left::Count(FISH.with_borrow(|fish| fish.raining + fish.lying.len() as i64)))
}

/// The rest of a rain doesn't come.
pub fn stop() {
    FISH.with_borrow_mut(|fish| fish.raining = 0);
}

pub fn tick() -> Result<(), String> {
    if FISH.with_borrow(|fish| fish.raining == 0 && fish.lying.is_empty()) {
        return Ok(());
    }
    let me = match Me::find()? {
        Some(me) if FISH.with_borrow(|fish| fish.player == me.player as usize) => me,
        _ => {
            FISH.with_borrow_mut(Fish::reset);
            return Ok(());
        }
    };
    let falls = FISH.with_borrow_mut(|fish| {
        fish.count();
        fish.raining > 0 && fish.lying.len() < MOST && clock() >= fish.next
    });
    if !falls || me.blocked()? || me.dead()? {
        return Ok(());
    }
    let one = fall(&me)?;
    FISH.with_borrow_mut(|fish| {
        fish.next = clock() + 1.0 / PER_SECOND;
        fish.raining -= 1;
        fish.lying.push_back(Pin::new(one));
    });
    Ok(())
}

/// One dead fish out of the sky.
fn fall(me: &Me) -> Result<Obj, String> {
    let at = over(near(me, 1.0, 9.0)?, HIGH)?;
    let dead = |fish: Obj| -> Result<(), String> {
        method!("", "Creature", "ServerKillOnSpawn", 0)?.call(fish, &mut [])?;
        if unity::random() < SHINY {
            method!("", "Creature", "SetDrip", 0)?.call(fish, &mut [])?;
        }
        Ok(())
    };
    match catch(me, at)? {
        Some(kind) => put(kind, at, dead),
        None => spawn(COD, at, dead),
    }
}

/// What the player's bait would catch here: one of the game's originals. None for a boss, or no bait.
fn catch(me: &Me, mut at: Vec3) -> Result<Option<Obj>, String> {
    let inventory = me.part(field!("", "Player", "_inventory"))?;
    let bait: Obj = field!("", "PlayerInventory", "_curBait")?.get(inventory);
    let bait: u8 = unbox(Class::of(bait).method("get_Value", 0, &[])?.call(bait, &mut [])?)?;
    let baits = list_items(field!("", "GameInfo", "_allBaits")?.get_static())?;
    let Some(bait) = baits.get(usize::from(bait)).copied().filter(|bait| unity::alive(*bait)) else { return Ok(None) };
    let kinds: Obj = field!("", "BaitInfo", "_itemWeights")?.get(bait);
    if list_items(kinds)?.is_empty() {
        return Ok(None);
    }
    let manager: Obj = field!("", "CreatureManager", "Instance")?.get_static();
    let kind = method!("", "CreatureManager", "GetRandomItem", 2)?.call(manager, &mut [arg(&mut at), kinds])?;
    if !unity::alive(kind) {
        return Ok(None);
    }
    let original: Obj = field!("", "Fishable", "_itemToSpawn")?.get(kind);
    Ok((unity::alive(original) && boss_type(original) == Some(0)).then_some(original))
}

/// Which of the game's bosses one of its originals is, 0 for none of them. None for a thing out of the water that's no
/// creature, like a bottle.
fn boss_type(original: Obj) -> Option<i32> {
    Class::of(original).field("_bossType").ok().map(|boss| boss.get(original))
}

pub fn is_boss(original: Obj) -> bool {
    boss_type(original).is_some_and(|boss| boss != 0)
}
