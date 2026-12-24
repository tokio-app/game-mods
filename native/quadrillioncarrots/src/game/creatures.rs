//! The fields' own creatures, woken up near the player.

use super::{field, its, player, taking, Scene};
use std::cell::{Cell, RefCell};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, array_items, field as class_field, method, string, Class, Obj, Pin};
use tokio_mod_core::unity::{self, Vec3, UP};

// How near one wakes up, in metres: seen coming, with time to run
const NEAREST: f32 = 6.0;
const FARTHEST: f32 = 9.0;
const TRIES: u32 = 24;
// The player's eyes, and how much higher or lower than their feet the ground may be
const EYES: f32 = 1.6;
const STEP: f32 = 2.0;

/// An exploding carrot we sent, and the id the game has it under.
struct Bomb {
    carrot: Pin,
    id: String,
    // The world it's in, compared only
    world: usize,
}

thread_local! {
    static BOMBS: RefCell<Vec<Bomb>> = const { RefCell::new(Vec::new()) };
    // Mandrakes that appeared and are still to wake up
    static ASLEEP: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    // Game time the close-up's camera goes off again, while it's on
    static CLOSE_UP: Cell<Option<f32>> = const { Cell::new(None) };
}

/// An exploding carrot wakes up near the player and runs after them until it blows up, which throws them
/// and what they carry.
pub fn exploding_carrot(scene: &Scene) -> Done {
    let mut at = near(player::feet(scene.player)?)?.ok_or_else(|| busy("There's no room around the player."))?;
    let id = new_id();
    let spawn = taking!(scene.world, "Vector3", "String")?;
    let carrot = spawn.call(scene.world, &mut [arg(&mut at), string(&id)])?;
    if !unity::alive(carrot) {
        return Err(busy("The game had no exploding carrot to give."));
    }
    let bomb = Bomb { carrot: Pin::new(carrot), id, world: scene.world as usize };
    BOMBS.with_borrow_mut(|bombs| bombs.push(bomb));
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
    ASLEEP.with_borrow_mut(|asleep| asleep.push(Pin::new(mandrake)));
    Ok(())
}

// The game's close-up of a mandrake's face lasts a second, and the way back to the player's own view less
const CLOSE_UP_LASTS: f32 = 2.5;

/// On every frame: wakes the mandrakes that just appeared, and forgets the carrots that blew up.
pub fn tick() -> Result<(), String> {
    let asleep = ASLEEP.take();
    let (there, gone): (Vec<Bomb>, Vec<Bomb>) =
        BOMBS.take().into_iter().partition(|bomb| unity::alive(bomb.carrot.get()));
    BOMBS.set(there);
    let over = CLOSE_UP.get().is_some_and(|ends| unity::time().is_ok_and(|now| now >= ends));
    if asleep.is_empty() && gone.is_empty() && !over {
        return Ok(());
    }
    let scene = Scene::find()?;
    if over {
        CLOSE_UP.set(None);
        scene.as_ref().map_or(Ok(()), |scene| close_up(scene, None))?;
    }
    for bomb in gone {
        bomb.carrot.free();
        // The game would keep each one in its save for good
        if let Some(scene) = scene.as_ref().filter(|scene| scene.world as usize == bomb.world) {
            let all: Obj = its!(scene.world, "_explosiveCarrots")?.get(scene.world);
            its!(all, "Remove", 1)?.call(all, &mut [string(&bomb.id)])?;
        }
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
    let map: Obj = its!(machine, "_stateMap")?.get(machine);
    let count: i32 = its!(map, "_count")?.get(map);
    // A dictionary's entries: a hash and the next one's place, the key, the value
    let entries: *const [Obj; 3] = array_items(its!(map, "_entries")?.get(map));
    let values = (0..count.max(0) as usize).map(|i| unsafe { entries.add(i).read()[2] });
    Ok(values.filter(|state| !state.is_null()).collect())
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
    format!("tokio-{:x}", now.as_nanos())
}
