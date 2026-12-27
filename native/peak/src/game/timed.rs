//! The effects the mod times itself: slow legs, reversed keys, the view upside down or narrow, the
//! skeleton. One sent while it runs adds its seconds. They run on game time, so a pause holds them,
//! and end early when the scout is gone, so nothing stays on after the climb.

use super::Me;
use std::cell::RefCell;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{not_now, Done};
use tokio_mod_core::runtime::{arg, class, field, method, unbox_bool, Obj, Pin};
use tokio_mod_core::timer::Timer;
use tokio_mod_core::unity;

// Taken from the speeds, which are 1 without the game's own boosts, and given back at the end
const SLOW: f32 = 0.5;
const NARROW_VIEW: f32 = 25.0;

#[derive(Default)]
struct Effects {
    // The Character they're on, compared only: the next climb has another
    scout: usize,
    slow: Timer,
    reverse: Timer,
    upside_down: Timer,
    narrow: Timer,
    skeleton: Timer,
    keys: Option<Keys>,
}

impl Effects {
    fn idle(&self) -> bool {
        ![&self.slow, &self.reverse, &self.upside_down, &self.narrow, &self.skeleton].iter().any(|t| t.on())
    }
}

thread_local! {
    static ON: RefCell<Effects> = RefCell::default();
}

/// What's on, and the seconds it has left.
pub fn running(now: f64) -> Vec<(&'static str, Left)> {
    ON.with_borrow(|on| {
        let all = [
            ("slow", &on.slow),
            ("reverse_controls", &on.reverse),
            ("upside_down", &on.upside_down),
            ("tunnel_vision", &on.narrow),
            ("skeleton", &on.skeleton),
        ];
        all.into_iter().filter_map(|(id, timer)| Some((id, Left::Seconds(timer.left(now)?)))).collect()
    })
}

/// Adds the seconds to one effect's timer. Says whether it was on: one that ran out this frame still
/// is until the tick ends it, and mustn't be put on twice.
fn start(me: &Me, seconds: i32, timer: fn(&mut Effects) -> &mut Timer) -> Result<bool, String> {
    let now = f64::from(unity::time()?);
    if ON.with_borrow(|on| on.scout != me.character as usize) {
        forget()?;
        ON.with_borrow_mut(|on| on.scout = me.character as usize);
    }
    Ok(ON.with_borrow_mut(|on| {
        let was_on = timer(on).on();
        timer(on).add(now, f64::from(seconds));
        was_on
    }))
}

/// Drops the effects of a scout who's gone. Only the keys outlive them.
fn forget() -> Result<(), String> {
    if let Some(keys) = ON.take().keys {
        keys.restore()?;
    }
    Ok(())
}

pub fn slow(me: &Me, seconds: i32) -> Done {
    if !start(me, seconds, |on| &mut on.slow)? {
        speed(me, -SLOW)?;
    }
    Ok(())
}

fn speed(me: &Me, change: f32) -> Result<(), String> {
    for (part, component, speed) in [
        ("movement", class!("", "CharacterMovement")?, "movementModifier"),
        ("climbing", class!("", "CharacterClimbing")?, "climbSpeedMod"),
        ("ropeHandling", class!("", "CharacterRopeHandling")?, "climbSpeedMod"),
        ("vineClimbing", class!("", "CharacterVineClimbing")?, "climbSpeedMod"),
    ] {
        let part = me.part(class!("", "Character/CharacterRefs")?.field(part))?;
        let speed = component.field(speed)?;
        speed.set(part, speed.get::<f32>(part) + change);
    }
    Ok(())
}

/// The four movement keys' actions, which CharacterInput reads from static fields.
struct Keys([Pin; 4]);

const KEYS: [&str; 4] = ["action_moveForward", "action_moveBackward", "action_moveLeft", "action_moveRight"];
// Which key each field gets while they're reversed
const REVERSED: [usize; 4] = [1, 0, 3, 2];

impl Keys {
    fn reverse() -> Result<Keys, String> {
        let input = class!("", "CharacterInput")?;
        let mut keys = [std::ptr::null_mut(); 4];
        for (key, name) in keys.iter_mut().zip(KEYS) {
            *key = input.field(name)?.get_static::<Obj>();
        }
        for (name, other) in KEYS.iter().zip(REVERSED) {
            input.field(name)?.set_static(keys[other]);
        }
        Ok(Keys(keys.map(Pin::new)))
    }

    /// Puts them back, unless the game has set them again since.
    fn restore(self) -> Result<(), String> {
        let input = class!("", "CharacterInput")?;
        let ours = input.field(KEYS[0])?.get_static::<Obj>() == self.0[REVERSED[0]].get();
        for (name, key) in KEYS.iter().zip(self.0) {
            if ours {
                input.field(name)?.set_static(key.get());
            }
            key.free();
        }
        Ok(())
    }
}

/// Forward is back and left is right, for the keyboard.
pub fn reverse_controls(me: &Me, seconds: i32) -> Done {
    if !start(me, seconds, |on| &mut on.reverse)? {
        let keys = Keys::reverse()?;
        ON.with_borrow_mut(|on| on.keys = Some(keys));
    }
    Ok(())
}

pub fn upside_down(me: &Me, seconds: i32) -> Done {
    start(me, seconds, |on| &mut on.upside_down)?;
    Ok(())
}

pub fn tunnel_vision(me: &Me, seconds: i32) -> Done {
    start(me, seconds, |on| &mut on.narrow)?;
    Ok(())
}

fn is_skeleton(me: &Me) -> Result<bool, String> {
    unbox_bool(method!("", "CharacterData", "get_isSkeleton", 0)?.call(me.data, &mut [])?)
}

fn set_skeleton(me: &Me, mut on: bool) -> Result<(), String> {
    method!("", "CharacterData", "SetSkeleton", 1)?.call(me.data, &mut [arg(&mut on)])?;
    Ok(())
}

/// The Book of Bones, for a while.
pub fn skeleton(me: &Me, seconds: i32) -> Done {
    if !ON.with_borrow(|on| on.skeleton.on()) && is_skeleton(me)? {
        return Err(not_now("The player is a skeleton already."));
    }
    if !start(me, seconds, |on| &mut on.skeleton)? {
        set_skeleton(me, true)?;
    }
    Ok(())
}

pub fn tick() -> Result<(), String> {
    if ON.with_borrow(Effects::idle) {
        return Ok(());
    }
    let character: Obj = field!("", "Character", "localCharacter")?.get_static();
    if !unity::alive(character) || ON.with_borrow(|on| on.scout != character as usize) {
        return forget();
    }
    let me = Me::of(character)?;
    let now = f64::from(unity::time()?);
    let (slow_ended, skeleton_ended, keys, upside_down, narrow) = ON.with_borrow_mut(|on| {
        let keys = if on.reverse.ended(now) { on.keys.take() } else { None };
        // Ending them is all these two need
        on.upside_down.ended(now);
        on.narrow.ended(now);
        (on.slow.ended(now), on.skeleton.ended(now), keys, on.upside_down.on(), on.narrow.on())
    });
    if let Some(keys) = keys {
        keys.restore()?;
    }
    if slow_ended {
        speed(&me, SLOW)?;
    }
    if skeleton_ended && is_skeleton(&me)? {
        set_skeleton(&me, false)?;
    }
    if upside_down || narrow {
        view(upside_down, narrow)?;
    }
    Ok(())
}

/// Changes the view just before it's drawn. The game places the camera anew on every frame.
fn view(upside_down: bool, narrow: bool) -> Result<(), String> {
    let main: Obj = field!("", "MainCamera", "instance")?.get_static();
    if !unity::alive(main) {
        return Ok(());
    }
    if upside_down {
        let (mut x, mut y, mut z) = (0f32, 0f32, 180f32);
        method!("UnityEngine", "Transform", "Rotate", 3, "Single", "Single", "Single")?
            .call(unity::transform(main)?, &mut [arg(&mut x), arg(&mut y), arg(&mut z)])?;
    }
    if narrow {
        let camera: Obj = field!("", "MainCamera", "cam")?.get(main);
        let mut degrees = NARROW_VIEW;
        method!("UnityEngine", "Camera", "set_fieldOfView", 1)?.call(camera, &mut [arg(&mut degrees)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversed_keys_swap_in_pairs() {
        for (key, other) in REVERSED.iter().enumerate() {
            assert_eq!(REVERSED[*other], key);
            assert_ne!(*other, key);
        }
    }
}
