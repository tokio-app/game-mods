//! What the effects do to the view. The game places the camera anew on every frame, before `turn` runs.
//! While a menu is open the effects step aside.

use super::timed::On;
use std::ptr::null_mut;
use tokio_mod_core::runtime::{arg, field, method, unbox, Method, Obj};
use tokio_mod_core::unity::{self, Quat, Vec3};

/// Where the camera pointed before we turned it, and after: the game may not point it while it's paused.
#[derive(Clone, Copy)]
struct Turned {
    straight: Quat,
    ours: Quat,
}

#[derive(Default)]
pub struct View {
    angles: Vec3,
    turned: Option<Turned>,
    // How far the dizzy view sways, from 0 to 1: it starts and ends gently
    sway: f32,
    // The vault's fog, while it's dark
    fog: Option<Fog>,
}

/// The fog that thickens from `start` to `end` metres away (RenderSettings, with FogMode.Linear).
#[derive(Clone, Copy)]
struct Fog {
    on: bool,
    mode: i32,
    color: [f32; 4],
    start: f32,
    end: f32,
}

const DARK: Fog = Fog { on: true, mode: 1, color: [0.0, 0.0, 0.0, 1.0], start: 0.5, end: 5.0 };

impl Fog {
    fn now() -> Result<Fog, String> {
        fn get<T: Copy>(get: Result<Method, String>) -> Result<T, String> {
            unbox(get?.call(null_mut(), &mut [])?)
        }
        Ok(Fog {
            on: get::<u8>(method!("UnityEngine", "RenderSettings", "get_fog", 0))? != 0,
            mode: get(method!("UnityEngine", "RenderSettings", "get_fogMode", 0))?,
            color: get(method!("UnityEngine", "RenderSettings", "get_fogColor", 0))?,
            start: get(method!("UnityEngine", "RenderSettings", "get_fogStartDistance", 0))?,
            end: get(method!("UnityEngine", "RenderSettings", "get_fogEndDistance", 0))?,
        })
    }

    fn set(mut self) -> Result<(), String> {
        for (set, value) in [
            (method!("UnityEngine", "RenderSettings", "set_fog", 1), arg(&mut self.on)),
            (method!("UnityEngine", "RenderSettings", "set_fogMode", 1), arg(&mut self.mode)),
            (method!("UnityEngine", "RenderSettings", "set_fogColor", 1), arg(&mut self.color)),
            (method!("UnityEngine", "RenderSettings", "set_fogStartDistance", 1), arg(&mut self.start)),
            (method!("UnityEngine", "RenderSettings", "set_fogEndDistance", 1), arg(&mut self.end)),
        ] {
            set?.call(null_mut(), &mut [value])?;
        }
        Ok(())
    }
}

// Seconds the dizzy view takes to start and to end
const EASE: f32 = 0.7;

impl View {
    pub fn idle(&self) -> bool {
        !self.turns() && self.sway <= 0.0 && self.fog.is_none()
    }

    /// Whether the camera has to be turned, or put straight.
    pub fn turns(&self) -> bool {
        self.angles != Vec3::default() || self.turned.is_some()
    }

    pub fn tick(&mut self, on: &On, now: f64, dt: f32, blocked: bool) -> Result<(), String> {
        let on = |id| !blocked && on.is(id);
        let toward = if on("dizzy") { dt / EASE } else { -dt / EASE };
        self.sway = if blocked { 0.0 } else { (self.sway + toward).clamp(0.0, 1.0) };
        self.angles = sway(now).scale(self.sway);
        if on("earthquake") {
            self.angles = self.angles.add(shake(now));
        }
        if on("upside_down") {
            self.angles.z += 180.0;
        }
        self.darken(on("blackout"))
    }

    /// Turns the camera from where the game pointed it.
    pub fn turn(&mut self, player: Obj) -> Result<(), String> {
        let turned = self.turned.take();
        if !unity::alive(player) {
            return Ok(());
        }
        let camera: Obj = field!("Game.Player", "PlayerController", "playerCamera")?.get(player);
        let camera = unity::transform(camera)?;
        let place = method!("UnityEngine", "Transform", "set_localRotation", 1)?;
        let now = || -> Result<Quat, String> {
            unbox(method!("UnityEngine", "Transform", "get_localRotation", 0)?.call(camera, &mut [])?)
        };
        // Still as we left it, the game didn't point it this frame
        let mut straight = now()?;
        if let Some(turned) = turned.filter(|turned| turned.ours == straight) {
            straight = turned.straight;
            place.call(camera, &mut [arg(&mut straight)])?;
        }
        if self.angles != Vec3::default() {
            let Vec3 { mut x, mut y, mut z } = self.angles;
            method!("UnityEngine", "Transform", "Rotate", 3, "Single", "Single", "Single")?
                .call(camera, &mut [arg(&mut x), arg(&mut y), arg(&mut z)])?;
            self.turned = Some(Turned { straight, ours: now()? });
        }
        Ok(())
    }

    /// Black fog close by, instead of the vault's own thin one.
    fn darken(&mut self, dark: bool) -> Result<(), String> {
        if dark && self.fog.is_none() {
            self.fog = Some(Fog::now()?);
            DARK.set()?;
        } else if !dark {
            if let Some(fog) = self.fog.take() {
                fog.set()?;
            }
        }
        Ok(())
    }
}

// Degrees
const SHAKE: f32 = 2.0;

/// An earthquake's shake at a time: a few sines, so it wobbles instead of jumping, within ±SHAKE.
fn shake(t: f64) -> Vec3 {
    let wave = |a: f64, b: f64, phase: f64| ((t * a + phase).sin() * 0.6 + (t * b + phase).sin() * 0.4) as f32;
    Vec3::new(SHAKE * wave(23.0, 37.0, 0.0), SHAKE * wave(29.0, 41.0, 1.0), SHAKE * 0.5 * wave(31.0, 43.0, 2.0))
}

/// The dizzy view at a time: slow, and mostly over to a side.
fn sway(t: f64) -> Vec3 {
    Vec3::new(5.0 * (t * 0.9).sin() as f32, 7.0 * (t * 0.7).sin() as f32, 20.0 * (t * 1.3).sin() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shake_stays_within_its_angle() {
        for i in 0..10_000 {
            let a = shake(f64::from(i) * 0.013);
            assert!(a.x.abs() <= SHAKE && a.y.abs() <= SHAKE && a.z.abs() <= SHAKE * 0.5, "{a:?}");
        }
        assert_ne!(shake(0.5), shake(0.6));
    }
}
