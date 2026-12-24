//! The carrots: out of the ground, into the bag, over to the selling point, and back onto the field.
//!
//! The mod only moves them, and only the ways the game itself does. A tool pulls them (`Interact`, what
//! every tool goes through), which puts them in the bag; the bag hands them out by the field they grew in;
//! and the selling point takes them from there, pays, and counts them for their field, as it does for the
//! robots. All of it happens within a frame, so the player's own bag is never seen with more. Loose
//! carrots lie where they land until a tool picks them up, and the game saves them.

use super::tools::{tool, HANDS};
use super::{field, its, money, player, taking, Scene};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{
    arg, array_items, array_len, field as class_field, list_items, method, unbox, Class, Field, Obj,
};
use tokio_mod_core::unity::{self, Vec3, UP};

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

    /// Takes so many out: how many there were, and an int[] with the id of the field each one grew in.
    fn take(&self, mut count: i32) -> Result<(i32, Obj), String> {
        let mut fields: Obj = null_mut();
        let taken: i32 = unbox(
            taking!(self.inventory, "Int32", "Int32[]&")?
                .call(self.inventory, &mut [arg(&mut count), arg(&mut fields)])?,
        )?;
        Ok((taken, fields))
    }

    /// An int[] of our own to fill in, with a place for each field: a copy of the bag's.
    fn numbers(&self) -> Result<Obj, String> {
        let live: Obj =
            class_field!("QuadrillionCarrots", "Inventory", "<CarrotsByField>k__BackingField")?.get(self.inventory);
        method!("System", "Array", "Clone", 0)?.call(live, &mut [])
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

/// Pulls up to so many carrots around a place into the bag, however full it is: how many came.
fn pull(scene: &Scene, mut at: Vec3, mut radius: f32, count: i32) -> Result<i32, String> {
    let bag = Bag::of(scene)?;
    let (before, size) = (bag.count()?, bag.size()?);
    // Every player has them from the start
    let mut tool = tool(scene, HANDS)?;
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

/// The nearest selling point the player opened.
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

/// Sells so many carrots: they fly over from a place, and are paid for. `by_field` says how many grew in
/// each field, by its id. The bag hands out a list instead, the field's id of each carrot: given to the
/// selling point as it is, it counts carrots for fields they never grew in.
fn sell(point: Obj, mut from: Vec3, mut count: i32, by_field: Obj) -> Result<(), String> {
    taking!(point, "Vector3", "Int32", "Int32[]", "Boolean", "Action")?
        .call(point, &mut [arg(&mut from), arg(&mut count), by_field, arg(&mut false), null_mut()])?;
    Ok(())
}

/// Carrots on their way.
#[derive(Default)]
struct Moving {
    // The world they're in, compared only: another one has other carrots
    world: usize,
    // From the field to the selling point, and from there back onto the field
    selling: i32,
    back: i32,
    // Game time of the next batch
    next: f64,
    // Batches in a row that found none to sell
    empty: u32,
}

thread_local! {
    static MOVING: RefCell<Moving> = RefCell::default();
}

/// Changes what's on its way in this world.
fn moving<T>(scene: &Scene, change: impl FnOnce(&mut Moving) -> T) -> T {
    MOVING.with_borrow_mut(|moving| {
        if moving.world != scene.world as usize {
            *moving = Moving { world: scene.world as usize, ..Moving::default() };
        }
        change(moving)
    })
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
    moving(scene, |moving| {
        moving.selling = moving.selling.saturating_add(amount);
        moving.empty = 0;
    });
    Ok(())
}

/// Sends so many sold carrots back onto the field they grew in, and the player pays back what they
/// brought. It takes what's sold when the amount is more, with the carrots other gifts are selling.
pub fn back(scene: &Scene, amount: i32) -> Done {
    let selling = moving(scene, |moving| moving.selling > 0);
    if !selling && field::with_sold(scene, player::feet(scene.player)?)?.is_none() {
        return Err(not_now("None of the open fields' carrots are sold."));
    }
    moving(scene, |moving| moving.back = moving.back.saturating_add(amount));
    Ok(())
}

// Seconds between batches, and the most carrots in one
const BEAT: f64 = 0.12;
const BATCH: i32 = 250;
// Metres around a spot of the field that a batch comes from
const REACH: f32 = 6.0;
// Batches that find nothing before the field counts as empty: its last few carrots may be anywhere
const GIVE_UP: u32 = 60;

/// The next batches, on every frame while there are any. One that fails ends them all: tried again, it
/// would go on taking carrots out of the count without dropping them.
pub fn tick() -> Result<(), String> {
    if MOVING.with_borrow(|moving| moving.selling <= 0 && moving.back <= 0) {
        return Ok(());
    }
    move_some().inspect_err(|_| {
        MOVING.take();
    })
}

fn move_some() -> Result<(), String> {
    let Some(scene) = Scene::find()? else {
        MOVING.take();
        return Ok(());
    };
    let now = f64::from(unity::time()?);
    let (selling, back, next) = moving(&scene, |moving| (moving.selling, moving.back, moving.next));
    if scene.blocked()? || now < next {
        return Ok(());
    }
    moving(&scene, |moving| moving.next = now + BEAT);
    if selling > 0 {
        let sold = sell_some(&scene, selling.min(BATCH))?;
        moving(&scene, |moving| {
            moving.selling -= sold;
            moving.empty = if sold > 0 { 0 } else { moving.empty + 1 };
            if moving.empty > GIVE_UP {
                moving.selling = 0;
            }
        });
    }
    if back > 0 {
        let came = bring_back(&scene, back.min(BATCH))?;
        moving(&scene, |moving| {
            moving.back -= came;
            // Nothing's sold, and nothing's on its way there
            if came == 0 && moving.selling <= 0 {
                moving.back = 0;
            }
        });
    }
    Ok(())
}

/// Pulls up to so many carrots at one spot, the player's own first, and sells them: how many.
fn sell_some(scene: &Scene, count: i32) -> Result<i32, String> {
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
    let bag = Bag::of(scene)?;
    let by_field = bag.numbers()?;
    let (count, fields) = bag.take(came)?;
    if count > 0 && !fields.is_null() {
        let counts = unsafe { ints(by_field) };
        counts.copy_from_slice(&tally(unsafe { ints(fields) }, counts.len()));
        sell(point, at.add(UP), count, by_field)?;
    }
    Ok(count)
}

// Carrots that fall at one spot of the field, from how high, and how far they scatter (metres per second)
const HEAP: i32 = 10;
const HEIGHT: f32 = 4.0;
const SCATTER: f32 = 2.0;
// How fast a loose carrot turns, as an exploding one makes them
const TURN: f32 = 10.0;

/// Drops up to so many sold carrots all over their field: how many.
fn bring_back(scene: &Scene, count: i32) -> Result<i32, String> {
    let feet = player::feet(scene.player)?;
    let Some(here) = field::with_sold(scene, feet)? else { return Ok(0) };
    let carrots: Obj = its!(scene.world, "<Carrots>k__BackingField")?.get(scene.world);
    let drop = taking!(carrots, "Vector3", "Vector3", "Int32", "Single", "Single", "Single", "Int32[]")?;
    // The field each of them grew in, for as many as there are fields: more than a heap
    let fields = Bag::of(scene)?.numbers()?;
    unsafe { ints(fields) }.fill(field::id(here)?);
    let heap = HEAP.min(array_len(fields) as i32);
    let mut came = 0;
    while came < count {
        let Some(spot) = field::spot_in(here, feet)? else { break };
        let mut some = field::unsell(here, heap.min(count - came))?;
        if some == 0 {
            break;
        }
        came += some;
        drop.call(
            carrots,
            &mut [
                arg(&mut spot.add(UP.scale(HEIGHT))),
                arg(&mut player::any_way()),
                arg(&mut some),
                arg(&mut { SCATTER }),
                arg(&mut 0f32),
                arg(&mut { TURN }),
                fields,
            ],
        )?;
    }
    money::refund(scene, came)?;
    field::redraw(here)?;
    Ok(came)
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

// The ways a burst goes, all around the player. Metres per second out and up, and the metres around the
// player the carrots come from: as an exploding carrot throws what a player carried
const WAYS: i32 = 8;
const OUT: f32 = 6.0;
const UPWARD: f32 = 5.0;
const AROUND: f32 = 0.5;

/// The bag bursts, and its carrots land around the player, to be picked up again.
pub fn burst_bag(scene: &Scene) -> Done {
    let bag = Bag::of(scene)?;
    let mut left = bag.count()?;
    if left <= 0 {
        return Err(busy("The bag is empty."));
    }
    let carrots: Obj = its!(scene.world, "<Carrots>k__BackingField")?.get(scene.world);
    // Found before anything leaves the bag
    let throw =
        taking!(carrots, "Transform", "Vector3", "Int32", "Single", "Single", "Single", "Single", "Single", "Int32[]")?;
    let player = unity::transform(scene.player)?;
    // Seconds it takes to empty: a big bag, longer
    let mut lasts = (left as f32 / 100.0).clamp(0.2, 2.0);
    let turn = unity::range(0.0, TAU);
    for way in 0..WAYS {
        let share = left / (WAYS - way);
        if share == 0 {
            continue;
        }
        let (mut count, fields) = bag.take(share)?;
        left -= count;
        if count == 0 || fields.is_null() {
            break;
        }
        let turn = turn + TAU * way as f32 / WAYS as f32;
        throw.call(
            carrots,
            &mut [
                player,
                arg(&mut Vec3::new(turn.cos(), 0.0, turn.sin())),
                arg(&mut count),
                arg(&mut { AROUND }),
                arg(&mut { OUT }),
                arg(&mut { UPWARD }),
                arg(&mut { TURN }),
                arg(&mut lasts),
                fields,
            ],
        )?;
    }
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
