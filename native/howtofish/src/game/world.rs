//! What appears in the world, all of it the game's own. The host's game makes it, and everybody in the game sees it.

use super::player::water;
use super::{clock, fishing, ground, hands, Me};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::ptr::null_mut;
use tokio_mod_core::notice::{self, Left};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, class, field, method, unbox, unbox_bool, Class, Method, Obj, Pin};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

/// The live ones that come after the player, several at a time: by the game's numbers, which its saves keep.
pub const CREATURES: &[(&str, &[u8])] = &[
    ("piranhas", &[39]),
    // Brown, rock, and lobsters
    ("crabs", &[21, 79, 32]),
    ("eels", &[23]),
    ("drippers", &[22]),
    // Gar, eel, parrotfish, red snapper, sea urchin, tigerfish, dogfish, blobfish, stonefish and anglerfish
    ("angry_fish", &[26, 23, 36, 40, 42, 49, 99, 3, 47, 1]),
];

/// The bosses. The game has one at a time, and it leaves by itself after some minutes.
pub const BOSSES: &[(&str, u8)] = &[
    ("old_pike", 8),
    ("sunfish", 14),
    ("blue_shark", 6),
    ("tuna", 15),
    ("goblin_shark", 10),
    ("bowhead_whale", 7),
    ("manta", 91),
    ("albatross", 5),
    ("giant_piranha", 9),
    ("pufferfish", 12),
    ("spider_crab", 13),
    ("lava_whale", 11),
];

const DYNAMITE: u8 = 60;
const GULL: u8 = 43;

/// How big a creature is against its own size, and how much more it takes and weighs.
#[derive(Clone, Copy, PartialEq)]
struct Size {
    across: f32,
    health: f32,
    weight: f32,
}

const OWN: Size = Size { across: 1.0, health: 1.0, weight: 1.0 };
const GIANT: Size = Size { across: 3.0, health: 5.0, weight: 6.0 };
const TINY: Size = Size { across: 0.35, health: 0.2, weight: 0.3 };

/// All that one action still brings, one by one.
#[derive(Clone, Copy)]
struct Wave {
    action: &'static str,
    kinds: &'static [u8],
    size: Size,
    left: i64,
    // Whether it goes on for long enough to have a line on the screen
    long: bool,
}

#[derive(Default)]
struct Coming {
    // The player they come to, compared only
    player: usize,
    // They take turns, so a big one keeps nobody else's waiting
    waves: Vec<Wave>,
    turn: usize,
    // The ones that came, until they're gone: alive, and dead, the oldest first
    alive: Vec<Pin>,
    dead: VecDeque<Pin>,
    next: f64,
}

// The most alive at once, and dead ones lying around. No gift is too big, but the game has to move each of them: the
// rest waits, and the first to die go
const MOST: usize = 40;
// A wave of more than these takes over 5 seconds
const LONG: i64 = 20;

thread_local! {
    static COMING: RefCell<Coming> = RefCell::default();
}

/// So many of one kind of creature, one after the other.
pub fn creatures(me: &Me, action: &'static str, kinds: &'static [u8], count: i32) -> Done {
    come(me, action, kinds, OWN, count)
}

/// So many of the fish that bite, giants or tiny ones.
pub fn odd_fish(me: &Me, giant: bool, count: i32) -> Done {
    let (_, kinds) =
        CREATURES.iter().find(|(id, _)| *id == "angry_fish").ok_or_else(|| super::unknown("angry_fish"))?;
    let (action, size) = if giant { ("giant_fish", GIANT) } else { ("tiny_fish", TINY) };
    come(me, action, kinds, size, count)
}

/// Gulls that snatch what lies around.
pub fn gulls(me: &Me, count: i32) -> Done {
    come(me, "gulls", &[GULL], OWN, count)
}

/// Lit, around the player.
pub fn dynamite(me: &Me, count: i32) -> Done {
    come(me, "dynamite", &[DYNAMITE], OWN, count)
}

fn come(me: &Me, action: &'static str, kinds: &'static [u8], size: Size, count: i32) -> Done {
    me.hosting()?;
    let said = COMING.with_borrow_mut(|coming| {
        if coming.player != me.player as usize {
            coming.reset();
            coming.player = me.player as usize;
        }
        let at = coming.waves.iter().position(|wave| wave.action == action).unwrap_or_else(|| {
            coming.waves.push(Wave { action, kinds, size, left: 0, long: false });
            coming.waves.len() - 1
        });
        coming.waves[at].add(i64::from(count))
    });
    if said > 0 {
        notice::taken(action, said);
    }
    Ok(())
}

impl Wave {
    /// So many more. How many its line on the screen hasn't heard of.
    fn add(&mut self, count: i64) -> i64 {
        let had = self.long && self.left > 0;
        self.left += count;
        self.long = had || self.left > LONG;
        match (had, self.long) {
            (true, _) => count,
            (false, true) => self.left,
            _ => 0,
        }
    }
}

impl Coming {
    fn reset(&mut self) {
        self.alive.drain(..).chain(self.dead.drain(..)).for_each(Pin::free);
        *self = Coming::default();
    }

    /// The next one, by the game's number of it. With enough creatures alive only dynamite, which is soon gone.
    fn pick(&mut self, full: bool) -> Option<(u8, Size)> {
        let turns = self.waves.len();
        let comes = |wave: &Wave| wave.left > 0 && (!full || wave.kinds == [DYNAMITE]);
        let at = (0..turns).map(|i| (self.turn + i) % turns).find(|at| comes(&self.waves[*at]))?;
        self.turn = at + 1;
        let wave = &mut self.waves[at];
        wave.left -= 1;
        Some((unity::pick(wave.kinds), wave.size))
    }

    /// Tells the living from the dead, forgets the ones that are gone, and clears the oldest dead away.
    fn count(&mut self) -> Result<(), String> {
        for i in (0..self.alive.len()).rev() {
            if !living(self.alive[i].get())? {
                self.dead.push_back(self.alive.swap_remove(i));
            }
        }
        for _ in 0..self.dead.len() {
            let Some(one) = self.dead.pop_front() else { break };
            let body = one.get();
            if !unity::alive(body) {
                one.free();
            } else if self.dead.len() >= MOST && !unbox_bool(taken()?.call(body, &mut [])?)? {
                one.free();
                hands::vanish(body)?;
            } else {
                self.dead.push_back(one);
            }
        }
        Ok(())
    }
}

/// Tells whether somebody holds a thing, or has it in a pocket.
fn taken() -> Result<Method, String> {
    method!("", "Item", "get_HasPlayerHolder", 0)
}

fn living(creature: Obj) -> Result<bool, String> {
    Ok(unity::alive(creature) && field!("", "Creature", "<Hp>k__BackingField")?.get::<i32>(creature) > 0)
}

/// How many of the big waves still have to come.
pub fn running() -> Vec<(&'static str, Left)> {
    COMING.with_borrow(|coming| {
        coming.waves.iter().filter(|wave| wave.long).map(|wave| (wave.action, Left::Count(wave.left))).collect()
    })
}

/// The boss that's there, null without one.
pub fn boss_there() -> Result<Obj, String> {
    let boss: Obj = field!("", "BossManager", "<Boss>k__BackingField")?.get_static();
    Ok(if unity::alive(boss) { boss } else { null_mut() })
}

/// From high up, or nobody would see it before it swims.
pub fn boss(me: &Me, id: u8) -> Done {
    me.hosting()?;
    if !boss_there()?.is_null() {
        return Err(busy("There's another boss already."));
    }
    spawn(id, over(ahead(me, 11.0)?, 10.0)?, |_| Ok(()))?;
    Ok(())
}

/// So much of its health for the boss, in percent of all it had, or that much less.
pub fn boss_health(me: &Me, percent: i32, more: bool) -> Done {
    me.hosting()?;
    let boss = boss_there()?;
    if boss.is_null() {
        return Err(not_now("There's no boss."));
    }
    let most: i32 = field!("", "BossManager", "<BossMaxHp>k__BackingField")?.get_static();
    let now: i32 = field!("", "Creature", "<Hp>k__BackingField")?.get(boss);
    let mut part = (i64::from(most) * i64::from(percent.min(100)) / 100).max(1) as i32;
    if !more {
        let (mut at, mut way) = (unity::position(unity::transform(boss)?)?, UP);
        method!("", "Server", "HitCreature", 5)?
            .call(super::player::server()?, &mut [boss, me.player, arg(&mut part), arg(&mut at), arg(&mut way)])?;
        return Ok(());
    }
    if now >= most {
        return Err(not_now("The boss has all its health."));
    }
    method!("", "Creature", "HealBoss", 1)?.call(boss, &mut [arg(&mut part.min(most - now))])?;
    Ok(())
}

/// The volcano on this island erupts, after a rumble.
pub fn volcano(me: &Me) -> Done {
    me.hosting()?;
    if !unity::alive(unity::find_any(class!("", "MainLava")?)?) {
        return Err(not_now("There's no volcano on this island."));
    }
    let adapter: Obj = field!("", "ObserverToLocalAdapter", "<Instance>k__BackingField")?.get_static();
    if !unity::alive(adapter) {
        return Err("The game has no ObserverToLocalAdapter".to_string().into());
    }
    let mut seconds = 3i32;
    method!("", "ObserverToLocalAdapter", "EruptVolcano", 1)?.call(adapter, &mut [arg(&mut seconds)])?;
    Ok(())
}

/// Everybody goes to the next island, or to the one before.
pub fn island(me: &Me, mut before: bool) -> Done {
    me.hosting()?;
    super::player::on_foot(me)?;
    method!("", "OnlineIslandManager", "TpToNextIsland", 1)?.call(null_mut(), &mut [arg(&mut before)])?;
    Ok(())
}

/// Nothing more appears.
pub fn stop() {
    COMING.with_borrow_mut(|coming| coming.waves.iter_mut().for_each(|wave| wave.left = 0));
}

// Real seconds between two
const EVERY: f64 = 0.25;

pub fn tick() -> Result<(), String> {
    let nothing = |coming: &Coming| {
        coming.alive.is_empty() && coming.dead.is_empty() && coming.waves.iter().all(|wave| wave.left == 0)
    };
    if COMING.with_borrow(|coming| clock() < coming.next || nothing(coming)) {
        return Ok(());
    }
    let me = match Me::find()? {
        Some(me) if COMING.with_borrow(|coming| coming.player == me.player as usize) => me,
        _ => {
            COMING.with_borrow_mut(Coming::reset);
            return Ok(());
        }
    };
    if me.blocked()? || me.dead()? {
        return Ok(());
    }
    let next = COMING.with_borrow_mut(|coming| -> Result<_, String> {
        coming.next = clock() + EVERY;
        coming.count()?;
        Ok(coming.pick(coming.alive.len() >= MOST))
    })?;
    let Some((id, size)) = next else { return Ok(()) };
    let one = appear(&me, id, size)?;
    if id != DYNAMITE {
        COMING.with_borrow_mut(|coming| coming.alive.push(Pin::new(one)));
    }
    Ok(())
}

fn appear(me: &Me, id: u8, size: Size) -> Result<Obj, String> {
    if id == DYNAMITE {
        let stick = spawn(id, over(near(me, 1.5, 4.0)?, 1.0)?, |_| Ok(()))?;
        return light(stick).map(|_| stick);
    }
    if id == GULL {
        let gull = spawn(id, over(near(me, 5.0, 12.0)?, 10.0)?, |_| Ok(()))?;
        return hungry(gull).map(|_| gull);
    }
    let at = if size == GIANT {
        place(me, looks(me)? + unity::range(-0.6, 0.6), unity::range(5.0, 8.0))
    } else {
        near(me, 3.0, 7.0)
    };
    spawn(id, over(at?, 1.5 * size.across.max(1.0))?, |fish| grow(fish, size))
}

fn grow(fish: Obj, size: Size) -> Result<(), String> {
    if size == OWN {
        return Ok(());
    }
    let mut across = Vec3::new(size.across, size.across, size.across);
    method!("UnityEngine", "Transform", "set_localScale", 1)?.call(unity::transform(fish)?, &mut [arg(&mut across)])?;
    let health: Obj = field!("", "Creature", "_hp")?.get(fish);
    let now: i32 = unbox(Class::of(health).method("get_Value", 0, &[])?.call(health, &mut [])?)?;
    let mut now = ((now as f32 * size.health) as i32).max(1);
    Class::of(health).method("set_Value", 1, &[])?.call(health, &mut [arg(&mut now)])?;
    // The game gives a weight only to those that still have exactly their own
    fishing::weigh(fish, size.weight)
}

/// Sends a gull after the closest thing that lies around. Without any it circles, and looks for one now and then.
fn hungry(gull: Obj) -> Result<(), String> {
    let food = method!("", "ItemManager", "AvailableItemForBird", 1)?.call(null_mut(), &mut [gull])?;
    if unity::alive(food) {
        method!("", "Bird", "SetAttackingFood", 1)?.call(gull, &mut [food])?;
    }
    Ok(())
}

/// Burns down as if a player had lit it.
fn light(dynamite: Obj) -> Result<(), String> {
    let time = method!("FishNet.Object", "NetworkBehaviour", "get_TimeManager", 0)?.call(dynamite, &mut [])?;
    let mut tick: u32 = tokio_mod_core::runtime::unbox(
        method!("FishNet.Managing.Timing", "TimeManager", "get_Tick", 0)?.call(time, &mut [])?,
    )?;
    let (mut no, mut never) = (false, false);
    method!("", "Explosive", "ObserverActivate", 4)?
        .call(dynamite, &mut [arg(&mut tick), arg(&mut no), arg(&mut never), null_mut()])?;
    Ok(())
}

/// A place so many metres from the player, any way: on the ground, or on the water.
pub fn near(me: &Me, least: f32, most: f32) -> Result<Vec3, String> {
    place(me, unity::range(0.0, TAU), unity::range(least, most))
}

/// The same where the player looks, or as close to that as there's room.
fn ahead(me: &Me, far: f32) -> Result<Vec3, String> {
    let looks = looks(me)?;
    for turn in [0.0, 40.0, -40.0, 80.0, -80.0, 120.0, -120.0, 180f32] {
        let way = looks + turn.to_radians();
        if free(me, way, far)? == far {
            return place(me, way, far);
        }
    }
    place(me, looks, far)
}

/// Which way the player looks, over the ground.
fn looks(me: &Me) -> Result<f32, String> {
    let ahead = me.looks()?;
    Ok(ahead.x.atan2(ahead.z))
}

// From the middle of the player's body to their eyes, and the metres down to look for the ground
const EYES: f32 = 0.6;
const DOWN: f32 = 60.0;

fn way(turn: f32) -> Vec3 {
    let (x, z) = turn.sin_cos();
    Vec3::new(x, 0.0, z)
}

/// How far there's nothing in the way at the height of the player's eyes, up to `far`.
fn free(me: &Me, turn: f32, far: f32) -> Result<f32, String> {
    let from = me.at()?.add(UP.scale(EYES));
    let wall = unity::raycast_on(ground()?, from, way(turn), far)?;
    Ok(wall.map_or(far, |wall| (wall.sub(from).sqr_len().sqrt() - 1.0).max(0.5)))
}

/// What the player's eyes can reach: never behind a wall, nor inside a hill.
fn place(me: &Me, turn: f32, far: f32) -> Result<Vec3, String> {
    let at = me.at()?.add(UP.scale(EYES)).add(way(turn).scale(free(me, turn, far)?));
    let floor = unity::raycast_on(ground()?, at, UP.scale(-1.0), DOWN)?;
    Ok(Vec3::new(at.x, floor.map_or(f32::MIN, |floor| floor.y).max(water()?), at.z))
}

/// So many metres over a place, or right under the roof it has.
pub fn over(at: Vec3, high: f32) -> Result<Vec3, String> {
    let roof = unity::raycast_on(ground()?, at.add(UP.scale(0.5)), UP, high)?;
    Ok(roof.map_or(at.add(UP.scale(high)), |roof| roof.sub(UP)))
}

/// Puts one of the game's things into the world, by its number, as the game itself does. `before` gets it ready.
pub fn spawn(mut id: u8, at: Vec3, before: impl FnOnce(Obj) -> Result<(), String>) -> Result<Obj, String> {
    let original = method!("", "GameInfo", "GetSpawnable", 1, "Byte")?.call(null_mut(), &mut [arg(&mut id)])?;
    if !unity::alive(original) {
        return Err(format!("The game has no thing number {id}"));
    }
    put(original, at, before)
}

/// The same with one of the game's own originals.
pub fn put(original: Obj, at: Vec3, before: impl FnOnce(Obj) -> Result<(), String>) -> Result<Obj, String> {
    // Found first: what isn't handed over to everybody would stay in this game alone
    let share = method!("FishNet.Object", "NetworkBehaviour", "Spawn", 3, "GameObject", "NetworkConnection", "Scene")?;
    let server = super::player::server()?;
    let turn = Quat::euler(Vec3::new(0.0, unity::range(0.0, 360.0), 0.0));
    let thing = unity::instantiate(original, at, turn)?;
    if !unity::alive(thing) {
        return Err("The game made nothing".into());
    }
    before(thing)?;
    let mut no_scene = [0u64; 2];
    share.call(server, &mut [unity::game_object(thing)?, null_mut(), arg(&mut no_scene)])?;
    Ok(thing)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(action: &'static str, left: i64) -> Wave {
        Wave { action, kinds: &[1], size: OWN, left, long: false }
    }

    #[test]
    fn a_line_hears_of_a_wave_once_it_is_long() {
        let mut one = wave("eels", 0);
        assert_eq!(one.add(5), 0);
        // From here on it takes long: the first 5 count too
        assert_eq!(one.add(400), 405);
        assert_eq!(one.add(3), 3);
        // The next small one, after all of them came
        one.left = 0;
        assert_eq!((one.add(2), one.long), (0, false));
    }

    #[test]
    fn waves_take_turns() {
        let mut coming = Coming { waves: vec![wave("eels", 100_000_000), wave("crabs", 2)], ..Coming::default() };
        for left in [(99_999_999, 2), (99_999_999, 1), (99_999_998, 1), (99_999_998, 0), (99_999_997, 0)] {
            assert!(coming.pick(false).is_some());
            assert_eq!((coming.waves[0].left, coming.waves[1].left), left);
        }
        coming.waves[0].left = 0;
        assert!(coming.pick(false).is_none());
    }

    #[test]
    fn dynamite_comes_however_many_live() {
        let sticks = Wave { kinds: &[DYNAMITE], ..wave("dynamite", 1) };
        let mut coming = Coming { waves: vec![wave("eels", 5), sticks], ..Coming::default() };
        assert_eq!(coming.pick(true).map(|(id, _)| id), Some(DYNAMITE));
        assert!(coming.pick(true).is_none());
    }
}
