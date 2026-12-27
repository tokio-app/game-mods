//! What everyone in the lobby meets: creatures sent after the scout, the weather, the time and the fog.

use super::items::{component, spawn as spawn_item};
use super::Me;
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{busy, not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, class, field, method, string, unbox_bool, Obj, Pin};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

// Photon gives a player 1,000 network objects, and a zombie is a whole ragdoll
const MAX_CREATURES: i32 = 10;
const ZOMBIE_SECONDS: f32 = 60.0;
const ANGRY_BEES: f32 = 20.0;
// Metres, and metres per second: at 6 or more, a hit knocks the scout over
const WEEDS_FROM: f32 = 10.0;
const WEEDS_SPEED: f32 = 14.0;

/// A spot on the ground some metres ahead of the scout, or in the air when there's none under it.
pub fn ahead(me: &Me, metres: f32) -> Result<Vec3, String> {
    let look: Vec3 = field!("", "CharacterData", "lookDirection_Flat")?.get(me.data);
    let look = look.flat();
    // From just outside the scout's own colliders
    let from = me.center()?.add(UP).add(look.scale(0.8));
    let mut to = from.add(look.scale((metres - 0.8).max(0.0)));
    if let Some(wall) = unity::linecast(from, to)? {
        to = wall.sub(look.scale(0.5));
    }
    Ok(match unity::raycast(to, UP.scale(-1.0), 15.0)? {
        Some(ground) => ground.add(UP.scale(0.3)),
        None => to,
    })
}

fn around(me: &Me, metres: f32) -> Result<Vec3, String> {
    let (x, z) = unity::inside_unit_circle();
    Ok(ahead(me, metres)?.add(Vec3::new(2.0 * x, 0.5, 2.0 * z)))
}

/// Makes something that isn't an item for the whole lobby. Its game object.
pub fn spawn(prefab: &str, mut at: Vec3) -> Result<Obj, String> {
    let (mut rotation, mut group) = (Quat::IDENTITY, 0u8);
    let made = method!("Photon.Pun", "PhotonNetwork", "Instantiate", 5)?
        .call(null_mut(), &mut [string(prefab), arg(&mut at), arg(&mut rotation), arg(&mut group), null_mut()])?;
    if !unity::alive(made) {
        return Err(format!("The game made no \"{prefab}\""));
    }
    Ok(made)
}

/// Angry swarms, without a hive: they fly off when they lose sight of everyone.
pub fn bees(me: &Me, swarms: i32) -> Done {
    for _ in 0..swarms.min(MAX_CREATURES) {
        let swarm = component(spawn("BeeSwarm", around(me, 4.0)?.add(UP.scale(2.0)))?, class!("", "BeeSwarm"))?;
        let mut angry = ANGRY_BEES;
        method!("", "BeeSwarm", "GetAngry", 1)?.call(swarm, &mut [arg(&mut angry)])?;
    }
    Ok(())
}

/// Scorpions or beetles, which are items too, sent after the scout.
pub fn mobs(me: &Me, name: &str, count: i32) -> Done {
    for _ in 0..count.min(MAX_CREATURES) {
        let mob = component(spawn_item(name, around(me, 4.0)?)?, class!("", "Mob"))?;
        method!("", "Mob", "SetForcedTarget", 1)?.call(mob, &mut [me.character])?;
    }
    Ok(())
}

/// Mushroom zombies, which wake up near someone and die after two minutes.
pub fn zombies(me: &Me, count: i32) -> Done {
    for _ in 0..count.min(MAX_CREATURES) {
        let zombie = component(spawn("MushroomZombie", around(me, 7.0)?)?, class!("", "MushroomZombie"))?;
        let mut seconds = ZOMBIE_SECONDS;
        method!("", "MushroomZombie", "SetCurrentTarget", 2)?.call(zombie, &mut [me.character, arg(&mut seconds)])?;
    }
    Ok(())
}

/// Tumbleweeds, thrown at the scout. The game lets them roll only towards the world's -X, and pick a
/// target only there, so they come from the scout's +X side, where nothing's in the way.
pub fn tumbleweeds(me: &Me, count: i32) -> Done {
    let scout = me.center()?;
    for _ in 0..count.min(MAX_CREATURES) {
        let mut from = scout.add(Vec3::new(3.0, 2.0, 0.0));
        for _ in 0..8 {
            let far = Vec3::new(1.0, 0.3, unity::range(-0.8, 0.8)).normalized().scale(WEEDS_FROM);
            if unity::linecast(scout.add(UP), scout.add(far))?.is_none() {
                from = scout.add(far);
                break;
            }
        }
        let weed = component(spawn("TumbleWeed", from)?, class!("UnityEngine", "Rigidbody"))?;
        let mut speed = scout.sub(from).normalized().scale(WEEDS_SPEED);
        method!("UnityEngine", "Rigidbody", "set_linearVelocity", 1)?.call(weed, &mut [arg(&mut speed)])?;
    }
    Ok(())
}

/// A tornado follows the points of its desert, which only that biome has: here, the scout's own hip.
pub fn tornado(me: &Me) -> Done {
    let mut hip: i32 = class!("", "BodypartType")?.field("Hip")?.get_static();
    let hip = method!("", "Character", "GetBodypart", 1)?.call(me.character, &mut [arg(&mut hip)])?;
    let made = component(spawn("Tornado", ahead(me, 15.0)?)?, class!("", "Tornado"))?;
    field!("", "Tornado", "targetParent")?.set(made, unity::transform(hip)?);
    Ok(())
}

/// Sends the Scoutmaster after the scout, as his bugle does.
pub fn scoutmaster(me: &Me, seconds: i32) -> Done {
    let mut master: Obj = null_mut();
    let found = method!("", "Scoutmaster", "GetPrimaryScoutmaster", 1)?.call(null_mut(), &mut [arg(&mut master)])?;
    if !unbox_bool(found)? || !unity::alive(master) {
        return Err(not_now("There's no Scoutmaster on this island."));
    }
    if unbox_bool(method!("", "Scoutmaster", "get_preventSpawning", 0)?.call(master, &mut [])?)? {
        return Err(not_now("The Scoutmaster is off in this climb."));
    }
    let mut seconds = seconds as f32;
    method!("", "Scoutmaster", "SetCurrentTarget", 2)?.call(master, &mut [me.character, arg(&mut seconds)])?;
    HUNTED.set(f64::from(unity::time()? + seconds));
    Ok(())
}

/// Refuses what only the lobby's host can do for everyone.
fn host_only() -> Done {
    if unbox_bool(method!("Photon.Pun", "PhotonNetwork", "get_IsMasterClient", 0)?.call(null_mut(), &mut [])?)? {
        Ok(())
    } else {
        Err(not_now("Only the lobby's host can do that."))
    }
}

thread_local! {
    // A storm asked for: the zone, and how long it should last once the game has started it
    static STORM: RefCell<Option<(Pin, f32)>> = const { RefCell::new(None) };
    // The zone of the last one that started
    static BLOWS: RefCell<Option<Pin>> = const { RefCell::new(None) };
    // Until when the Scoutmaster was sent after the scout, in game time
    static HUNTED: Cell<f64> = const { Cell::new(0.0) };
}

/// What viewers sent that lasts, and the seconds it has left.
pub fn running(now: f64) -> Result<Vec<(&'static str, Left)>, String> {
    let mut running = Vec::new();
    let hunted = HUNTED.get() - now;
    if hunted > 0.0 {
        running.push(("scoutmaster", Left::Seconds(hunted)));
    }
    if let Some(zone) = BLOWS.with_borrow(|zone| zone.as_ref().map(Pin::get)) {
        if unity::alive(zone) && zone_flag(zone, "windActive")? {
            let left: f32 = field!("", "WindChillZone", "untilSwitch")?.get(zone);
            running.push(("storm", Left::Seconds(left.max(0.0).into())));
        }
    }
    Ok(running)
}

fn zone_flag(zone: Obj, flag: &str) -> Result<bool, String> {
    Ok(class!("", "WindChillZone")?.field(flag)?.get::<u8>(zone) != 0)
}

/// The storm zone the scout is in. `busy` while they're in another part of an area that has one: it
/// comes when they get there.
fn storm_zone() -> Result<Obj, Reply> {
    let zones = unity::find_all(class!("", "WindChillZone")?)?;
    let active = |zone: Obj| -> Result<bool, String> {
        unbox_bool(method!("UnityEngine", "Behaviour", "get_isActiveAndEnabled", 0)?.call(zone, &mut [])?)
    };
    if let Some(here) = unity::first_in(zones, |z| Ok(active(z)? && zone_flag(z, "localCharacterInsideBounds")?))? {
        return Ok(here);
    }
    Err(match unity::first_in(zones, active)? {
        Some(_) => busy("The player isn't in the part of this area that has storms."),
        None => not_now("This area has no storms."),
    })
}

fn last(zone: Obj, seconds: f32) -> Result<(), String> {
    field!("", "WindChillZone", "untilSwitch")?.set(zone, seconds);
    field!("", "WindChillZone", "timeUntilNextWind")?.set(zone, seconds);
    if let Some(old) = BLOWS.replace(Some(Pin::new(zone))) {
        old.free();
    }
    Ok(())
}

/// The area's own storm (rain, snow or wind), now. One that's blowing gets the seconds added.
pub fn storm(seconds: i32) -> Done {
    host_only()?;
    let zone = storm_zone()?;
    if zone_flag(zone, "windActive")? {
        let left: f32 = field!("", "WindChillZone", "untilSwitch")?.get(zone);
        return Ok(last(zone, left.max(0.0) + seconds as f32)?);
    }
    // The host's game switches the wind when this runs out, for everyone and with its own length
    field!("", "WindChillZone", "untilSwitch")?.set(zone, -1f32);
    if let Some((old, _)) = STORM.replace(Some((Pin::new(zone), seconds as f32))) {
        old.free();
    }
    Ok(())
}

/// Gives a storm that has just started the length it was asked for.
pub fn tick() -> Result<(), String> {
    let Some((pin, seconds)) = STORM.take() else { return Ok(()) };
    let zone = pin.get();
    if !unity::alive(zone) {
        pin.free();
    } else if zone_flag(zone, "windActive")? {
        pin.free();
        last(zone, seconds)?;
    } else {
        STORM.set(Some((pin, seconds)));
    }
    Ok(())
}

/// The host's clock is the lobby's: the game sends it to everyone.
pub fn time_of_day(day: bool) -> Done {
    host_only()?;
    let clock: Obj = field!("", "DayNightManager", "instance")?.get_static();
    if !unity::alive(clock) {
        return Err(busy("The island is loading."));
    }
    let edge: f32 = class!("", "DayNightManager")?.field(if day { "dayStart" } else { "dayEnd" })?.get(clock);
    field!("", "DayNightManager", "timeOfDay")?.set(clock, edge + 1.0);
    Ok(())
}

/// Everyone on to the next area's campfire, as the game's own debug command does it. Not past the
/// Kiln: after it come the peak, which ends the climb, and the void.
pub fn next_area() -> Done {
    host_only()?;
    let island = unity::find_any(class!("", "MapHandler")?)?;
    if !unity::alive(island) {
        return Err(busy("The island is loading."));
    }
    let here: i32 = field!("", "MapHandler", "currentSegment")?.get(island);
    let last: u8 = class!("", "Segment")?.field("TheKiln")?.get_static();
    if here >= i32::from(last) {
        return Err(not_now("The next stop is the peak."));
    }
    method!("", "MapHandler", "JumpToNextSegment", 0)?.call(null_mut(), &mut [])?;
    Ok(())
}

/// "The fog rises", now.
pub fn fog() -> Done {
    host_only()?;
    let fog = unity::find_any(class!("", "OrbFogHandler")?)?;
    if !unity::alive(fog) {
        return Err(not_now("This area has no fog."));
    }
    if field!("", "OrbFogHandler", "isMoving")?.get::<u8>(fog) != 0 {
        return Err(not_now("The fog is rising already."));
    }
    let view: Obj = field!("", "OrbFogHandler", "photonView")?.get(fog);
    if !unity::alive(view) {
        return Err(Reply::from("The fog has no PhotonView".to_string()));
    }
    // RpcTarget.All
    let mut all = 0i32;
    method!("Photon.Pun", "PhotonView", "RPC", 3, "String", "RpcTarget", "Object[]")?
        .call(view, &mut [string("StartMovingRPC"), arg(&mut all), null_mut()])?;
    Ok(())
}
