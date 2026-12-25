//! The fields' own creatures, woken up near the player.

use super::{field, its, player, taking, Scene};
use std::cell::{Cell, RefCell};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, array_items, field as class_field, method, read_string, string, Class, Obj, Pin};
use tokio_mod_core::unity::{self, Vec3, UP};

// How near one wakes up, in metres: seen coming, with time to run
const NEAREST: f32 = 6.0;
const FARTHEST: f32 = 9.0;
const TRIES: u32 = 24;
// The player's eyes, and how much higher or lower than their feet the ground may be
const EYES: f32 = 1.6;
const STEP: f32 = 2.0;

// What the ids of ours start with
const OURS: &str = "tokio-";
// The game's lists of its creatures by id, the world's and its save's
const LISTS: [(&str, &str); 2] = [("_explosiveCarrots", "ExplosiveCarrots"), ("_mandragoras", "Mandragoras")];

thread_local! {
    // The ones we sent
    static SENT: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    // Mandrakes that appeared and are still to wake up
    static ASLEEP: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    // Game time the close-up's camera goes off again, while it's on
    static CLOSE_UP: Cell<Option<f32>> = const { Cell::new(None) };
}

/// An exploding carrot wakes up near the player and runs after them until it blows up, which throws them
/// and what they carry.
pub fn exploding_carrot(scene: &Scene) -> Done {
    let mut at = near(player::feet(scene.player)?)?.ok_or_else(|| busy("There's no room around the player."))?;
    let spawn = taking!(scene.world, "Vector3", "String")?;
    let carrot = spawn.call(scene.world, &mut [arg(&mut at), string(&new_id())])?;
    if !unity::alive(carrot) {
        return Err(busy("The game had no exploding carrot to give."));
    }
    SENT.with_borrow_mut(|sent| sent.push(Pin::new(carrot)));
    // It sleeps until something hits it
    taking!(carrot, "Single")?.call(carrot, &mut [arg(&mut 1f32)])?;
    Ok(())
}

/// A mandrake wakes up near the player, screams in their face and runs around until it hides again. Caught,
/// it's worth what the game's others are.
pub fn mandrake(scene: &Scene) -> Done {
    let feet = player::feet(scene.player)?;
    // It lives in one of the areas of a field, and runs through them
    let area = field::area(scene, feet)?.ok_or_else(|| not_now("There's no open field for a mandrake."))?;
    let mut at = near(feet)?.ok_or_else(|| busy("There's no room around the player."))?;
    let spawn = taking!(scene.world, "Vector3", "FieldArea", "String")?;
    let mandrake = spawn.call(scene.world, &mut [arg(&mut at), area, string(&new_id())])?;
    if !unity::alive(mandrake) {
        return Err(busy("The game had no mandrake to give."));
    }
    SENT.with_borrow_mut(|sent| sent.push(Pin::new(mandrake)));
    ASLEEP.with_borrow_mut(|asleep| asleep.push(Pin::new(mandrake)));
    Ok(())
}

// The game's close-up of a mandrake's face lasts a second, and the way back to the player's own view less
const CLOSE_UP_LASTS: f32 = 2.5;

/// On every frame: wakes the mandrakes that just appeared, and forgets the ones of ours that are gone.
pub fn tick() -> Result<(), String> {
    let asleep = ASLEEP.take();
    let (there, gone): (Vec<Pin>, Vec<Pin>) = SENT.take().into_iter().partition(|sent| unity::alive(sent.get()));
    SENT.set(there);
    let fewer = !gone.is_empty();
    gone.into_iter().for_each(Pin::free);
    let over = CLOSE_UP.get().is_some_and(|ends| unity::time().is_ok_and(|now| now >= ends));
    if asleep.is_empty() && !fewer && !over {
        return Ok(());
    }
    let scene = Scene::find()?;
    if over {
        CLOSE_UP.set(None);
        scene.as_ref().map_or(Ok(()), |scene| close_up(scene, None))?;
    }
    for pin in asleep {
        let mandrake = pin.get();
        // The game sets one up on its first frame
        if unity::alive(mandrake) && !wake(mandrake)? {
            ASLEEP.with_borrow_mut(|asleep| asleep.push(pin));
            continue;
        }
        pin.free();
        if let Some(scene) = scene.as_ref().filter(|_| unity::alive(mandrake)) {
            close_up(scene, Some(mandrake))?;
            CLOSE_UP.set(Some(unity::time()? + CLOSE_UP_LASTS));
        }
    }
    scene.filter(|_| fewer).map_or(Ok(()), |scene| forget(&scene))
}

/// Takes ours that are gone out of the game's lists and its save, which would keep each one for good. Loaded
/// again, a save has none of ours in its world.
pub fn forget(scene: &Scene) -> Result<(), String> {
    let inside = |of: Obj, name: &str| match Class::of(of).field(name)?.get::<Obj>(of) {
        found if found.is_null() => Err(format!("The world has no {name}")),
        found => Ok(found),
    };
    let ours = |id: Obj| read_string(id).filter(|id| id.starts_with(OURS));
    let remove = |from: Obj, id: Obj| Class::of(from).method("Remove", 1, &[])?.call(from, &mut [id]);
    let save = ["_save", "<World>k__BackingField", "_value"].into_iter().try_fold(scene.world, inside)?;
    for (here, saved) in LISTS {
        let (here, saved) = (inside(scene.world, here)?, inside(save, saved)?);
        let mut there = Vec::new();
        for [_, id, creature] in entries(here)? {
            match ours(id) {
                Some(id) if unity::alive(creature) => there.push(id),
                Some(_) => _ = remove(here, id)?,
                None => {}
            }
        }
        for [_, id, _] in entries(saved)? {
            if ours(id).is_some_and(|id| !there.contains(&id)) {
                remove(saved, id)?;
            }
        }
    }
    Ok(())
}

/// Turns the player's view to a mandrake's face for a second, or puts away the camera that does it: the
/// game has it all and leaves the camera off, so its own mandrakes never do this.
fn close_up(scene: &Scene, face: Option<Obj>) -> Result<(), String> {
    let screamer: Obj = its!(scene.world, "MandragoraScreamer")?.get(scene.world);
    let camera: Obj = class_field!("QuadrillionCarrots", "MandragoraScreamer", "_camera")?.get(screamer);
    unity::set_active(unity::game_object(camera)?, face.is_some())?;
    if let Some(mandrake) = face {
        method!("QuadrillionCarrots", "MandragoraScreamer", "Play", 1)?.call(screamer, &mut [mandrake])?;
    }
    Ok(())
}

/// Has a sleeping mandrake scream, as the game does: out of the state it's in and into the one that lasts
/// (`Duration`). Nothing can hurt it in its sleep. False while the game hasn't set it up yet.
fn wake(mandrake: Obj) -> Result<bool, String> {
    let machine: Obj = class_field!("QuadrillionCarrots.AI", "Mandragora", "Machine")?.get(mandrake);
    if machine.is_null() {
        return Ok(false);
    }
    let current = its!(machine, "<Current>k__BackingField")?;
    let sleep: Obj = current.get(machine);
    let scream = states(machine)?.into_iter().find(|state| Class::of(*state).field("Duration").is_ok());
    let (Some(scream), false) = (scream, sleep.is_null()) else { return Ok(false) };
    // Renamed with each update: the scream has only the one that enters it, the sleep one that leaves it too
    let enter = Class::of(scream).method_taking(&[])?;
    let leave = Class::of(sleep).methods_taking(&[]).into_iter().find(|m| m.name() != enter.name());
    leave.ok_or("A mandrake's sleep has no end")?.call(sleep, &mut [])?;
    current.set(machine, scream);
    enter.call(scream, &mut [])?;
    Ok(true)
}

/// The states a mandrake can be in.
fn states(machine: Obj) -> Result<Vec<Obj>, String> {
    let states = entries(its!(machine, "_stateMap")?.get(machine))?;
    Ok(states.into_iter().map(|[_, _, state]| state).filter(|state| !state.is_null()).collect())
}

/// What a dictionary holds: a hash and the next one's place, the key, the value. One that was removed has
/// no value left, nor a key that's an object.
fn entries(map: Obj) -> Result<Vec<[Obj; 3]>, String> {
    let count: i32 = Class::of(map).field("_count")?.get(map);
    let entries: *const [Obj; 3] = array_items(Class::of(map).field("_entries")?.get(map));
    Ok((0..count.max(0) as usize).map(|i| unsafe { entries.add(i).read() }).collect())
}

/// Ground near the player, in their sight.
fn near(feet: Vec3) -> Result<Option<Vec3>, String> {
    let eyes = feet.add(UP.scale(EYES));
    for _ in 0..TRIES {
        let over = feet.add(player::any_way().scale(unity::range(NEAREST, FARTHEST))).add(UP.scale(STEP));
        let Some(ground) = unity::raycast_solid(over, UP.scale(-1.0), 2.0 * STEP)? else { continue };
        if unity::linecast(eyes, ground.add(UP.scale(0.5)))?.is_none() {
            return Ok(Some(ground));
        }
    }
    Ok(None)
}

/// The game knows its creatures by an id, which it saves: another one each time.
fn new_id() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{OURS}{:x}", now.as_nanos())
}
