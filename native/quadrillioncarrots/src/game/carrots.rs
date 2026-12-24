//! The carrots: out of the ground, into the bag, over to the selling point.
//!
//! The mod only moves them, and only the ways the game itself does. A tool pulls them (`Interact`, what
//! every tool goes through), which puts them in the bag; the bag hands them out by the field they grew in;
//! and the selling point takes them from there, pays, and counts them for their field, as it does for the
//! robots. All of it happens within a frame, so the player's own bag is never seen with more.

use super::{field, its, player, Scene};
use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::OnceLock;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{
    arg, array_items, array_len, field as class_field, list_items, method, unbox, Class, Field, Method, Obj,
};
use tokio_mod_core::unity::{self, Vec3, UP};

/// A method the game's obfuscator renames, found once by what it takes.
macro_rules! taking {
    ($obj:expr, $($param:literal),+) => {{
        static METHOD: OnceLock<Result<Method, String>> = OnceLock::new();
        METHOD.get_or_init(|| Class::of($obj).method_taking(&[$($param),+])).clone()
    }};
}

/// What a tool may do at once. The hands pull one carrot at a time: these are lifted for our own pull,
/// and put back in the same frame.
const LIMITS: [&str; 3] = ["MaxInteractCount", "MaxDamageCount", "MaxPickupCount"];
// More than any carrot takes
const HARD: f32 = 1e9;

/// The player's carrots, as the game counts them.
struct Bag {
    inventory: Obj,
    carrots: Obj,
}

impl Bag {
    fn of(scene: &Scene) -> Result<Bag, String> {
        let inventory = scene.inventory()?;
        let carrots: Obj = class_field!("QuadrillionCarrots", "Inventory", "Carrots")?.get(inventory);
        Ok(Bag { inventory, carrots })
    }

    fn count(&self) -> Result<i32, String> {
        unbox(its!(self.carrots, "get_Value", 0)?.call(self.carrots, &mut [])?)
    }

    fn size(&self) -> Result<i32, String> {
        unbox(its!(self.carrots, "get_Max", 0)?.call(self.carrots, &mut [])?)
    }

    fn resize(&self, mut size: i32) -> Result<(), String> {
        its!(self.carrots, "set_Max", 1)?.call(self.carrots, &mut [arg(&mut size)])?;
        Ok(())
    }

    /// Takes so many out: how many there were, and how many grew in each field, as an int[] by the
    /// field's id. What the game hands back is a list instead, the field's id of each carrot: given to the
    /// selling point as it is, it counts carrots for fields they never grew in.
    fn take(&self, mut count: i32) -> Result<(i32, Obj), String> {
        let live: Obj =
            class_field!("QuadrillionCarrots", "Inventory", "<CarrotsByField>k__BackingField")?.get(self.inventory);
        let by_field = method!("System", "Array", "Clone", 0)?.call(live, &mut [])?;
        let mut each: Obj = null_mut();
        let taken: i32 = unbox(
            taking!(self.inventory, "Int32", "Int32[]&")?
                .call(self.inventory, &mut [arg(&mut count), arg(&mut each)])?,
        )?;
        let ids: &[i32] = if each.is_null() { &[] } else { unsafe { ints(each) } };
        unsafe { ints(by_field) }.copy_from_slice(&tally(ids, array_len(by_field)));
        Ok((taken, by_field))
    }
}

/// An int[]'s numbers, good within the frame.
unsafe fn ints<'a>(array: Obj) -> &'a mut [i32] {
    std::slice::from_raw_parts_mut(array_items(array), array_len(array))
}

/// How many of the ids there are of each field.
fn tally(ids: &[i32], fields: usize) -> Vec<i32> {
    let mut by_field = vec![0; fields];
    for id in ids {
        if let Some(count) = usize::try_from(*id).ok().and_then(|id| by_field.get_mut(id)) {
            *count += 1;
        }
    }
    by_field
}

/// The player's hands, which every player has from the start.
fn hands(scene: &Scene) -> Result<Obj, String> {
    let tools: Obj = its!(scene.world, "Tools")?.get(scene.world);
    for tool in list_items(class_field!("QuadrillionCarrots", "ToolSelector", "<All>k__BackingField")?.get(tools))? {
        // ToolType.Hands
        if unity::alive(tool) && class_field!("QuadrillionCarrots", "Tool", "_type")?.get::<i32>(tool) == 0 {
            return Ok(tool);
        }
    }
    Err("The player has no hands".into())
}

/// Pulls up to so many carrots around a place into the bag, however full it is: how many came.
fn pull(scene: &Scene, mut at: Vec3, mut radius: f32, count: i32) -> Result<i32, String> {
    let bag = Bag::of(scene)?;
    let (before, size) = (bag.count()?, bag.size()?);
    let mut tool = hands(scene)?;
    let stats: Obj = class_field!("QuadrillionCarrots", "Tool", "_stats")?.get(tool);
    let limits = LIMITS.map(|name| Class::of(stats).field(name)).into_iter().collect::<Result<Vec<Field>, _>>()?;
    let picky = class_field!("QuadrillionCarrots", "ToolStats", "OnlyInteractWithClosestCarrotType")?;
    let was: Vec<i32> = limits.iter().map(|limit| limit.get(stats)).collect();
    let was_picky: u8 = picky.get(stats);

    limits.iter().for_each(|limit| limit.set(stats, count));
    picky.set(stats, 0u8);
    bag.resize(before + count)?;
    let carrots: Obj = its!(scene.world, "<Carrots>k__BackingField")?.get(scene.world);
    let pulled = its!(carrots, "Interact", 6).and_then(|interact| {
        interact.call(
            carrots,
            &mut [
                arg(&mut at),
                arg(&mut radius),
                arg(&mut { HARD }),
                arg(&mut 0f32),
                std::mem::replace(&mut tool, null_mut()),
                arg(&mut true),
            ],
        )
    });
    // Whatever became of it, the hands and the bag are the player's again
    limits.iter().zip(was).for_each(|(limit, was)| limit.set(stats, was));
    picky.set(stats, was_picky);
    bag.resize(size)?;
    pulled?;
    Ok(bag.count()? - before)
}

/// The nearest selling point the player opened, and where it is.
fn selling_point(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    let mut nearest: Option<(f32, Obj)> = None;
    for point in list_items(its!(scene.world, "<SellPoints>k__BackingField")?.get(scene.world))? {
        if !unity::alive(point) || class_field!("QuadrillionCarrots", "SellPoint", "_isUnlocked")?.get::<u8>(point) == 0
        {
            continue;
        }
        let far = unity::position(unity::transform(point)?)?.sub(feet).sqr_len();
        if nearest.is_none_or(|(best, _)| far < best) {
            nearest = Some((far, point));
        }
    }
    Ok(nearest.map(|(_, point)| point))
}

/// Sells so many carrots by the field they grew in: they fly over from a place, and are paid for.
fn sell(point: Obj, mut from: Vec3, mut count: i32, by_field: Obj) -> Result<(), String> {
    taking!(point, "Vector3", "Int32", "Int32[]", "Boolean", "Action")?
        .call(point, &mut [arg(&mut from), arg(&mut count), by_field, arg(&mut false), null_mut()])?;
    Ok(())
}

/// Carrots on their way to the selling point.
#[derive(Default)]
struct Delivery {
    // The world they're in, compared only: another one has other carrots
    world: usize,
    left: i32,
    // Game time of the next batch
    next: f64,
    // Batches in a row that found none
    empty: u32,
}

thread_local! {
    static DELIVERY: RefCell<Delivery> = RefCell::default();
}

/// Sends so many carrots from the field to the nearest selling point.
pub fn to_sell(scene: &Scene, amount: i32) -> Done {
    let feet = player::feet(scene.player)?;
    if selling_point(scene, feet)?.is_none() {
        return Err(not_now("The player has no selling point yet."));
    }
    if field::with_carrots(scene, feet)?.is_none() {
        return Err(not_now("There are no carrots left in the open fields."));
    }
    DELIVERY.with_borrow_mut(|delivery| {
        if delivery.world != scene.world as usize {
            *delivery = Delivery { world: scene.world as usize, ..Delivery::default() };
        }
        delivery.left = delivery.left.saturating_add(amount);
        delivery.empty = 0;
    });
    Ok(())
}

// Seconds between batches, and the most carrots in one
const BEAT: f64 = 0.12;
const BATCH: i32 = 250;
// Metres around a spot of the field that a batch comes from
const REACH: f32 = 6.0;
// Batches that find nothing before the field counts as empty: its last few carrots may be anywhere
const GIVE_UP: u32 = 60;

/// The next batch, on every frame while there is one.
pub fn tick() -> Result<(), String> {
    if DELIVERY.with_borrow(|delivery| delivery.left <= 0) {
        return Ok(());
    }
    let scene = match Scene::find()? {
        Some(scene) if DELIVERY.with_borrow(|delivery| delivery.world == scene.world as usize) => scene,
        _ => {
            DELIVERY.take();
            return Ok(());
        }
    };
    let now = f64::from(unity::time()?);
    if scene.blocked()? || DELIVERY.with_borrow(|delivery| now < delivery.next) {
        return Ok(());
    }
    let left = DELIVERY.with_borrow(|delivery| delivery.left);
    let sold = batch(&scene, left.min(BATCH))?;
    DELIVERY.with_borrow_mut(|delivery| {
        delivery.next = now + BEAT;
        delivery.left -= sold;
        delivery.empty = if sold > 0 { 0 } else { delivery.empty + 1 };
        if delivery.empty > GIVE_UP {
            *delivery = Delivery::default();
        }
    });
    Ok(())
}

/// Pulls up to so many carrots at one spot, the player's own first, and sells them: how many.
fn batch(scene: &Scene, count: i32) -> Result<i32, String> {
    let feet = player::feet(scene.player)?;
    let Some(point) = selling_point(scene, feet)? else { return Ok(0) };
    let Some(here) = field::with_carrots(scene, feet)? else { return Ok(0) };
    let mut at = feet;
    let mut came = if field::contains(here, feet)? { pull(scene, feet, REACH, count)? } else { 0 };
    if came == 0 {
        let Some(spot) = field::spot_in(here, feet)? else { return Ok(0) };
        at = spot;
        came = pull(scene, spot, REACH, count)?;
    }
    if came <= 0 {
        return Ok(0);
    }
    let (count, by_field) = Bag::of(scene)?.take(came)?;
    if count > 0 && !by_field.is_null() {
        sell(point, at.add(UP), count, by_field)?;
    }
    Ok(count)
}

/// Fills the bag from the field: `busy` while it's more than half full, so gifts wait for room.
pub fn fill_bag(scene: &Scene) -> Done {
    let bag = Bag::of(scene)?;
    let (count, size) = (bag.count()?, bag.size()?);
    if count * 2 > size {
        return Err(busy("The bag is more than half full."));
    }
    let feet = player::feet(scene.player)?;
    let here = field::with_carrots(scene, feet)?.ok_or_else(|| not_now("There are no carrots left."))?;
    let mut room = size - count;
    for _ in 0..12 {
        if room <= 0 {
            break;
        }
        if let Some(spot) = field::spot_in(here, feet)? {
            room -= pull(scene, spot, REACH, room)?;
        }
    }
    Ok(())
}

/// The bag bursts, and its carrots land around the player, to be picked up again. The game throws them as
/// an exploding carrot does.
pub fn burst_bag(scene: &Scene) -> Done {
    let bag = Bag::of(scene)?;
    let mut count = bag.count()?;
    if count <= 0 {
        return Err(busy("The bag is empty."));
    }
    let config: Obj = class_field!("QuadrillionCarrots", "Game", "<Config>k__BackingField")?.get_static();
    let bomb: Obj = class_field!("QuadrillionCarrots", "GameConfig", "ExplosiveCarrotPrefab")?.get(config);
    let mut throw = [0f32; 5];
    for (value, name) in throw.iter_mut().zip([
        "_droppedCarrotImpulse",
        "_droppedCarrotUpwardImpulse",
        "_droppedCarrotTorque",
        "_droppedCarrotMinSpawnTime",
        "_droppedCarrotMaxSpawnTime",
    ]) {
        *value = Class::of(bomb).field(name)?.get(bomb);
    }
    let [impulse, up, turn, soonest, latest] = &mut throw;
    taking!(bag.inventory, "PlayerCharacter", "Int32", "Single", "Single", "Single", "Single", "Single")?.call(
        bag.inventory,
        &mut [scene.player, arg(&mut count), arg(impulse), arg(up), arg(turn), arg(soonest), arg(latest)],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::tally;

    #[test]
    fn carrots_are_counted_for_the_fields_they_grew_in() {
        assert_eq!(tally(&[3, 3, 1, 3], 5), [0, 1, 0, 3, 0]);
        assert_eq!(tally(&[], 3), [0, 0, 0]);
        // A field the game doesn't have counts for none
        assert_eq!(tally(&[-1, 9, 2], 3), [0, 0, 1]);
    }
}
