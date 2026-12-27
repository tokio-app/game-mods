//! The carrots: out of the ground, into the bag, over to the selling point, and out of nowhere.
//!
//! The mod moves them the ways the game itself does. A tool pulls them (`Interact`, what every tool goes
//! through), which puts them in the bag; the bag hands them out by the field they grew in; and the selling
//! point takes them from there, pays, and counts them for their field, as it does for the robots. All of it
//! happens within a frame, so the player's own bag is never seen with more. Loose carrots lie where they
//! land until a tool picks them up, and the game saves them.
//!
//! What a gift asks for and the fields don't have is made up with new ones, so it always comes in full, and
//! the rain and the burst are all new ones. They count for the player's field like the others: the game stops
//! at its total.

use super::bag::{count_for, ints, Bag};
use super::tools::{tool, HANDS};
use super::{field, its, player, taking, Scene};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::ptr::null_mut;
use tokio_mod_core::notice::{self, Left, COUNTER};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, array_items, field as class_field, list_items, Class, Field, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

/// What a tool may do at once. The hands pull one carrot at a time: these are lifted for our own pull,
/// and put back in the same frame.
const LIMITS: [&str; 3] = ["MaxInteractCount", "MaxDamageCount", "MaxPickupCount"];
// More than any carrot takes
const HARD: f32 = 1e9;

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

/// Picks up to so many loose carrots around a place into the bag, however full it is, and pulls the planted
/// ones too if asked: how many came.
fn pull(scene: &Scene, mut at: Vec3, mut radius: f32, count: i32, planted: bool) -> Result<i32, String> {
    let bag = Bag::of(scene)?;
    let (before, size) = (bag.count()?, bag.size()?);
    // Every player has them from the start
    let mut tool = tool(scene, HANDS)?;
    let stats: Obj = class_field!("QuadrillionCarrots", "Tool", "_stats")?.get(tool);
    let limits = LIMITS.map(|name| Class::of(stats).field(name)).into_iter().collect::<Result<Vec<Field>, _>>()?;
    let picky = class_field!("QuadrillionCarrots", "ToolStats", "OnlyInteractWithClosestCarrotType")?;
    let was: Vec<i32> = limits.iter().map(|limit| limit.get(stats)).collect();
    let was_picky: u8 = picky.get(stats);

    let ours = [count, if planted { count } else { 0 }, count];
    limits.iter().zip(ours).for_each(|(limit, ours)| limit.set(stats, ours));
    picky.set(stats, 0u8);
    bag.resize(before + count)?;
    let carrots = carrots(scene)?;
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

/// The world's carrots.
fn carrots(scene: &Scene) -> Result<Obj, String> {
    Ok(its!(scene.world, "<Carrots>k__BackingField")?.get(scene.world))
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

/// Sells the carrots a robot of ours holds as it leaves.
pub fn sell_from(scene: &Scene, from: Vec3, count: i32, by_field: Obj) -> Result<(), String> {
    match selling_point(scene, from)? {
        Some(point) => sell(point, from.add(UP), count, by_field),
        None => Ok(()),
    }
}

/// Carrots on their way.
#[derive(Default)]
struct Moving {
    // The world they're in, compared only: another one has other carrots
    world: usize,
    // From the field to the selling point
    selling: i32,
    // Tries in a row that found hardly any to sell
    poor: u32,
    // Out of the sky, and how many of them at once
    raining: i32,
    heavy: i32,
    // Out of the player's feet
    bursting: i32,
    // Of those that fell and burst out, how many nobody picked up yet, and how many new carrots there were by then
    lying: i32,
    new: i32,
    // Game time of the next batch
    next: f64,
}

impl Moving {
    fn idle(&self) -> bool {
        [self.selling, self.raining, self.bursting, self.lying].iter().all(|left| *left <= 0)
    }

    /// There are so many new carrots now. What's gone was picked up or sold, by whoever.
    fn picked_up(&mut self, new: i32) {
        self.lying = (self.lying - (self.new - new).max(0)).max(0);
        self.new = new;
    }

    /// There are so many right after some came.
    fn came(&mut self, new: i32) {
        self.lying += (new - self.new).max(0);
        self.new = new;
    }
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

/// Sends so many carrots from the field to the nearest selling point, and new ones for what it doesn't have.
pub fn to_sell(scene: &Scene, amount: i32) -> Done {
    let feet = player::feet(scene.player)?;
    if selling_point(scene, feet)?.is_none() {
        return Err(not_now("The player has no selling point yet."));
    }
    moving(scene, |moving| {
        moving.selling = moving.selling.saturating_add(amount);
        moving.poor = 0;
    });
    notice::taken("carrots", amount.into());
    Ok(())
}

/// How many are still to be sold, and how many of viewers' the player still has to pick up, on one counter (the user's
/// call).
pub fn running() -> [(&'static str, Left); 2] {
    MOVING.with_borrow(|moving| {
        let pending = [moving.raining, moving.bursting, moving.lying].map(i64::from).iter().sum();
        [("carrots", Left::Count(moving.selling.into())), (COUNTER, Left::Count(pending))]
    })
}

/// The field new carrots count for, whose own the player can sell.
fn growing(scene: &Scene) -> Result<Option<Obj>, String> {
    field::here(scene, player::feet(scene.player)?)
}

/// So many new carrots rain down all over the player's field, to be picked up.
pub fn rain(scene: &Scene, amount: i32) -> Done {
    growing(scene)?.ok_or_else(|| not_now("The player has no open field yet."))?;
    moving(scene, |moving| {
        moving.raining = moving.raining.saturating_add(amount);
        moving.heavy = heavy(moving.raining);
    });
    Ok(())
}

/// So many new carrots burst out around the player, to be picked up.
pub fn burst(scene: &Scene, amount: i32) -> Done {
    growing(scene)?.ok_or_else(|| not_now("The player has no open field yet."))?;
    moving(scene, |moving| moving.bursting = moving.bursting.saturating_add(amount));
    Ok(())
}

// The batches a rain takes, so 20 seconds, unless it's a drizzle or more than the game can take at once
const SHOWER: i32 = 167;
const DRIZZLE: i32 = 3;

/// How many carrots a rain drops at once.
fn heavy(raining: i32) -> i32 {
    (raining / SHOWER).clamp(DRIZZLE, BATCH)
}

// Seconds between batches, and the most carrots in one
const BEAT: f64 = 0.12;
const BATCH: i32 = 250;
// Metres around a spot of the field that a batch comes from
const REACH: f32 = 6.0;
// Tries that find less than a tenth of what they look for, before new carrots make up the rest: a field's last
// few may be anywhere
const TRIES: u32 = 8;

/// The carrots still to move stay where they are, and the rest of a rain or a burst doesn't come.
pub fn stop() {
    MOVING.with_borrow_mut(|moving| (moving.selling, moving.raining, moving.bursting) = (0, 0, 0));
}

/// The next batches, on every frame while there are any, and what the player picked up. One that fails ends them all.
pub fn tick() -> Result<(), String> {
    if MOVING.with_borrow(Moving::idle) {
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
    if scene.blocked()? || now < moving(&scene, |moving| moving.next) {
        return Ok(());
    }
    let new = new_ones(&scene)?;
    let (wanted, falling, bursting) = moving(&scene, |moving| {
        moving.next = now + BEAT;
        moving.picked_up(new);
        let falling = moving.raining.min(moving.heavy);
        moving.raining -= falling;
        let bursting = moving.bursting.min(BATCH);
        moving.bursting -= bursting;
        (moving.selling.min(BATCH), falling, bursting)
    });
    if falling > 0 {
        rain_some(&scene, falling)?;
    }
    if bursting > 0 {
        scatter(&scene, bursting)?;
    }
    if falling > 0 || bursting > 0 {
        let new = new_ones(&scene)?;
        moving(&scene, |moving| moving.came(new));
    }
    if wanted > 0 {
        let sold = sell_some(&scene, wanted)?;
        let short = moving(&scene, |moving| {
            moving.selling -= sold;
            moving.poor = if sold * 10 >= wanted { 0 } else { moving.poor + 1 };
            if moving.poor < TRIES {
                0
            } else {
                std::mem::take(&mut moving.selling)
            }
        });
        if short > 0 {
            sell_new(&scene, short)?;
        }
    }
    Ok(())
}

/// Whether a carrot is new, by the number the game has for each one that grew in a field. The ones out of a bag are too.
fn is_new(number: i32) -> bool {
    number < 0
}

/// How many new carrots there are, lying around or in the air.
fn new_ones(scene: &Scene) -> Result<i32, String> {
    let all = carrots(scene)?;
    let mut count = 0;
    for some in list_items(its!(all, "_items")?.get(all))? {
        for patch in list_items(its!(some, "_chunkList")?.get(some))? {
            if its!(patch, "<LooseCount>k__BackingField")?.get::<i32>(patch) > 0 {
                let numbers: *const Numbers = its!(patch, "PersistentId")?.get(patch);
                count += unsafe { numbers.as_ref() }.map_or(0, Numbers::new_ones);
            }
        }
        for flying in list_items(its!(some, "_interactableCarrots")?.get(some))? {
            count += i32::from(is_new(its!(flying, "PersistentId")?.get(flying)));
        }
        // What's still to come out of a burst, and what an explosion is about to throw
        for burst in list_items(its!(some, "_physicalCarrotBursts")?.get(some))? {
            count += its!(burst, "Amount")?.get::<i32>(burst) - its!(burst, "Spawned")?.get::<i32>(burst);
        }
        let blown: Obj = its!(some, "_pendingExplosionCarrots")?.get(some);
        let (from, to): (i32, i32) =
            (its!(some, "_nextPendingExplosionCarrot")?.get(some), its!(blown, "_size")?.get(blown));
        let items: Obj = its!(blown, "_items")?.get(blown);
        for at in from..to {
            let carrot = unsafe { array_items::<Blown>(items).add(at as usize).read() };
            count += i32::from(is_new(carrot.number));
        }
    }
    Ok(count)
}

/// What Unity's NativeList points at, for the numbers of a patch's carrots.
#[repr(C)]
struct Numbers {
    first: *const i32,
    count: i32,
}

impl Numbers {
    fn new_ones(&self) -> i32 {
        if self.count <= 0 {
            return 0;
        }
        let numbers = unsafe { std::slice::from_raw_parts(self.first, self.count as usize) };
        numbers.iter().map(|number| i32::from(is_new(*number))).sum()
    }
}

/// A carrot that an explosion is about to throw (a PendingExplosionCarrot).
#[repr(C)]
#[derive(Clone, Copy)]
struct Blown {
    place: [f32; 16],
    field: i32,
    number: i32,
    force: usize,
}

/// Takes up to so many carrots into the bag, from one place after another: how many. `each` has what came
/// from a place, right after it did. Around the player first, then where the nearest loose ones lie, in the
/// field or out of it, then somewhere in the field. Planted ones only come out of a field the player may enter.
fn gather(scene: &Scene, count: i32, mut each: impl FnMut(i32, Vec3) -> Result<(), String>) -> Result<i32, String> {
    let feet = player::feet(scene.player)?;
    let here = field::to_take_from(scene, feet)?;
    let inside = here.map_or(Ok(false), |here| field::contains(here, feet))?;
    let mut places = vec![(feet, REACH, inside)];
    places.extend(loose(scene, feet)?.into_iter().take(PATCHES).map(|(patch, reach)| (patch, reach, false)));
    places.extend(here.map_or(Ok(None), |here| field::spot_in(here, feet))?.map(|spot| (spot, REACH, true)));
    let mut left = count;
    for (place, radius, planted) in places {
        if left <= 0 {
            break;
        }
        let came = pull(scene, place, radius, left, planted)?;
        if came > 0 {
            left -= came;
            each(came, place)?;
        }
    }
    Ok(count - left)
}

// The most patches of ground a batch comes from, and how far from the player loose carrots are still theirs to sell
const PATCHES: usize = 6;
const NEAR: f32 = 100.0;

/// The patches of ground with loose carrots on them, the nearest first: the middle of their carrots, and how
/// far from it the last one is. The game keeps them by patches 10 metres wide, and some lie on top of rocks.
fn loose(scene: &Scene, feet: Vec3) -> Result<Vec<(Vec3, f32)>, String> {
    let all = carrots(scene)?;
    let far = |(patch, _): &(Vec3, f32)| patch.sub(feet).flat().sqr_len();
    let mut patches = Vec::new();
    for some in list_items(its!(all, "_items")?.get(all))? {
        for patch in list_items(its!(some, "_chunkList")?.get(some))? {
            if its!(patch, "<LooseCount>k__BackingField")?.get::<i32>(patch) > 0 {
                // A Bounds: its middle, then its half size
                let [middle, half]: [Vec3; 2] = its!(patch, "RenderBounds")?.get(patch);
                patches.push((middle, half.sqr_len().sqrt()));
            }
        }
    }
    patches.retain(|patch| far(patch) < NEAR * NEAR);
    patches.sort_by(|a, b| far(a).total_cmp(&far(b)));
    Ok(patches)
}

/// Sells up to so many carrots: how many.
fn sell_some(scene: &Scene, count: i32) -> Result<i32, String> {
    let Some(point) = selling_point(scene, player::feet(scene.player)?)? else { return Ok(0) };
    let bag = Bag::of(scene)?;
    gather(scene, count, |came, place| {
        let by_field = bag.numbers()?;
        let (count, fields) = bag.take(came)?;
        if count > 0 && !fields.is_null() {
            let counts = unsafe { ints(by_field) };
            counts.copy_from_slice(&tally(unsafe { ints(fields) }, counts.len()));
            sell(point, place.add(UP), count, by_field)?;
        }
        Ok(())
    })
}

/// Sells so many new carrots, all at once: the game shows a sale's first few only.
fn sell_new(scene: &Scene, count: i32) -> Result<(), String> {
    let feet = player::feet(scene.player)?;
    let Some(point) = selling_point(scene, feet)? else { return Ok(()) };
    let by_field = Bag::of(scene)?.numbers()?;
    unsafe { ints(by_field) }.fill(0);
    if let Some(here) = field::with_carrots(scene, feet)? {
        count_for(by_field, field::id(here)?, count);
    }
    sell(point, feet.add(UP), count, by_field)
}

/// Throws so many new carrots out around the player.
pub fn scatter(scene: &Scene, count: i32) -> Result<(), String> {
    let ids = new_ids(scene)?;
    throw_around(scene, count, |share| Ok((share, ids)))
}

/// The field each of a few new carrots counts for: an int[] with as many places as there are fields, which is
/// more than a heap or a burst's way has. Past its end the game goes by where the carrot is.
fn new_ids(scene: &Scene) -> Result<Obj, String> {
    let ids = Bag::of(scene)?.numbers()?;
    let here = growing(scene)?.ok_or("The player has no open field")?;
    unsafe { ints(ids) }.fill(field::id(here)?);
    Ok(ids)
}

// The places of the field that a batch of rain falls at, and the most carrots at one of them
const PLACES: usize = 25;
const HEAP: i32 = 10;
// How high it starts, in metres over a player's head
const SKY: f32 = 12.0;
const HEAD: f32 = 2.2;
// How far a heap scatters, in metres per second, and how fast a loose carrot turns, as an exploding one
// makes them
const SCATTER: f32 = 2.0;
const TURN: f32 = 10.0;

/// Drops so many new carrots all over the field.
fn rain_some(scene: &Scene, count: i32) -> Result<(), String> {
    let here = growing(scene)?.ok_or("The player has no open field")?;
    let carrots = carrots(scene)?;
    let drop = taking!(carrots, "Vector3", "Vector3", "Int32", "Single", "Single", "Single", "Int32[]")?;
    let ids = new_ids(scene)?;
    let heap = (count / PLACES as i32).clamp(1, HEAP);
    let mut spots = field::spots(here, (count / heap) as usize + 1)?;
    if spots.is_empty() {
        spots.push(player::feet(scene.player)?);
    }
    let mut left = count;
    for spot in spots.iter().cycle() {
        if left <= 0 {
            break;
        }
        let head = spot.add(UP.scale(HEAD));
        // In a cave it falls from the roof
        let roof = unity::raycast_solid(head, UP, SKY)?.map(|roof| roof.sub(UP.scale(0.5)));
        drop.call(
            carrots,
            &mut [
                arg(&mut roof.unwrap_or(head.add(UP.scale(SKY)))),
                arg(&mut player::any_way()),
                arg(&mut heap.min(left)),
                arg(&mut { SCATTER }),
                arg(&mut 0f32),
                arg(&mut { TURN }),
                ids,
            ],
        )?;
        left -= heap;
    }
    Ok(())
}

/// Fills the bag from the field, and with new ones for what it doesn't have: `busy` while it's more than half
/// full, so gifts wait for room.
pub fn fill_bag(scene: &Scene) -> Done {
    let bag = Bag::of(scene)?;
    let (count, size) = (bag.count()?, bag.size()?);
    if count * 2 > size {
        return Err(busy("The bag is more than half full."));
    }
    let here = growing(scene)?.ok_or_else(|| not_now("The player has no open field yet."))?;
    let mut room = size - count;
    for _ in 0..TRIES {
        if room <= 0 {
            return Ok(());
        }
        room -= gather(scene, room, |_, _| Ok(()))?;
    }
    Ok(bag.add(room.max(0), field::id(here)?)?)
}

/// The bag bursts, and its carrots land around the player, to be picked up again.
pub fn burst_bag(scene: &Scene) -> Done {
    let bag = Bag::of(scene)?;
    let count = bag.count()?;
    if count <= 0 {
        return Err(busy("The bag is empty."));
    }
    Ok(throw_around(scene, count, |share| bag.take(share))?)
}

// The ways a burst goes, all around the player. Metres per second out and up, and the metres around the
// player the carrots come from: as an exploding carrot throws what a player carried
const WAYS: i32 = 8;
const OUT: f32 = 6.0;
const UPWARD: f32 = 5.0;
const AROUND: f32 = 0.5;

/// Throws so many carrots out around the player. `share` hands over the ones that go one way: how many they
/// are, and an int[] with the id of the field each one counts for.
fn throw_around(
    scene: &Scene,
    count: i32,
    mut share: impl FnMut(i32) -> Result<(i32, Obj), String>,
) -> Result<(), String> {
    let carrots = carrots(scene)?;
    // Found before anything leaves the bag
    let throw =
        taking!(carrots, "Transform", "Vector3", "Int32", "Single", "Single", "Single", "Single", "Single", "Int32[]")?;
    let player = unity::transform(scene.player)?;
    // Seconds it takes: a big bag, longer
    let mut lasts = (count as f32 / 100.0).clamp(0.2, 2.0);
    let turn = unity::range(0.0, TAU);
    let mut left = count;
    for way in 0..WAYS {
        let one = left / (WAYS - way);
        if one == 0 {
            continue;
        }
        let (mut count, fields) = share(one)?;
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
    use super::{heavy, tally, Moving};

    #[test]
    fn whats_pending_falls_with_what_was_picked_up() {
        // 30 were lying around already, from another day
        let mut moving = Moving::default();
        moving.picked_up(30);
        assert!(moving.idle());
        moving.came(130);
        assert_eq!(moving.lying, 100);
        moving.picked_up(90);
        assert_eq!(moving.lying, 60);
        // The bag burst: more are out there, and none of them viewers'
        moving.picked_up(140);
        moving.came(150);
        assert_eq!(moving.lying, 70);
        moving.picked_up(5);
        assert_eq!(moving.lying, 0);
        assert!(moving.idle());
    }

    #[test]
    fn a_rain_lasts_20_seconds_unless_its_a_drizzle_or_too_much() {
        assert_eq!(heavy(20), 3);
        assert_eq!(heavy(1_000), 5);
        assert_eq!(heavy(10_000), 59);
        assert_eq!(heavy(i32::MAX), 250);
    }

    #[test]
    fn carrots_are_counted_for_the_fields_they_grew_in() {
        assert_eq!(tally(&[3, 3, 1, 3], 5), [0, 1, 0, 3, 0]);
        assert_eq!(tally(&[], 3), [0, 0, 0]);
        // A field the game doesn't have counts for none
        assert_eq!(tally(&[-1, 9, 2], 3), [0, 0, 1]);
    }
}
