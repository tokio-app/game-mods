//! What the effects do to the view, just before each frame is drawn. The game places the camera anew
//! on every frame of play, and not while a menu, the lift or the ending has the player: the effects
//! step aside then, and put the view straight once.

use super::timed::On;
use super::Scene;
use std::ptr::null_mut;
use tokio_mod_core::runtime::{arg, field, method, unbox, Method};
use tokio_mod_core::unity::{self, Vec3, UP};

#[derive(Default)]
pub struct View {
    turned: bool,
    narrowed: bool,
    // How far the dizzy view sways, from 0 to 1: it starts and ends gently
    sway: f32,
    // The vault's fog, while it's dark
    fog: Option<Fog>,
    rumble: f64,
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

const NARROW: f32 = 25.0;
// Seconds the dizzy view takes to start and to end
const EASE: f32 = 0.7;

impl View {
    pub fn idle(&self) -> bool {
        !self.turned && !self.narrowed && self.sway <= 0.0 && self.fog.is_none()
    }

    pub fn tick(&mut self, scene: &Scene, on: &On, now: f64, dt: f32, blocked: bool) -> Result<(), String> {
        let on = |id| !blocked && on.is(id);
        let toward = if on("dizzy") { dt / EASE } else { -dt / EASE };
        self.sway = if blocked { 0.0 } else { (self.sway + toward).clamp(0.0, 1.0) };
        let mut angles = sway(now).scale(self.sway);
        if on("earthquake") {
            angles = angles.add(shake(now));
            self.rumble(scene, now)?;
        }
        if on("upside_down") {
            angles.z += 180.0;
        }
        self.turn(scene, angles)?;
        self.narrow(scene, on("tunnel_vision"))?;
        self.darken(on("blackout"))
    }

    /// Turns the view from where the player looks, or puts it straight.
    fn turn(&mut self, scene: &Scene, angles: Vec3) -> Result<(), String> {
        let turn = angles != Vec3::default();
        if turn || self.turned {
            let pitch: f32 = field!("GoldDigger", "FirstPersonController", "_pitch")?.get(scene.movement);
            let mut angles = angles.add(Vec3::new(pitch, 0.0, 0.0));
            method!("UnityEngine", "Transform", "set_localEulerAngles", 1)?
                .call(unity::transform(scene.camera)?, &mut [arg(&mut angles)])?;
        }
        self.turned = turn;
        Ok(())
    }

    /// Through the camera's projection: the game itself keeps and restores its field of view.
    fn narrow(&mut self, scene: &Scene, narrow: bool) -> Result<(), String> {
        if narrow {
            let get = |get: Result<Method, String>| unbox::<f32>(get?.call(scene.camera, &mut [])?);
            let mut aspect = get(method!("UnityEngine", "Camera", "get_aspect", 0))?;
            let mut near = get(method!("UnityEngine", "Camera", "get_nearClipPlane", 0))?;
            let mut far = get(method!("UnityEngine", "Camera", "get_farClipPlane", 0))?;
            let mut degrees = NARROW;
            let mut args = [arg(&mut degrees), arg(&mut aspect), arg(&mut near), arg(&mut far)];
            let mut projection: [f32; 16] =
                unbox(method!("UnityEngine", "Matrix4x4", "Perspective", 4)?.call(null_mut(), &mut args)?)?;
            method!("UnityEngine", "Camera", "set_projectionMatrix", 1)?
                .call(scene.camera, &mut [arg(&mut projection)])?;
        } else if self.narrowed {
            method!("UnityEngine", "Camera", "ResetProjectionMatrix", 0)?.call(scene.camera, &mut [])?;
        }
        self.narrowed = narrow;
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

    /// The coins around the player slide, with the sound of it now and then.
    fn rumble(&mut self, scene: &Scene, now: f64) -> Result<(), String> {
        let pile = method!("GoldDigger", "CoinFieldManager", "get_Granular", 0)?.call(scene.pile()?, &mut [])?;
        if !unity::alive(pile) {
            return Ok(());
        }
        let at = unity::position(unity::transform(scene.movement)?)?;
        for _ in 0..SLIDES {
            let (x, z) = unity::inside_unit_circle();
            let mut at = at.add(Vec3::new(x, 0.0, z).scale(AROUND)).sub(UP.scale(0.3));
            let mut coins = 3i32;
            method!("GoldDigger", "GranularCoinPile", "Agitate", 2)?
                .call(pile, &mut [arg(&mut at), arg(&mut coins)])?;
        }
        if now >= self.rumble {
            self.rumble = now + RUMBLE;
            let mut speed = 4f32;
            method!("GoldDigger", "GameAudio", "PlayPileImpact", 1)?.call(scene.audio()?, &mut [arg(&mut speed)])?;
        }
        Ok(())
    }
}

// Places that slide on each frame of an earthquake, within so many metres, and the seconds between sounds
const SLIDES: u32 = 8;
const AROUND: f32 = 7.0;
const RUMBLE: f64 = 0.5;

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
