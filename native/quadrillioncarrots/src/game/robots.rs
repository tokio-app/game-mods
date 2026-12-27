//! Robots for the player, made by the game's own function: a plucker, which pulls carrots, a collector, which
//! packs loose ones into boxes, and a carrier, which sells the boxes, in turn. They stay until the save is loaded
//! again. One that's lent for some seconds is a collector, and brings the carrots it packs. The player's own
//! beacon calls them as it does the robots they repaired.

use super::bag::ints;
use super::coming::Coming;
use super::{carrots, its, player, saved, taking, Scene};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use tokio_mod_core::protocol::{busy, Done};
use tokio_mod_core::runtime::{arg, field, list_items, method, read_string, string, unbox_bool, Obj, Pin};
use tokio_mod_core::unity::{self, Quat};

// The game's RobotType: a plucker, a collector and a carrier. Each has work once the one before it did its own
const TEAM: [i32; 3] = [1, COLLECTOR, 0];
const COLLECTOR: i32 = 2;
// New carrots for each second a robot is lent, a little more than it packs, and the most. A field may have none left,
// and robots leave the loose ones that came back with the save: with nothing to do it would stand there
const WORK: i32 = 2;
const MOST_WORK: i32 = 1_000;
// Seconds between robots, for a gift that gives several
const EVERY: f64 = 0.5;

/// One of ours, and the game time it leaves at, when it's lent.
struct Robot {
    pin: Pin,
    leaves: Option<f64>,
}

thread_local! {
    // Robots still to come
    static COMING: RefCell<Coming> = const { RefCell::new(Coming::NONE) };
    static OURS: RefCell<Vec<Robot>> = const { RefCell::new(Vec::new()) };
    // Which of the team comes next
    static NEXT: Cell<usize> = const { Cell::new(0) };
}

fn no_room() -> tokio_mod_core::protocol::Reply {
    busy("There's no room around the player.")
}

/// So many robots, one after the other, until the save is loaded again.
pub fn give(scene: &Scene, count: i32) -> Done {
    player::near(player::feet(scene.player)?)?.ok_or_else(no_room)?;
    COMING.with_borrow_mut(|coming| coming.add(scene, count));
    Ok(())
}

/// A robot for so many seconds, and its carrots around the player.
pub fn lend(scene: &Scene, seconds: i32) -> Done {
    let leaves = f64::from(unity::time()?) + f64::from(seconds);
    if !make(scene, COLLECTOR, Some(leaves))? {
        return Err(no_room());
    }
    // It comes without them while the player has no open field. No viewer sent them, so they aren't counted
    carrots::scatter(scene, seconds.saturating_mul(WORK).min(MOST_WORK)).or(Ok(()))
}

/// A robot near the player. False when there's no room for it.
fn make(scene: &Scene, mut kind: i32, leaves: Option<f64>) -> Result<bool, String> {
    let Some(mut at) = player::near(player::feet(scene.player)?)? else { return Ok(false) };
    let robot = taking!(scene.world, "Vector3", "Quaternion", "String", "RobotType")?.call(
        scene.world,
        &mut [arg(&mut at), arg(&mut { Quat::IDENTITY }), string(&saved::new_id()), arg(&mut kind)],
    )?;
    if !unity::alive(robot) {
        return Ok(false);
    }
    // Off the ground that robots know, it would stand there forever
    let agent: Obj = field!("QuadrillionCarrots.AI", "Robot", "Agent")?.get(robot);
    if !unbox_bool(method!("UnityEngine.AI", "NavMeshAgent", "get_isOnNavMesh", 0)?.call(agent, &mut [])?)? {
        destroy(robot)?;
        return Ok(false);
    }
    // It works once it's the player's. They didn't recruit it, so their statistics don't hear of it
    let statistics: Obj = its!(scene.world, "<Statistics>k__BackingField")?.get(scene.world);
    let recording = its!(statistics, "_isRecording")?;
    let was: u8 = recording.get(statistics);
    recording.set(statistics, 0u8);
    let bought = method!("QuadrillionCarrots.AI", "Robot", "Purchase", 0).and_then(|m| m.call(robot, &mut []));
    recording.set(statistics, was);
    bought?;
    OURS.with_borrow_mut(|ours| ours.push(Robot { pin: Pin::new(robot), leaves }));
    Ok(true)
}

/// The robots lent for now, by their action: the seconds until the last one leaves.
pub fn running(now: f64) -> Option<(&'static str, f64)> {
    let there = |robot: &&Robot| unity::alive(robot.pin.get());
    let last = OURS.with_borrow(|ours| ours.iter().filter(there).filter_map(|robot| robot.leaves).reduce(f64::max));
    last.map(|leaves| ("robot_lend", (leaves - now).max(0.0)))
}

/// No more robots come.
pub fn stop() {
    COMING.take();
}

/// On every frame: makes the next robot, and sends away the ones whose time is up.
pub fn tick() -> Result<(), String> {
    let coming = !COMING.with_borrow(Coming::idle);
    let now = f64::from(unity::time()?);
    let over = |robot: &Robot| robot.leaves.is_some_and(|leaves| now >= leaves);
    if !coming && !OURS.with_borrow(|ours| ours.iter().any(over)) {
        return Ok(());
    }
    let scene = Scene::find()?;
    let (gone, there): (Vec<Robot>, Vec<Robot>) =
        OURS.take().into_iter().partition(|robot| over(robot) || !unity::alive(robot.pin.get()));
    OURS.set(there);
    let Some(scene) = scene else {
        gone.into_iter().for_each(|robot| robot.pin.free());
        return Ok(());
    };
    for robot in gone {
        let which = robot.pin.get();
        robot.pin.free();
        if unity::alive(which) {
            leave(&scene, which)?;
        }
    }
    if coming && COMING.with_borrow_mut(|coming| coming.due(&scene, EVERY))? {
        if make(&scene, TEAM[NEXT.get() % TEAM.len()], None)? {
            NEXT.set(NEXT.get() + 1);
        } else {
            COMING.with_borrow_mut(Coming::later);
        }
    }
    Ok(())
}

/// Sends a robot away, out of the save too. What it carries is sold: the collector's carrots, and the
/// carrier's boxes.
fn leave(scene: &Scene, robot: Obj) -> Result<(), String> {
    let from = unity::position(unity::transform(robot)?)?;
    let held = field!("QuadrillionCarrots.AI", "Robot", "<CollectedCarrotsByField>k__BackingField")?.get::<Obj>(robot);
    let boxes = list_items(field!("QuadrillionCarrots.AI", "Robot", "<CarriedBoxes>k__BackingField")?.get(robot))?;
    let mut all = vec![held];
    for one in boxes.into_iter().filter(|one| unity::alive(*one)) {
        all.push(field!("QuadrillionCarrots", "CarrotBox", "<CarrotsByField>k__BackingField")?.get(one));
    }
    for by_field in all.into_iter().filter(|by_field| !by_field.is_null()) {
        let count = unsafe { ints(by_field) }.iter().sum();
        if count > 0 {
            carrots::sell_from(scene, from, count, by_field)?;
        }
    }
    let id: Obj = field!("QuadrillionCarrots.AI", "Robot", "<SaveId>k__BackingField")?.get(robot);
    unsave(scene, |one| read_string(one) == read_string(id))?;
    destroy(robot)
}

/// Takes the robots with such an id out of the save.
fn unsave(scene: &Scene, such: impl Fn(Obj) -> bool) -> Result<(), String> {
    let (robots, bought) = (saved::list(scene, "Robots")?, saved::list(scene, "PurchasedRobots")?);
    for [_, id, _] in saved::entries(robots)? {
        if !id.is_null() && such(id) {
            saved::remove(bought, id)?;
            saved::remove(robots, id)?;
        }
    }
    Ok(())
}

fn destroy(robot: Obj) -> Result<(), String> {
    method!("UnityEngine", "Object", "Destroy", 1)?.call(null_mut(), &mut [unity::game_object(robot)?])?;
    Ok(())
}

/// Once a save is loaded: the game brings back the robots it was saved with, ours too.
pub fn forget(scene: &Scene) -> Result<(), String> {
    for robot in list_items(its!(scene.world, "<Robots>k__BackingField")?.get(scene.world))? {
        let id: Obj = field!("QuadrillionCarrots.AI", "Robot", "<SaveId>k__BackingField")?.get(robot);
        if saved::ours(id).is_some() {
            destroy(robot)?;
        }
    }
    unsave(scene, |id| saved::ours(id).is_some())
}
