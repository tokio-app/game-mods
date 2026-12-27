//! What viewers do to the player's fishing: when something bites, how heavy it is, and the baits.

use super::timed::On;
use super::{fish, hands, Me};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, field, list_items, method, unbox, Class, Obj};
use tokio_mod_core::unity;

// Seconds under water until something bites, for baits that would take longer
const SOON: f32 = 0.5;
// Against its own weight, and its worth goes with it
const HEAVY: f32 = 4.0;

#[derive(Default)]
pub struct Fishing {
    // The last one we made heavier, compared only
    weighed: usize,
}

impl Fishing {
    pub fn tick(&mut self, me: &Me, on: &On) -> Result<(), String> {
        let (quick, none, heavy) = (on.is("quick_bites"), on.is("no_bites"), on.is("heavy_fish"));
        if !quick && !none && !heavy {
            return Ok(());
        }
        let Some((_, bait)) = line(me)? else { return Ok(()) };
        if none {
            field!("", "Bait", "<TimeUnderWater>k__BackingField")?.set(bait, 0f32);
        } else if quick {
            let wait = field!("", "Bait", "<RandomizedCatchTime>k__BackingField")?;
            wait.set(bait, wait.get::<f32>(bait).min(SOON));
        }
        let hooked: Obj = field!("", "Bait", "<ServerItemOnBait>k__BackingField")?.get(bait);
        if heavy && hooked as usize != self.weighed && unity::alive(hooked) {
            self.weighed = hooked as usize;
            weigh(hooked, HEAVY)?;
        }
        Ok(())
    }
}

/// So many times as heavy, and worth as much more.
pub fn weigh(fish: Obj, times: f32) -> Result<(), String> {
    let weight: Obj = field!("", "Item", "_syncedRandomWeight")?.get(fish);
    let now: f32 = unbox(Class::of(weight).method("get_Value", 0, &[])?.call(weight, &mut [])?)?;
    Class::of(weight).method("set_Value", 1, &[])?.call(weight, &mut [arg(&mut { now * times })])?;
    Ok(())
}

/// The rod in the player's hands, and the bait on its line.
fn line(me: &Me) -> Result<Option<(Obj, Obj)>, String> {
    let item = hands::held(me)?;
    if item.is_null() {
        return Ok(None);
    }
    let rod: Obj = field!("", "Item", "_fishingRod")?.get(item);
    if !unity::alive(rod) {
        return Ok(None);
    }
    let bait: Obj = field!("", "FishingRod", "_bait")?.get(rod);
    Ok(unity::alive(bait).then_some((rod, bait)))
}

/// What hangs on the line gets away.
pub fn snap(me: &Me) -> Done {
    if let Some((rod, bait)) = line(me)? {
        let hooked: Obj = field!("", "Bait", "<ItemOnBait>k__BackingField")?.get(bait);
        if unity::alive(hooked) {
            method!("", "FishingRod", "ReleaseItem", 1)?.call(rod, &mut [hooked])?;
            return Ok(());
        }
    }
    Err(busy("Nothing hangs on the player's line."))
}

/// The baits a player buys, by the game's number of each: 0 is the one every rod has.
struct Baits {
    inventory: Obj,
    // How many the player has of each, from number 1 on
    owned: Obj,
}

impl Baits {
    fn of(me: &Me) -> Result<Baits, String> {
        let inventory = me.part(field!("", "Player", "_inventory"))?;
        Ok(Baits { inventory, owned: field!("", "PlayerInventory", "_ownedBaits")?.get(inventory) })
    }

    fn kinds(&self) -> Result<usize, String> {
        unbox::<i32>(Class::of(self.owned).method("get_Count", 0, &[])?.call(self.owned, &mut [])?)
            .map(|count| count as usize)
    }

    fn count(&self, kind: usize) -> Result<i32, String> {
        let mut at = kind as i32 - 1;
        unbox(Class::of(self.owned).method("get_Item", 1, &[])?.call(self.owned, &mut [arg(&mut at)])?)
    }

    fn set(&self, kind: usize, mut count: i32) -> Result<(), String> {
        let mut at = kind as i32 - 1;
        let set = Class::of(self.owned).method("set_Item", 2, &[])?;
        set.call(self.owned, &mut [arg(&mut at), arg(&mut count)]).map(drop)
    }

    /// The one on the line.
    fn chosen(&self) -> Result<usize, String> {
        let kind: Obj = field!("", "PlayerInventory", "_curBait")?.get(self.inventory);
        unbox::<u8>(Class::of(kind).method("get_Value", 0, &[])?.call(kind, &mut [])?).map(usize::from)
    }

    fn choose(&self, kind: usize) -> Result<(), String> {
        let choose = method!("", "PlayerInventory", "ServerSetCurBait", 1)?;
        choose.call(self.inventory, &mut [arg(&mut { kind as u8 })]).map(drop)
    }
}

/// So many of the bait on the line, or of any when that's the one every rod has.
pub fn give_bait(me: &Me, count: i32) -> Done {
    me.hosting()?;
    let baits = Baits::of(me)?;
    let mut kind = baits.chosen()?;
    if kind == 0 {
        let all = list_items(field!("", "GameInfo", "_allBaits")?.get_static())?;
        let mut kinds = Vec::new();
        for kind in 1..=baits.kinds()? {
            if all.get(kind).is_some_and(|bait| unity::alive(*bait)) && is_lure(all[kind])? {
                kinds.push(kind);
            }
        }
        if kinds.is_empty() {
            return Err(not_now("The game has no bait to give."));
        }
        kind = unity::pick(&kinds);
    }
    baits.set(kind, baits.count(kind)?.saturating_add(count))?;
    baits.choose(kind)?;
    Ok(())
}

/// So many of the bait on the line are gone, or of another the player has.
pub fn take_bait(me: &Me, count: i32) -> Done {
    me.hosting()?;
    let baits = Baits::of(me)?;
    let mut kinds = vec![baits.chosen()?];
    kinds.extend(1..=baits.kinds()?);
    for kind in kinds.into_iter().filter(|kind| *kind > 0) {
        let there = baits.count(kind)?;
        if there > 0 {
            let left = (there - count).max(0);
            baits.set(kind, left)?;
            if left == 0 && baits.chosen()? == kind {
                baits.choose(0)?;
            }
            return Ok(());
        }
    }
    Err(not_now("The player has no bait to lose."))
}

/// Whether a bait brings fish of several kinds. The game's others are each for one creature, and mostly for a boss: viewers
/// have an action for those.
fn is_lure(bait: Obj) -> Result<bool, String> {
    let kinds = list_items(field!("", "BaitInfo", "_itemWeights")?.get(bait))?;
    let Some(first) = kinds.first().filter(|_| kinds.len() > 1) else { return Ok(false) };
    let first: Obj = field!("", "ItemInfoWeight", "fishable")?.get(*first);
    if !unity::alive(first) {
        return Ok(false);
    }
    let original: Obj = field!("", "Fishable", "_itemToSpawn")?.get(first);
    Ok(unity::alive(original) && !fish::is_boss(original))
}
