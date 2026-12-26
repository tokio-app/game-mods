//! What gifts do with the money: from the pile to the shredder and back, into the bag and out of it,
//! and with what it paid.

use super::{timed, Scene};
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{
    arg, array_items, array_len, class, field, method, unbox, unbox_bool, Class, Method, Obj,
};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

/// A bundle taken out of the pile (TakenItem): where it was, its kind of bill and how many it holds.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Taken {
    position: Vec3,
    tier: i32,
    bills: i64,
    rotation: Quat,
    visual: i32,
    scale: f32,
}

/// How many bills of each kind (NoteTally).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tally([i64; 6]);

impl Tally {
    fn total(&self) -> i64 {
        self.0.iter().sum()
    }
}

/// Bills on their way out of the pile, a batch at a time: a big gift streams.
#[derive(Clone, Copy, Default)]
struct Delivery {
    // The pile they're from, compared only: another vault has another
    vault: usize,
    left: i64,
    batch: i64,
    next: f64,
    // Tries in a row that found nothing to take
    dry: u32,
}

// Batches in a delivery, the most bills in one, and the seconds between two
const BATCHES: i64 = 12;
const MOST: i64 = 2_000_000;
const EVERY: f64 = 0.1;
// An empty level's floor opens by itself in a while: a delivery tries again every second until then
const WAIT: f64 = 1.0;
const TRIES: u32 = 30;

impl Delivery {
    fn add(&mut self, vault: usize, bills: i64) {
        if self.vault != vault {
            *self = Delivery { vault, ..Delivery::default() };
        }
        self.left += bills;
        self.batch = self.batch.max((self.left - 1) / BATCHES + 1).min(MOST);
    }

    fn arrived(&mut self, bills: i64, now: f64) {
        self.left -= bills;
        self.dry = if bills > 0 { 0 } else { self.dry + 1 };
        self.next = now + if bills > 0 { EVERY } else { WAIT };
        if self.left <= 0 || self.dry >= TRIES {
            *self = Delivery::default();
        }
    }
}

/// Bills on their way back into the pile.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Back {
    vault: usize,
    bills: i64,
    // How many land at a time, and how far around the place
    wave: i64,
    around: f32,
    at: Vec3,
    lands: f64,
}

// Waves in a return, the fewest bills in one, and the seconds between two
const WAVES: i64 = 25;
const SMALL_WAVE: i64 = 200;
const LAND_EVERY: f64 = 0.2;

thread_local! {
    static TO_SHREDDER: RefCell<Delivery> = RefCell::default();
    static BACK: RefCell<Vec<Back>> = const { RefCell::new(Vec::new()) };
    static RAIN: RefCell<Rain> = RefCell::default();
}

/// The bills still to move stay where they are, and the rest of a rain doesn't come: the pile counts them as they land.
pub fn stop() {
    TO_SHREDDER.take();
    BACK.take();
    RAIN.take();
}

/// From the pile to the shredder, which pays the player for them.
pub fn to_shredder(scene: &Scene, bills: i32) -> Done {
    host(scene)?;
    if remaining(scene)? <= 0 {
        return Err(not_now("No money is left in the vault."));
    }
    let vault = scene.pile()? as usize;
    TO_SHREDDER.with_borrow_mut(|coming| coming.add(vault, i64::from(bills)));
    Ok(())
}

/// Out of the shredder and back into the pile, where the player looks.
pub fn back_to_pile(scene: &Scene, bills: i32) -> Done {
    host(scene)?;
    let vault = scene.pile()? as usize;
    let bills = i64::from(bills).min(room(vault)?);
    if bills <= 0 {
        return Err(not_now("The vault is full."));
    }
    let at = aim(scene)?;
    let lands = f64::from(unity::time()? + throw(scene, bills, at)?);
    let wave = (bills / WAVES).max(SMALL_WAVE);
    BACK.with_borrow_mut(|back| back.push(Back { vault, bills, wave, around: spread(bills), at, lands }));
    Ok(())
}

/// How many bills the vault still takes: what was taken out of it, less what's on its way back.
fn room(vault: usize) -> Result<i64, String> {
    let out: i64 = unbox(method!("Game.Stream", "StreamSystem", "Room", 0)?.call(null_mut(), &mut [])?)?;
    Ok(out - BACK.with_borrow(|back| back.iter().filter(|b| b.vault == vault).map(|b| b.bills).sum::<i64>()))
}

/// Only the host's game holds the pile: a guest's is a picture of it.
fn host(scene: &Scene) -> Done {
    if !scene.hosts()? {
        return Err(not_now("Only the host's game can move the money."));
    }
    Ok(())
}

fn remaining(scene: &Scene) -> Result<i64, String> {
    unbox(method!("Game.World.Pile", "MoneyPile", "get_BillsRemaining", 0)?.call(scene.pile()?, &mut [])?)
}

/// What's on its way, a step further.
pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let due = TO_SHREDDER.with_borrow(|c| c.left > 0 && now >= c.next);
    let landing = BACK.with_borrow(|back| back.iter().any(|b| now >= b.lands));
    let raining = RAIN.with_borrow(|rain| !rain.over(now));
    if !due && !landing && !raining {
        return Ok(());
    }
    let scene = Scene::find()?;
    let vault = match &scene {
        Some(scene) => scene.pile()? as usize,
        None => 0,
    };
    // Bills on their way in a vault that's gone never left it
    TO_SHREDDER.with_borrow_mut(|c| {
        if c.vault != vault {
            *c = Delivery::default();
        }
    });
    BACK.with_borrow_mut(|back| back.retain(|b| b.vault == vault));
    let raining = raining && RAIN.with_borrow(|rain| rain.vault == vault);
    if !raining {
        RAIN.take();
    }
    let Some(scene) = scene else { return Ok(()) };
    if scene.blocked()? {
        return Ok(());
    }
    if due {
        let batch = TO_SHREDDER.with_borrow(|c| c.left.min(c.batch));
        let (shredded, done) = shred(&scene, batch);
        TO_SHREDDER.with_borrow_mut(|c| c.arrived(shredded, now));
        done?;
    }
    if landing {
        land(&scene, now)?;
    }
    if raining {
        pour(&scene, now)?;
    }
    Ok(())
}

/// A batch into the shredder at once, as the game's own help from viewers. How many went in, whatever
/// failed after.
fn shred(scene: &Scene, bills: i64) -> (i64, Result<(), String>) {
    let mut shredded = 0;
    let done = (|| {
        let shred_now = method!("Game.Machines", "DepositService", "ShredNow", 3)?;
        let (mut tally, samples) = take(scene, aim(scene)?, bills)?;
        if tally.total() == 0 {
            return Ok(());
        }
        let mut mouth = intake(scene)?;
        let mut source = REWARD;
        shred_now.call(scene.deposits()?, &mut [arg(&mut tally), arg(&mut mouth), arg(&mut source)])?;
        shredded = tally.total();
        fly(scene, &samples, mouth)
    })();
    (shredded, done)
}

// IncomeSource: what the run's awards count it as
const REWARD: i32 = 9;
// FlightTag: only to see
const VISUAL: i32 = 6;

fn intake(scene: &Scene) -> Result<Vec3, String> {
    unbox(method!("Game.Machines", "DepositService", "get_ShredderIntake", 0)?.call(scene.deposits()?, &mut [])?)
}

// How far from a place bills are taken, in metres, wider each time there aren't enough. One place has some
// 40 million at most, so a big gift goes on at others. And how many of the bundles fly to be seen
const NEAR: f32 = 1.2;
const WIDER: f32 = 1.7;
const FAR: f32 = 12.0;
const DIGS: u32 = 12;
const SHOWN: usize = 6;

/// Takes bills out of the pile, nearest to a place first, with a few of the bundles they were in.
fn take(scene: &Scene, mut at: Vec3, bills: i64) -> Result<(Tally, Vec<Taken>), String> {
    let take = method!("Game.World.Pile", "MoneyPile", "Take", 4)?;
    let (pile, list) = (scene.pile()?, new_list(take)?);
    let (mut tally, mut samples) = (Tally::default(), Vec::new());
    for _ in 0..DIGS {
        let mut radius = NEAR;
        while tally.total() < bills && radius < FAR {
            let mut left = bills - tally.total();
            take.call(pile, &mut [arg(&mut at), arg(&mut radius), arg(&mut left), list])?;
            for bundle in empty::<Taken>(list)? {
                tally.0[bundle.tier.clamp(0, 5) as usize] += bundle.bills;
                samples.push(bundle);
            }
            radius *= WIDER;
        }
        if tally.total() >= bills {
            break;
        }
        at = spot(scene, 4.0, 60.0)?;
    }
    samples.truncate(SHOWN);
    Ok((tally, samples))
}

/// A new list for a method that fills one, its fourth parameter.
fn new_list(method: Method) -> Result<Obj, String> {
    let class = method.param_class(3);
    let list = class.new_object();
    class.method(".ctor", 0, &[])?.call(list, &mut [])?;
    Ok(list)
}

/// A managed list's structs, copied out of it.
fn empty<T: Copy>(list: Obj) -> Result<Vec<T>, String> {
    let class = Class::of(list);
    let items: Obj = class.field("_items")?.get(list);
    let size = (class.field("_size")?.get::<i32>(list) as usize).min(array_len(items));
    let copy = unsafe { std::slice::from_raw_parts(array_items::<T>(items), size) }.to_vec();
    class.method("Clear", 0, &[])?.call(list, &mut [])?;
    Ok(copy)
}

fn fly(scene: &Scene, bundles: &[Taken], to: Vec3) -> Result<(), String> {
    for bundle in bundles {
        launch(scene, bundle.position, to, bundle.tier)?;
    }
    Ok(())
}

/// A bundle's flight, in seconds.
fn flight(from: Vec3, to: Vec3) -> f32 {
    (to.sub(from).sqr_len().sqrt() / 22.0).clamp(0.4, 1.6)
}

fn launch(scene: &Scene, mut from: Vec3, mut to: Vec3, mut tier: i32) -> Result<(), String> {
    let (mut seconds, mut arc, mut tag) = (flight(from, to), 3f32, VISUAL);
    // To a place, not to something that moves
    let mut args =
        [arg(&mut from), null_mut(), arg(&mut to), arg(&mut tier), arg(&mut seconds), arg(&mut arc), arg(&mut tag)];
    method!("Game.Tools", "ToolService", "LaunchArc", 7)?.call(scene.tools()?, &mut args)?;
    Ok(())
}

/// Money coming down on the pile.
#[derive(Clone, Copy, Default)]
struct Rain {
    vault: usize,
    // When it ends, and the bills still to come down
    until: f64,
    left: i64,
    // The last frame it poured on, and when the next bills land
    last: f64,
    lands: f64,
    // The part of a bundle still to pour
    owed: f32,
}

// How far around its middle it falls, how high over the money under the vault's ceiling, the bundles a
// second, and those left for the player's own hands out of the 220 the game can show
const RAIN_AROUND: f32 = 10.0;
const RAIN_HIGH: f32 = 12.0;
const CEILING: f32 = 15.5;
const POUR: f64 = 170.0;
const SPARE: i32 = 40;
// How long a bundle falls
const FALL: f64 = 1.0;

/// The more money the longer it rains, in seconds.
fn lasts(bills: i64) -> f64 {
    ((bills.max(1) as f64).log10() * 2.5).clamp(4.0, 20.0)
}

/// Bills come down from the ceiling and stay in the pile, as many as fit.
pub fn rain(scene: &Scene, bills: i32) -> Done {
    host(scene)?;
    let (vault, now, bills) = (scene.pile()? as usize, f64::from(unity::time()?), i64::from(bills));
    RAIN.with_borrow_mut(|rain| {
        if rain.vault != vault || rain.until <= now {
            *rain = Rain { vault, until: now, last: now, lands: now + FALL, ..Rain::default() };
        }
        rain.until += lasts(bills);
        rain.left += bills;
    });
    Ok(())
}

/// The rain on this frame. It falls on the pile nearest to where the player looks, never on the platform.
fn pour(scene: &Scene, now: f64) -> Result<(), String> {
    let camera: Obj = field!("Game.Player", "PlayerController", "playerCamera")?.get(scene.player);
    let ahead = unity::forward(unity::transform(camera)?)?.flat();
    let middle = inside(scene.feet()?.add(ahead.scale(RAIN_AROUND * 0.6)), RAIN_AROUND)?;
    let pool: Obj = field!("Game.Tools", "ToolService", "pool")?.get(scene.tools()?);
    let free: i32 = unbox(method!("Game.Tools", "FlyingItemPool", "get_FreeCount", 0)?.call(pool, &mut [])?)?;
    let (count, landing) = RAIN.with_borrow_mut(|rain| rain.step(now, free - SPARE));
    for _ in 0..count {
        let (x, z) = unity::inside_unit_circle();
        let mut from = on_top(scene, middle.add(Vec3::new(x, 0.0, z).scale(RAIN_AROUND)))?;
        // Not all in one sheet
        from.y = (from.y + RAIN_HIGH).min(CEILING) - unity::range(0.0, 2.5);
        let (x, z) = unity::inside_unit_circle();
        let speed = Vec3::new(x, -1.0, z);
        toss(scene, from, speed)?;
    }
    if landing > 0 {
        put(scene, middle, RAIN_AROUND, landing.min(room(scene.pile()? as usize)?))?;
    }
    Ok(())
}

/// Throws a bundle that falls as anything does, only to see. None when the game shows as many as it can.
fn toss(scene: &Scene, mut from: Vec3, mut speed: Vec3) -> Result<(), String> {
    let pool: Obj = field!("Game.Tools", "ToolService", "pool")?.get(scene.tools()?);
    let (mut tier, mut tag, mut look) = ((unity::random() * 4.0) as i32, VISUAL, -1);
    method!("Game.Tools", "FlyingItemPool", "LaunchBallistic", 5)?
        .call(pool, &mut [arg(&mut from), arg(&mut speed), arg(&mut tier), arg(&mut tag), arg(&mut look)])?;
    Ok(())
}

impl Rain {
    /// The bundles to pour on this frame and the bills that land.
    fn step(&mut self, now: f64, free: i32) -> (i32, i64) {
        let dt = (now - self.last).clamp(0.0, 0.25);
        self.last = now;
        let mut count = 0;
        if now < self.until {
            self.owed += (POUR * dt) as f32;
            count = (self.owed as i32).min(free).max(0);
            self.owed = (self.owed - count as f32).min(1.0);
        }
        if now < self.lands {
            return (count, 0);
        }
        self.lands = now + LAND_EVERY;
        // What's left in equal parts, the last with the last bundle to land
        let waves = ((self.until + FALL - now) / LAND_EVERY).ceil().max(1.0) as i64;
        let landing = (self.left / waves).max(self.left.min(1));
        self.left -= landing;
        (count, landing)
    }

    fn over(&self, now: f64) -> bool {
        now >= self.until && self.left <= 0
    }
}

/// Has the shredder throw a few bundles back out, and says how long they fly.
fn throw(scene: &Scene, bills: i64, at: Vec3) -> Result<f32, String> {
    let mouth = intake(scene)?;
    for _ in 0..bills.min(18) {
        let (x, z) = unity::inside_unit_circle();
        let tier = (unity::random() * 3.0) as i32;
        launch(scene, mouth, at.add(Vec3::new(x, 0.0, z).scale(1.5)), tier)?;
    }
    Ok(flight(mouth, at))
}

/// The bills that came down are in the pile, a wave of each return.
fn land(scene: &Scene, now: f64) -> Result<(), String> {
    let landing = BACK.with_borrow_mut(|back| {
        let mut landing = Vec::new();
        for b in back.iter_mut().filter(|b| now >= b.lands) {
            let bills = b.wave.min(b.bills);
            landing.push((b.at, b.around, bills));
            b.bills -= bills;
            b.lands = now + LAND_EVERY;
        }
        back.retain(|b| b.bills > 0);
        landing
    });
    for (at, around, bills) in landing {
        put(scene, at, around, bills)?;
    }
    Ok(())
}

/// Bills into the pile, in a few places up to `around` metres from one.
fn put(scene: &Scene, at: Vec3, around: f32, bills: i64) -> Result<(), String> {
    let (put, pile, mut left) = (method!("Game.Stream", "StreamActions", "Put", 3)?, scene.pile()?, bills);
    for place in 0..PLACES {
        let mut some = left / (PLACES - place);
        left -= some;
        if some > 0 {
            let (x, z) = unity::inside_unit_circle();
            let mut at = inside(at.add(Vec3::new(x, 0.0, z).scale(around)), WALLS)?;
            put.call(null_mut(), &mut [pile, arg(&mut at), arg(&mut some)])?;
        }
    }
    Ok(())
}

// A wave lands in so many places, and the more a return brings the wider
const PLACES: i64 = 4;

fn spread(bills: i64) -> f32 {
    ((bills as f32).cbrt() * 0.08).clamp(0.6, 30.0)
}

// How far from the vault's walls bills land at least
const WALLS: f32 = 1.5;

/// The nearest place over the money, so far from the vault's walls and its platform.
fn inside(mut at: Vec3, mut margin: f32) -> Result<Vec3, String> {
    let inside = method!("Game.Stream", "StreamActions", "InVault", 2)?;
    unbox(inside.call(null_mut(), &mut [arg(&mut at), arg(&mut margin)])?)
}

// How far the player's look reaches
const LOOK: f32 = 14.0;

/// A place of the pile by its hit (PileHit); the rest of it isn't read.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Hit {
    point: Vec3,
    rest: [u32; 7],
}

/// Where the player looks on the pile, or somewhere on it when they look away.
fn aim(scene: &Scene) -> Result<Vec3, String> {
    let (mut reach, mut hit) = (LOOK, Hit::default());
    let found = method!("Game.Tools", "ToolService", "AimPile", 2)?
        .call(scene.tools()?, &mut [arg(&mut reach), arg(&mut hit)])?;
    if unbox_bool(found)? {
        return Ok(hit.point);
    }
    spot(scene, 2.0, 12.0)
}

/// A place on the pile, `near` to `far` metres from the player: the game's own, for its viewers' effects.
pub fn spot(scene: &Scene, mut near: f32, mut far: f32) -> Result<Vec3, String> {
    let spot = method!("Game.Stream", "StreamActions", "SpotAwayFromPlayer", 2)?;
    on_top(scene, unbox(spot.call(scene.viewers()?, &mut [arg(&mut near), arg(&mut far)])?)?)
}

/// The top of the money at a place.
fn on_top(scene: &Scene, mut at: Vec3) -> Result<Vec3, String> {
    let top = method!("Game.World.Pile", "MoneyPile", "SurfaceHeight", 2)?;
    at.y = unbox(top.call(scene.pile()?, &mut [arg(&mut { at.x }), arg(&mut { at.z })])?)?;
    Ok(at)
}

fn number(scene: &Scene, get: Result<Method, String>) -> Result<i64, String> {
    unbox(get?.call(scene.tools()?, &mut [])?)
}

/// From the pile into the bag, until it's full. A gift isn't spent on the last few bills of room: it waits
/// for a bag at least half empty.
pub fn fill_bag(scene: &Scene) -> Done {
    host(scene)?;
    let room = number(scene, method!("Game.Tools", "ToolService", "get_BagFree", 0))?;
    let holds = number(scene, method!("Game.Tools", "ToolService", "get_BagCapacity", 0))?;
    if room < (holds + 1) / 2 {
        return Err(busy("The bag is more than half full."));
    }
    let collect = method!("Game.Tools", "ToolService", "Collect", 6)?;
    let (mut at, mut radius, mut left) = (aim(scene)?, NEAR, room);
    while left > 0 && radius < FAR {
        let (mut tool, mut into_bag) = (BUCKET, true);
        let args = &mut [
            arg(&mut at),
            arg(&mut radius),
            arg(&mut left),
            arg(&mut tool),
            arg(&mut into_bag),
            arg(&mut { radius }),
        ];
        let got: i64 = unbox(collect.call(scene.tools()?, args)?)?;
        left -= got;
        radius *= WIDER;
    }
    if left == room {
        return Err(not_now("No money is left in the vault."));
    }
    Ok(())
}

// ToolId
const BUCKET: i32 = 1;

// How far a burst bag's money goes, and the seconds the tools jam, so it isn't all back in at once
const BURST: f32 = 9.0;
const STUNNED: i32 = 2;

/// The bag bursts: what it held flies out and is in the pile around the player.
pub fn spill_bag(scene: &Scene) -> Done {
    host(scene)?;
    let mut tally = Tally::default();
    let emptied = method!("Game.Tools", "ToolService", "EmptyBag", 1)?.call(scene.tools()?, &mut [arg(&mut tally)])?;
    if !unbox_bool(emptied)? || tally.total() == 0 {
        return Err(busy("The bag is empty."));
    }
    put(scene, scene.feet()?, BURST, tally.total())?;
    timed::start(scene, "tool_jam", STUNNED)?;
    Ok(burst(scene)?)
}

// The bundles that burst out of the player, and how fast, in metres per second
const PIECES: i32 = 60;
const OUT: f32 = 7.0;

/// Bundles burst out of the player, only to see.
fn burst(scene: &Scene) -> Result<(), String> {
    let from = scene.feet()?.add(UP.scale(1.2));
    for _ in 0..PIECES {
        let (x, z) = unity::inside_unit_circle();
        toss(scene, from, Vec3::new(x * OUT, unity::range(4.0, 9.0), z * OUT))?;
    }
    Ok(())
}

fn dollars(scene: &Scene) -> Result<f64, String> {
    unbox(method!("Game.Progression", "EconomyService", "get_Dollars", 0)?.call(scene.economy()?, &mut [])?)
}

/// So many percent of the player's dollars more.
pub fn cash(scene: &Scene, percent: i32) -> Done {
    let mut more = (dollars(scene)? * f64::from(percent) / 100.0).max(1.0);
    let mut source = REWARD;
    method!("Game.Progression", "EconomyService", "Add", 2)?
        .call(scene.economy()?, &mut [arg(&mut more), arg(&mut source)])?;
    Ok(())
}

/// So many percent of the player's dollars gone.
pub fn robbery(scene: &Scene, percent: i32) -> Done {
    let mut less = dollars(scene)? * f64::from(percent.min(100)) / 100.0;
    if less < 0.01 {
        return Err(not_now("The player has no money."));
    }
    let spend = method!("Game.Progression", "EconomyService", "TrySpend", 1)?;
    if !unbox_bool(spend.call(scene.economy()?, &mut [arg(&mut less)])?)? {
        return Err(busy("The money can't be taken now."));
    }
    Ok(burst(scene)?)
}

/// Proficiency points, or levels, which bring them.
pub fn progress(scene: &Scene, levels: bool, mut count: i32) -> Done {
    let give = if levels {
        method!("Game.Progression", "DevCheats", "AddLevels", 1)
    } else {
        method!("Game.Progression", "DevCheats", "AddPoints", 1)
    };
    give?.call(scene.service(class!("Game.Core", "IDevCheats")?)?, &mut [arg(&mut count)])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_ends_with_every_bill_moved() {
        for (bills, batches) in [(1, 1), (7, 7), (12, 12), (13, 7), (BATCHES * MOST, BATCHES), (100_000_000, 50)] {
            let mut coming = Delivery::default();
            coming.add(1, bills);
            let mut taken = 0;
            while coming.left > 0 {
                coming.arrived(coming.left.min(coming.batch), 0.0);
                taken += 1;
            }
            assert_eq!(taken, batches, "{bills}");
        }
    }

    #[test]
    fn gifts_add_up_and_another_vault_starts_over() {
        let mut coming = Delivery::default();
        coming.add(1, 100);
        coming.add(1, i64::from(i32::MAX));
        assert_eq!((coming.left, coming.batch), (i64::from(i32::MAX) + 100, MOST));
        coming.add(2, 30);
        assert_eq!((coming.vault, coming.left, coming.batch), (2, 30, 3));
    }

    #[test]
    fn a_delivery_waits_for_the_next_floor_but_not_forever() {
        let mut coming = Delivery::default();
        coming.add(1, 100);
        for _ in 1..TRIES {
            coming.arrived(0, 5.0);
        }
        assert_eq!((coming.left, coming.next), (100, 5.0 + WAIT));
        // The floor opened
        coming.arrived(10, 9.0);
        assert_eq!((coming.left, coming.next, coming.dry), (90, 9.0 + EVERY, 0));
        for _ in 0..TRIES {
            coming.arrived(0, 9.0);
        }
        assert_eq!(coming.left, 0);
    }

    #[test]
    fn a_wave_lands_whole_in_its_places() {
        for bills in [1, 3, 4, 201, 99_999] {
            let mut left = bills;
            for place in 0..PLACES {
                left -= left / (PLACES - place);
            }
            assert_eq!(left, 0, "{bills}");
        }
        assert!(spread(200) < spread(1_000_000) && spread(i64::from(i32::MAX)) <= 30.0);
    }

    #[test]
    fn every_bill_of_a_rain_lands_and_it_ends() {
        for bills in [1, 40, 1_000, 100_000_000] {
            let mut rain = Rain { until: lasts(bills), lands: FALL, left: bills, ..Rain::default() };
            let (mut now, mut landed, mut poured) = (0.0, 0, 0);
            while !rain.over(now) {
                now += 1.0 / 60.0;
                assert!(now < 30.0, "{bills} never over");
                let (count, landing) = rain.step(now, 100);
                landed += landing;
                poured += count;
            }
            assert_eq!(landed, bills);
            // The last lands with the last bundle, not long after
            assert!(now <= lasts(bills) + FALL + 0.5 && poured > 100, "{now} s, {poured}");
        }
        assert!(lasts(1_000) < lasts(1_000_000) && lasts(i64::MAX) == 20.0);
    }

    #[test]
    fn the_games_structs_have_its_layout() {
        assert_eq!((size_of::<Taken>(), size_of::<Tally>(), size_of::<Hit>()), (48, 48, 40));
    }
}
