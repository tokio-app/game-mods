//! The fields' own creatures, woken up near the player.

use super::coming::Coming;
use super::{field, its, player, saved, taking, Scene};
use std::cell::{Cell, RefCell};
use tokio_mod_core::protocol::{busy, not_now, Done};
use tokio_mod_core::runtime::{arg, field as class_field, method, string, Class, Obj, Pin};
use tokio_mod_core::unity;

// The game's lists of its creatures by id, the world's and its save's
const LISTS: [(&str, &str); 2] = [("_explosiveCarrots", "ExplosiveCarrots"), ("_mandragoras", "Mandragoras")];

// Seconds between exploding carrots, and how many of ours run after the player at a time
const EVERY: f64 = 0.4;
const CROWD: usize = 10;

thread_local! {
    // Exploding carrots still to come
    static COMING: RefCell<Coming> = const { RefCell::new(Coming::NONE) };
    // The ones we sent
    static BOMBS: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    static MANDRAKES: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    // Mandrakes that appeared and are still to wake up
    static ASLEEP: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
    // Game time the close-up's camera goes off again, while it's on
    static CLOSE_UP: Cell<Option<f32>> = const { Cell::new(None) };
}

/// So many exploding carrots wake up near the player, one after the other, and run after them until they blow
/// up, which throws the player and what they carry.
pub fn exploding_carrots(scene: &Scene, count: i32) -> Done {
    player::near(player::feet(scene.player)?)?.ok_or_else(|| busy("There's no room around the player."))?;
    COMING.with_borrow_mut(|coming| coming.add(scene, count));
    Ok(())
}

/// The next exploding carrot. False when there was no room for it.
fn exploding_carrot(scene: &Scene) -> Result<bool, String> {
    let Some(mut at) = player::near(player::feet(scene.player)?)? else { return Ok(false) };
    let spawn = taking!(scene.world, "Vector3", "String")?;
    let carrot = spawn.call(scene.world, &mut [arg(&mut at), string(&saved::new_id())])?;
    if !unity::alive(carrot) {
        return Ok(false);
    }
    BOMBS.with_borrow_mut(|bombs| bombs.push(Pin::new(carrot)));
    // It sleeps until something hits it
    taking!(carrot, "Single")?.call(carrot, &mut [arg(&mut 1f32)])?;
    Ok(true)
}

/// A mandrake wakes up near the player, screams in their face and runs around until it hides again. Caught,
/// it's worth what the game's others are.
pub fn mandrake(scene: &Scene) -> Done {
    let feet = player::feet(scene.player)?;
    // It lives in one of the areas of a field, and runs through them
    let area = field::area(scene, feet)?.ok_or_else(|| not_now("There's no open field for a mandrake."))?;
    let mut at = player::near(feet)?.ok_or_else(|| busy("There's no room around the player."))?;
    let spawn = taking!(scene.world, "Vector3", "FieldArea", "String")?;
    let mandrake = spawn.call(scene.world, &mut [arg(&mut at), area, string(&saved::new_id())])?;
    if !unity::alive(mandrake) {
        return Err(busy("The game had no mandrake to give."));
    }
    MANDRAKES.with_borrow_mut(|mandrakes| mandrakes.push(Pin::new(mandrake)));
    ASLEEP.with_borrow_mut(|asleep| asleep.push(Pin::new(mandrake)));
    Ok(())
}

// The game's close-up of a mandrake's face lasts a second, and the way back to the player's own view less
const CLOSE_UP_LASTS: f32 = 2.5;

/// Drops the ones that are gone from a list of ours. Whether any was.
fn fewer(sent: &'static std::thread::LocalKey<RefCell<Vec<Pin>>>) -> bool {
    let (there, gone): (Vec<Pin>, Vec<Pin>) = sent.take().into_iter().partition(|sent| unity::alive(sent.get()));
    sent.set(there);
    let any = !gone.is_empty();
    gone.into_iter().for_each(Pin::free);
    any
}

/// No more exploding carrots come.
pub fn stop() {
    COMING.take();
}

/// On every frame: sends the next exploding carrot, wakes the mandrakes that just appeared, and forgets the
/// ones of ours that are gone.
pub fn tick() -> Result<(), String> {
    let asleep = ASLEEP.take();
    let fewer = fewer(&BOMBS) | fewer(&MANDRAKES);
    let over = CLOSE_UP.get().is_some_and(|ends| unity::time().is_ok_and(|now| now >= ends));
    let coming = !COMING.with_borrow(Coming::idle) && BOMBS.with_borrow(Vec::len) < CROWD;
    if asleep.is_empty() && !fewer && !over && !coming {
        return Ok(());
    }
    let scene = Scene::find()?;
    if let Some(scene) = scene.as_ref().filter(|_| coming) {
        if COMING.with_borrow_mut(|coming| coming.due(scene, EVERY))? && !exploding_carrot(scene)? {
            COMING.with_borrow_mut(Coming::later);
        }
    }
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
    for (here, kept) in LISTS {
        let (here, kept) = (saved::inside(scene.world, here)?, saved::list(scene, kept)?);
        let mut there = Vec::new();
        for [_, id, creature] in saved::entries(here)? {
            match saved::ours(id) {
                Some(id) if unity::alive(creature) => there.push(id),
                Some(_) => saved::remove(here, id)?,
                None => {}
            }
        }
        for [_, id, _] in saved::entries(kept)? {
            if saved::ours(id).is_some_and(|id| !there.contains(&id)) {
                saved::remove(kept, id)?;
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
    let states = saved::entries(its!(machine, "_stateMap")?.get(machine))?;
    Ok(states.into_iter().map(|[_, _, state]| state).filter(|state| !state.is_null()).collect())
}
