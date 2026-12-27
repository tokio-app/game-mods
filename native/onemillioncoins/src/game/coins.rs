//! What gifts do with the coins: from the pile to the bank or into the bag, out of the bag or the bank
//! onto the floor, and out of the bank back into the pile.

use super::pile::{self, Pose};
use super::player::{feet, keep_on_top, spot};
use super::Scene;
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::thread::LocalKey;
use tokio_mod_core::notice::{self, Left};
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{
    arg, array_get, array_items, array_len, class, field, method, string, unbox, unbox_bool, Class, Field, Method, Obj,
};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

/// Coins on their way out of the pile, a batch at a time.
#[derive(Clone, Copy, Default)]
struct Delivery {
    // The GameProgressManager they're for, compared only: another vault has another
    vault: usize,
    left: i32,
    batch: i32,
    next: f64,
}

// Batches in a delivery, the most coins in one and the seconds between two: a big gift takes longer, and
// its coins stream out
const BATCHES: i32 = 12;
const MOST: i32 = 500;
const EVERY: f64 = 0.1;

impl Delivery {
    fn add(&mut self, vault: usize, coins: i32) {
        if self.vault != vault {
            *self = Delivery { vault, ..Delivery::default() };
        }
        self.left = self.left.saturating_add(coins);
        self.batch = self.batch.max((self.left - 1) / BATCHES + 1).min(MOST);
    }

    /// How many are still coming to a vault.
    fn coming(&self, vault: usize) -> i32 {
        if self.vault == vault {
            self.left
        } else {
            0
        }
    }

    fn arrived(&mut self, coins: i32) {
        self.left -= coins;
        if self.left <= 0 {
            *self = Delivery::default();
        }
    }
}

/// Coins on their way from the bank back into the pile.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Back {
    vault: usize,
    coins: i32,
    at: Vec3,
    lands: f64,
}

thread_local! {
    static TO_BANK: RefCell<Delivery> = RefCell::default();
    static TO_BAG: RefCell<Delivery> = RefCell::default();
    static BACK: RefCell<Vec<Back>> = const { RefCell::new(Vec::new()) };
    // Until when the coins that landed may still slide over the player, in game time, and whether they
    // were many
    static SLIDING: Cell<(f64, bool)> = const { Cell::new((0.0, false)) };
}

fn number(scene: &Scene, get: Result<Method, String>) -> Result<i32, String> {
    unbox(get?.call(scene.progress, &mut [])?)
}

fn unclaimed(scene: &Scene) -> Result<i32, String> {
    number(scene, method!("GoldDigger", "GameProgressManager", "get_UnclaimedWorldCoins", 0))
}

fn money() -> Result<Field, String> {
    field!("GoldDigger", "GameProgressManager", "<Money>k__BackingField")
}

/// From the pile to the deposit machine.
pub fn to_bank(scene: &Scene, coins: i32) -> Done {
    if unclaimed(scene)? <= 0 {
        return Err(not_now("No coins are left in the pile."));
    }
    TO_BANK.with_borrow_mut(|coming| coming.add(scene.progress as usize, coins));
    notice::taken("coins", coins.into());
    Ok(())
}

/// How many coins are still on their way to the bank, and out of it.
pub fn running() -> [(&'static str, Left); 2] {
    let back = BACK.with_borrow(|back| back.iter().map(|b| i64::from(b.coins)).sum());
    let bank = TO_BANK.with_borrow(|coming| i64::from(coming.left));
    [("coins", Left::Count(bank)), ("coins_back", Left::Count(back))]
}

/// From the pile into the bag, until it's full. A gift isn't spent on the last few coins of room: it
/// waits for a bag at least half empty.
pub fn fill_bag(scene: &Scene) -> Done {
    if unclaimed(scene)? <= 0 {
        return Err(not_now("No coins are left in the pile."));
    }
    let coming = TO_BAG.with_borrow(|c| c.coming(scene.progress as usize));
    let room = number(scene, method!("GoldDigger", "GameProgressManager", "get_AvailableCarrySpace", 0))? - coming;
    let holds = number(scene, method!("GoldDigger", "GameProgressManager", "get_CarryCapacity", 0))?;
    if room < unclaimed(scene)?.min((holds + 1) / 2) {
        return Err(busy("The bag is more than half full."));
    }
    TO_BAG.with_borrow_mut(|coming| coming.add(scene.progress as usize, room));
    Ok(())
}

/// What's on its way, a step further.
pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let due = |coming: &'static LocalKey<RefCell<Delivery>>| coming.with_borrow(|c| c.left > 0 && now >= c.next);
    let landing = BACK.with_borrow(|back| back.iter().any(|b| now >= b.lands));
    let (until, big) = SLIDING.get();
    let sliding = now < until;
    if !due(&TO_BANK) && !due(&TO_BAG) && !landing && !sliding {
        return Ok(());
    }
    let scene = Scene::find()?;
    let vault = scene.as_ref().map_or(0, |scene| scene.progress as usize);
    // Coins on their way in a vault that's gone never left it
    for coming in [&TO_BANK, &TO_BAG] {
        coming.with_borrow_mut(|c| {
            if c.vault != vault {
                *c = Delivery::default();
            }
        });
    }
    BACK.with_borrow_mut(|back| back.retain(|b| b.vault == vault));
    let Some(scene) = scene else {
        SLIDING.take();
        return Ok(());
    };
    if scene.blocked()? {
        // Coins slide on behind the skill tree
        if sliding {
            SLIDING.set((now + SLIDE, big));
        }
        return Ok(());
    }
    if due(&TO_BANK) {
        step(&TO_BANK, now, |coins| bank(&scene, coins))?;
    }
    if due(&TO_BAG) {
        step(&TO_BAG, now, |coins| bag(&scene, coins))?;
    }
    if landing {
        land(&scene, now)?;
    }
    if sliding {
        keep_on_top(&scene, big)?;
    }
    Ok(())
}

/// The coins still to move stay where they are: the books count them as they arrive.
pub fn stop() {
    TO_BANK.take();
    TO_BAG.take();
    BACK.take();
}

/// Moves a delivery's next batch. One that has nothing left to move or nowhere to put it is over.
fn step(
    coming: &'static LocalKey<RefCell<Delivery>>,
    now: f64,
    move_batch: impl FnOnce(i32) -> (i32, Result<(), String>),
) -> Result<(), String> {
    let batch = coming.with_borrow_mut(|c| {
        c.next = now + EVERY;
        c.left.min(c.batch)
    });
    let (moved, done) = move_batch(batch);
    if moved > 0 {
        coming.with_borrow_mut(|c| c.arrived(moved));
    } else {
        coming.take();
    }
    done
}

/// Into the bank, as the game's own gold rush does it. How many went in, whatever failed after.
fn bank(scene: &Scene, coins: i32) -> (i32, Result<(), String>) {
    let mut banked = 0;
    let done = (|| {
        let put = method!("GoldDigger", "GameProgressManager", "BankWorldCoins", 1)?;
        // Never more than the bank takes: a coin out of the pile and in no book would break the save
        let taken = pile::take(scene, coins.min(unclaimed(scene)?));
        if taken.coins > 0 {
            banked = unbox(put.call(scene.progress, &mut [arg(&mut { taken.coins })])?)?;
        }
        taken.done?;
        let machine = machine(scene)?;
        fly(scene, &taken.from, unity::transform(machine)?, MAGNET)?;
        moved(machine, banked)?;
        let mut speed = 1f32;
        method!("GoldDigger", "GameAudio", "PlayDeposit", 1)?.call(scene.audio()?, &mut [arg(&mut speed)])?;
        Ok(())
    })();
    (banked, done)
}

/// Into the bag, as the game's own tools do it: room for them first, then the coins.
fn bag(scene: &Scene, coins: i32) -> (i32, Result<(), String>) {
    let mut bagged = 0;
    let done = (|| {
        let reserve = method!("GoldDigger", "GameProgressManager", "ReserveCarrySpace", 1)?;
        let commit = method!("GoldDigger", "GameProgressManager", "CommitCarryReservation", 2)?;
        let mut reserved: i32 = unbox(reserve.call(scene.progress, &mut [arg(&mut { coins })])?)?;
        if reserved == 0 {
            return Ok(());
        }
        let taken = pile::take(scene, reserved);
        bagged = unbox(commit.call(scene.progress, &mut [arg(&mut reserved), arg(&mut { taken.coins })])?)?;
        taken.done?;
        fly(scene, &taken.from, unity::transform(scene.camera)?, SHOVEL)?;
        method!("GoldDigger", "GoldDiggerHUD", "ShowPickup", 1)?.call(scene.hud, &mut [arg(&mut { bagged })])?;
        method!("GoldDigger", "GameAudio", "PlayCollection", 2)?
            .call(scene.audio()?, &mut [arg(&mut { bagged }), arg(&mut { SHOVEL })])?;
        Ok(())
    })();
    (bagged, done)
}

/// The nearest deposit machine that works.
fn machine(scene: &Scene) -> Result<Obj, String> {
    let me = unity::position(unity::transform(scene.movement)?)?;
    let mut nearest: Option<(f32, Obj)> = None;
    for machine in machines(scene)? {
        let on = method!("UnityEngine", "Behaviour", "get_isActiveAndEnabled", 0)?.call(machine, &mut [])?;
        let away = unity::position(unity::transform(machine)?)?.sub(me).sqr_len();
        if unbox_bool(on)? && nearest.is_none_or(|(nearest, _)| away < nearest) {
            nearest = Some((away, machine));
        }
    }
    nearest.map(|(_, machine)| machine).ok_or_else(|| "The vault has no deposit machine".into())
}

fn machines(scene: &Scene) -> Result<Vec<Obj>, String> {
    let all = scene.machines()?;
    Ok((0..array_len(all)).map(|i| array_get(all, i)).filter(|machine| unity::alive(*machine)).collect())
}

/// Has a machine show coins going through it (its CoinsTransferred event).
fn moved(machine: Obj, coins: i32) -> Result<(), String> {
    let shows: Obj = field!("GoldDigger", "DepositMachine", "CoinsTransferred")?.get(machine);
    if !shows.is_null() {
        Class::of(shows).method("Invoke", 1, &[])?.call(shows, &mut [arg(&mut { coins })])?;
    }
    Ok(())
}

// The tools the coins fly as (ToolId). A shovel's go straight to the player, a magnet's spiral in, and a
// rake's go in an arc
const SHOVEL: i32 = 1;
const MAGNET: i32 = 2;
const RAKE: i32 = 24;

/// A coin's flight, in seconds, as the wall chutes time theirs.
fn flight(from: Vec3, to: Vec3) -> f32 {
    (to.sub(from).sqr_len().sqrt() / 18.0).clamp(0.45, 1.2)
}

fn fly(scene: &Scene, from: &[Pose], to: Obj, tool: i32) -> Result<(), String> {
    let there = unity::position(to)?;
    for pose in from {
        fly_one(scene, pose.position, pose.rotation, to, tool, flight(pose.position, there))?;
    }
    Ok(())
}

fn fly_one(
    scene: &Scene,
    mut from: Vec3,
    mut turned: Quat,
    to: Obj,
    mut tool: i32,
    mut seconds: f32,
) -> Result<(), String> {
    let mut exact = tool != SHOVEL;
    // No callback, and neither of its two optional points
    let mut args = [
        arg(&mut from),
        arg(&mut turned),
        to,
        arg(&mut tool),
        arg(&mut seconds),
        null_mut(),
        arg(&mut exact),
        null_mut(),
        null_mut(),
    ];
    method!("GoldDigger", "CosmeticCoinPool", "FlyCoin", 9)?.call(scene.flying()?, &mut args)?;
    Ok(())
}

/// `not_now` once the last coin is out: it waits for all the others in the bank.
fn before_the_last(scene: &Scene) -> Done {
    let stage = field!("GoldDigger", "GameProgressManager", "<FinalCoinStage>k__BackingField")?;
    if stage.get::<i32>(scene.progress) != 0 {
        return Err(not_now("The last coin is out."));
    }
    Ok(())
}

fn empty_bank() -> Reply {
    not_now("The bank is empty.")
}

// The coins shown in the air, the places they come down on, and how far apart those are
const SHOWN: i32 = 24;
const PLACES: i32 = 6;
const APART: f32 = 1.2;
// How high the machine throws them out
const CHUTE: f32 = 1.4;

/// Out of the bank and back into the pile, where the player looks. It takes what's there when the
/// amount is more than the bank has, with the coins other gifts have on their way in.
pub fn back_to_pile(scene: &Scene, coins: i32) -> Done {
    before_the_last(scene)?;
    let vault = scene.progress as usize;
    let coming = TO_BANK.with_borrow(|c| c.coming(vault)).min(unclaimed(scene)?);
    let going: i32 = BACK.with_borrow(|back| back.iter().filter(|b| b.vault == vault).map(|b| b.coins).sum());
    let coins = coins.min(money()?.get::<i32>(scene.progress) + coming - going);
    if coins <= 0 {
        return Err(empty_bank());
    }
    let at = pile::landing(scene)?;
    let lands = f64::from(unity::time()? + throw(scene, coins, at)?);
    BACK.with_borrow_mut(|back| back.push(Back { vault, coins, at, lands }));
    notice::taken("coins_back", coins.into());
    Ok(())
}

/// Has the nearest machine throw coins out, a few of them to see, and says how long they fly.
fn throw(scene: &Scene, coins: i32, at: Vec3) -> Result<f32, String> {
    let machine = machine(scene)?;
    let from = unity::position(unity::transform(machine)?)?.add(UP.scale(CHUTE));
    let seconds = flight(from, at);
    for shown in shares(SHOWN.min(coins), PLACES) {
        let (x, z) = unity::inside_unit_circle();
        let to = marker(at.add(Vec3::new(x, 0.0, z).scale(APART)))?;
        for _ in 0..shown {
            fly_one(scene, from, Quat::IDENTITY, to, RAKE, seconds)?;
        }
    }
    moved(machine, coins)?;
    Ok(seconds)
}

/// A place in the vault for coins to fly to, gone after a few seconds.
fn marker(mut at: Vec3) -> Result<Obj, String> {
    let object = class!("UnityEngine", "GameObject")?.new_object();
    method!("UnityEngine", "GameObject", ".ctor", 1, "String")?.call(object, &mut [string("Tokio's coins land")])?;
    let place = method!("UnityEngine", "GameObject", "get_transform", 0)?.call(object, &mut [])?;
    method!("UnityEngine", "Transform", "set_position", 1)?.call(place, &mut [arg(&mut at)])?;
    let mut seconds = 5f32;
    method!("UnityEngine", "Object", "Destroy", 2)?.call(null_mut(), &mut [object, arg(&mut seconds)])?;
    Ok(place)
}

// Kept clear of coins that come back while there's room elsewhere: the machines' hoppers, and the lift with
// its landings
const MACHINE_CLEAR: f32 = 3.0;
const LIFT_CLEAR: f32 = 5.0;
// Rebuilding the pile takes the game a frame or two, so gifts that land together share one. A big return
// comes in waves: the pile rises under the player instead of jumping over them
const LAND_EVERY: f64 = 0.3;
const WAVE: i32 = 10_000;
// How long after a wave coins may still slide
const SLIDE: f64 = 3.0;

/// The wave that lands now and where: what came down, up to WAVE, at the first one's place. The rest
/// lands with a later one.
fn wave(back: &mut Vec<Back>, now: f64) -> (i32, Vec3) {
    let (mut coins, mut at) = (0, None);
    for b in back.iter_mut().filter(|b| now >= b.lands) {
        let part = b.coins.min(WAVE - coins);
        b.coins -= part;
        coins += part;
        at.get_or_insert(b.at);
    }
    back.retain(|b| b.coins > 0);
    for b in back {
        b.lands = b.lands.max(now + LAND_EVERY);
    }
    (coins, at.unwrap_or_default())
}

/// How many of a wave's coins the bank has to give, and how many wait for the ones still coming in.
fn share(coins: i32, bank: i32, coming: i32) -> (i32, i32) {
    let now = coins.min(bank);
    (now, if coming > 0 { coins - now } else { 0 })
}

/// The coins that came down are in the pile, and out of the books.
fn land(scene: &Scene, now: f64) -> Result<(), String> {
    let (coins, at) = BACK.with_borrow_mut(|back| wave(back, now));
    if before_the_last(scene).is_err() {
        return Ok(());
    }
    let (until, big) = SLIDING.get();
    SLIDING.set((now + SLIDE, coins > pile::SMALL || (now < until && big)));
    let vault = scene.progress as usize;
    let (bank, collected) = (money()?, field!("GoldDigger", "GameProgressManager", "<CollectedCoins>k__BackingField")?);
    let there: i32 = bank.get(scene.progress);
    let (coins, later) = share(coins, there, TO_BANK.with_borrow(|c| c.coming(vault)));
    if later > 0 {
        BACK.with_borrow_mut(|back| back.push(Back { vault, coins: later, at, lands: now + LAND_EVERY }));
    }
    if coins == 0 {
        return Ok(());
    }
    let mut clear = Vec::new();
    for machine in machines(scene)? {
        clear.push((unity::position(unity::transform(machine)?)?, MACHINE_CLEAR));
    }
    if let Some(lift) = scene.lift()? {
        clear.push((unity::position(lift)?, LIFT_CLEAR));
    }
    let placed = pile::put_back(scene, coins, at, feet(scene)?, &clear)?;
    // The books, right with the pile: the game saves both
    bank.set(scene.progress, there - placed);
    collected.set(scene.progress, collected.get::<i32>(scene.progress) - placed);
    pile::settle(scene)?;
    keep_skills(scene)?;
    refresh(scene)?;
    let more = BACK.with_borrow(|back| back.iter().map(|b| b.coins).max().unwrap_or(0));
    if more >= WAVE {
        throw(scene, more, at)?;
    }
    impact(scene)
}

/// Skill points come from the coins collected, and the game drops the skills a save has no points for.
/// So the points already spent stay, as it does for old saves.
fn keep_skills(scene: &Scene) -> Result<(), String> {
    let recount = |mut notify: bool| {
        method!("GoldDigger", "GameProgressManager", "RefreshSkillProgress", 1)?
            .call(scene.progress, &mut [arg(&mut notify)])
    };
    recount(false)?;
    let short = number(scene, method!("GoldDigger", "GameProgressManager", "get_SpentSkillPoints", 0))?
        - number(scene, method!("GoldDigger", "GameProgressManager", "get_EarnedSkillPoints", 0))?;
    if short > 0 {
        let credit = credit()?;
        credit.set(scene.progress, credit.get::<i32>(scene.progress) + short);
        recount(false)?;
    }
    Ok(())
}

/// The game's own field for skill points no coins earned, which it saves.
fn credit() -> Result<Field, String> {
    field!("GoldDigger", "GameProgressManager", "_legacySkillPointCredit")
}

fn impact(scene: &Scene) -> Result<(), String> {
    let mut speed = 12f32;
    method!("GoldDigger", "GameAudio", "PlayPileImpact", 1)?.call(scene.audio()?, &mut [arg(&mut speed)])?;
    Ok(())
}

/// The vacuum's own burst: everything carried is on the floor, to be picked up again.
pub fn spill_bag(scene: &Scene) -> Done {
    if number(scene, method!("GoldDigger", "GameProgressManager", "get_CarriedCoins", 0))? <= 0 {
        return Err(busy("The bag is empty."));
    }
    method!("GoldDigger", "ToolController", "BurstSuction", 0)?.call(scene.tools, &mut [])?;
    Ok(())
}

/// A pile of gold on the floor (SpilledGold).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spill {
    at: Vec3,
    coins: i32,
}

// The piles a robbery leaves, and how far from the player
const PILES: i32 = 5;
const SCATTER: (f32, f32) = (2.5, 10.0);
// Each pile is 18 objects the game draws, so past this many a robbery drops its coins on those there
const MAX_PILES: usize = 60;

/// Coins out of the bank and onto the floor around the player. It takes what's there when the amount
/// is more than the bank has.
pub fn robbery(scene: &Scene, coins: i32) -> Done {
    before_the_last(scene)?;
    let bank = money()?;
    let there: i32 = bank.get(scene.progress);
    let coins = coins.min(there);
    if coins <= 0 {
        return Err(empty_bank());
    }
    spill(scene, coins)?;
    bank.set(scene.progress, there - coins);
    refresh(scene)?;
    Ok(impact(scene)?)
}

/// Bursts the vacuum grenade the player threw, if there's one: its coins are on the floor. The game has it fill up again
/// until a bag takes all of them at once, which a small one never does.
pub fn burst(scene: &Scene) -> Result<(), String> {
    let thrown = field!("GoldDigger", "GameProgressManager", "<TrapDeployed>k__BackingField")?;
    if thrown.get::<u8>(scene.progress) == 0 {
        return Ok(());
    }
    let held = field!("GoldDigger", "GameProgressManager", "<TrapCoins>k__BackingField")?;
    let coins: i32 = held.get(scene.progress);
    if coins > 0 {
        spill(scene, coins)?;
    }
    held.set(scene.progress, 0i32);
    thrown.set(scene.progress, 0u8);
    // Or the next one thrown would come right back
    field!("GoldDigger", "ToolController", "_trapReturning")?.set(scene.tools, 0u8);
    refresh(scene)?;
    impact(scene)
}

/// Puts coins on the floor around the player, as the game's own spilled gold.
fn spill(scene: &Scene, coins: i32) -> Result<(), String> {
    let spills: Obj = field!("GoldDigger", "GameProgressManager", "_spills")?.get(scene.progress);
    let list = Class::of(spills);
    let (add, items) = (list.method("Add", 1, &[])?, list.field("_items")?.get::<Obj>(spills));
    let there_already: i32 = list.field("_size")?.get(spills);
    if there_already as usize >= MAX_PILES {
        let on = (unity::random() * MAX_PILES as f32) as usize % MAX_PILES;
        unsafe { (*array_items::<Spill>(items).add(on)).coins += coins };
    } else {
        for coins in shares(coins, PILES) {
            let at = match spot(scene, SCATTER.0, SCATTER.1)? {
                Some(ground) => ground,
                None => unity::position(unity::transform(scene.movement)?)?,
            };
            let mut spill = Spill { at: at.add(UP.scale(0.06)), coins };
            add.call(spills, &mut [arg(&mut spill)])?;
        }
    }
    Ok(())
}

/// The coins split into so many piles, or fewer when there aren't enough coins.
fn shares(coins: i32, piles: i32) -> Vec<i32> {
    let piles = piles.min(coins);
    (0..piles).map(|i| coins / piles + i32::from(i < coins % piles)).collect()
}

/// Has the game show and act on the numbers changed here.
fn refresh(scene: &Scene) -> Result<(), String> {
    method!("GoldDigger", "GameProgressManager", "RaiseProgressAndCompletion", 0)?.call(scene.progress, &mut [])?;
    Ok(())
}

pub fn skill_points(scene: &Scene, points: i32) -> Done {
    let tree = method!("GoldDigger", "GameProgressManager", "get_SkillTree", 0)?.call(scene.progress, &mut [])?;
    let all: i32 = unbox(method!("GoldDigger", "SkillTreeDefinition", "get_TotalPointCost", 0)?.call(tree, &mut [])?)?;
    let room = all - number(scene, method!("GoldDigger", "GameProgressManager", "get_EarnedSkillPoints", 0))?;
    if room <= 0 {
        return Err(not_now("The player has the points for every skill."));
    }
    let credit = credit()?;
    credit.set(scene.progress, credit.get::<i32>(scene.progress) + points.min(room));
    method!("GoldDigger", "GameProgressManager", "RefreshSkillProgress", 1)?
        .call(scene.progress, &mut [arg(&mut true)])?;
    Ok(refresh(scene)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_ends_with_every_coin_moved() {
        for (coins, batches) in [(1, 1), (7, 7), (12, 12), (13, 7), (500, 12), (BATCHES * MOST, BATCHES), (50_000, 100)]
        {
            let mut coming = Delivery::default();
            coming.add(1, coins);
            let mut taken = 0;
            while coming.left > 0 {
                coming.arrived(coming.left.min(coming.batch));
                taken += 1;
            }
            assert_eq!(taken, batches, "{coins}");
            assert_eq!(coming.batch, 0, "over");
        }
    }

    #[test]
    fn gifts_add_up_and_another_vault_starts_over() {
        let mut coming = Delivery::default();
        coming.add(1, 100);
        coming.add(1, i32::MAX);
        assert_eq!((coming.left, coming.batch), (i32::MAX, MOST));
        coming.add(2, 30);
        assert_eq!((coming.vault, coming.left, coming.batch), (2, 30, 3));
    }

    #[test]
    fn a_big_return_lands_in_waves_and_small_ones_share_one() {
        let (here, there) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0));
        let back = |coins, at, lands| Back { vault: 1, coins, at, lands };
        let mut coming = vec![back(300, here, 1.0), back(200, there, 1.1), back(50, there, 9.0)];
        assert_eq!(wave(&mut coming, 2.0), (500, here));
        assert_eq!(coming, [back(50, there, 9.0)]);

        let mut coming = vec![back(25_000, here, 1.0), back(10, there, 1.0)];
        let mut now = 1.0;
        let mut waves = Vec::new();
        while !coming.is_empty() {
            waves.push(wave(&mut coming, now).0);
            assert!(coming.iter().all(|b| b.lands >= now + LAND_EVERY));
            now += LAND_EVERY;
        }
        assert_eq!(waves, [WAVE, WAVE, 5_010]);
    }

    #[test]
    fn coins_sent_in_and_back_at_once_cancel_out() {
        for (bank_before, coins_in, coins_out) in [(0, 10_000, 10_000), (3_000, 50_000, 20_000), (100, 700, 800)] {
            let (mut bank, mut coming, mut now) = (bank_before, Delivery::default(), 0.0);
            coming.add(1, coins_in);
            // It lands while the coins it takes are still coming in
            let mut back = vec![Back { vault: 1, coins: coins_out, at: UP, lands: 0.5 }];
            for frame in 0.. {
                assert!(frame < 100_000, "never over");
                now += 1.0 / 60.0;
                if coming.left > 0 && now >= coming.next {
                    coming.next = now + EVERY;
                    let batch = coming.left.min(coming.batch);
                    bank += batch;
                    coming.arrived(batch);
                }
                if back.iter().any(|b| now >= b.lands) {
                    let (coins, at) = wave(&mut back, now);
                    let (coins, later) = share(coins, bank, coming.coming(1));
                    if later > 0 {
                        back.push(Back { vault: 1, coins: later, at, lands: now + LAND_EVERY });
                    }
                    bank -= coins;
                }
                assert!(bank >= 0);
                if coming.left == 0 && back.is_empty() {
                    break;
                }
            }
            assert_eq!(bank, bank_before + coins_in - coins_out);
        }
        // What the bank never gets, a robbery's, is not waited for
        assert_eq!(share(500, 200, 0), (200, 0));
    }

    #[test]
    fn a_robbery_drops_every_coin_it_takes() {
        for coins in [1, 3, 5, 6, 999_999] {
            let piles = shares(coins, PILES);
            assert_eq!(piles.iter().sum::<i32>(), coins);
            assert!(piles.len() <= PILES as usize && piles.iter().all(|&n| n > 0), "{piles:?}");
        }
    }

    #[test]
    fn the_games_struct_has_its_layout() {
        assert_eq!(size_of::<Spill>(), 16);
    }
}
