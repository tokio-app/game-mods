//! What the effects do to the view. Cinemachine places the camera anew on every frame, before `late`
//! runs. While a menu is open the effects step aside.

use super::timed::On;
use tokio_mod_core::runtime::{arg, array_get, array_len, class, field, method, unbox, Class, Obj, Pin};
use tokio_mod_core::unity::{self, Quat, Vec3};

/// Something of the camera's before we changed it, and after: Cinemachine may not place it on a frame.
#[derive(Clone, Copy)]
struct Changed<T> {
    own: T,
    ours: T,
}

#[derive(Default)]
pub struct View {
    angles: Vec3,
    turned: Option<Changed<Quat>>,
    narrow: bool,
    lens: Option<Changed<f32>>,
    // How far the dizzy view sways, from 0 to 1: it starts and ends gently
    sway: f32,
    // What there was before the dark: the lighting, and behind the camera
    dark: Option<Dark>,
    behind: Option<Behind>,
}

/// The dark: what the game's own lighting (EnvironmentLighting, in each of its volumes) had before it.
/// The game sets its fog and its sun from there on every frame, so Unity's own settings change nothing.
struct Dark(Vec<(Pin, Was)>);

/// A number or a color of the lighting's, as it was.
enum Was {
    Number(f32),
    Color([f32; 4]),
}

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
// So thick that nothing shows a few metres away. The game's caves have 0.04
const FOG: f32 = 0.35;

impl Dark {
    fn fall() -> Result<Dark, String> {
        let lights = unity::find_all(class!("QuadrillionCarrots.Rendering", "EnvironmentLighting")?)?;
        let mut was = Vec::new();
        for light in 0..array_len(lights) {
            let light = array_get(lights, light);
            for (field, dark) in [
                (field!("QuadrillionCarrots.Rendering", "EnvironmentLighting", "FogDensity")?, FOG),
                (field!("QuadrillionCarrots.Rendering", "EnvironmentLighting", "SunIntensity")?, 0.0),
                (field!("QuadrillionCarrots.Rendering", "EnvironmentLighting", "ReflectionIntensity")?, 0.0),
            ] {
                let number: Obj = field.get(light);
                let value = Class::of(number).field("m_Value")?;
                was.push((Pin::new(number), Was::Number(value.get(number))));
                value.set(number, dark);
            }
            let color: Obj = field!("QuadrillionCarrots.Rendering", "EnvironmentLighting", "FogColor")?.get(light);
            let value = Class::of(color).field("m_Value")?;
            was.push((Pin::new(color), Was::Color(value.get(color))));
            value.set(color, BLACK);
        }
        if was.is_empty() {
            return Err("The game has no lighting to darken".into());
        }
        Ok(Dark(was))
    }

    fn lift(self) -> Result<(), String> {
        for (pin, was) in self.0 {
            let of = pin.get();
            if !of.is_null() {
                let value = Class::of(of).field("m_Value")?;
                match was {
                    Was::Number(number) => value.set(of, number),
                    Was::Color(color) => value.set(of, color),
                }
            }
            pin.free();
        }
        Ok(())
    }
}

/// What the camera shows behind everything: the sky, or a plain color.
#[derive(Clone, Copy)]
struct Behind {
    clear: i32,
    color: [f32; 4],
}

// CameraClearFlags.SolidColor
const NO_SKY: Behind = Behind { clear: 2, color: BLACK };

impl Behind {
    fn now(camera: Obj) -> Result<Behind, String> {
        Ok(Behind {
            clear: unbox(method!("UnityEngine", "Camera", "get_clearFlags", 0)?.call(camera, &mut [])?)?,
            color: unbox(method!("UnityEngine", "Camera", "get_backgroundColor", 0)?.call(camera, &mut [])?)?,
        })
    }

    fn set(mut self, camera: Obj) -> Result<(), String> {
        method!("UnityEngine", "Camera", "set_clearFlags", 1)?.call(camera, &mut [arg(&mut self.clear)])?;
        method!("UnityEngine", "Camera", "set_backgroundColor", 1)?.call(camera, &mut [arg(&mut self.color)])?;
        Ok(())
    }
}

// Seconds the dizzy view takes to start and to end
const EASE: f32 = 0.7;
// How much of its width the view keeps, narrowed
const NARROW: f32 = 0.35;

impl View {
    pub fn idle(&self) -> bool {
        self.angles == Vec3::default()
            && self.turned.is_none()
            && !self.narrow
            && self.lens.is_none()
            && self.sway <= 0.0
            && self.dark.is_none()
            && self.behind.is_none()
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
        self.narrow = on("tunnel_vision");
        self.darken(on("blackout"))
    }

    /// Changes the camera from how the game placed it.
    pub fn late(&mut self) -> Result<(), String> {
        let (turned, lens) = (self.turned.take(), self.lens.take());
        let camera: Obj = field!("QuadrillionCarrots", "Game", "<Camera>k__BackingField")?.get_static();
        if !unity::alive(camera) {
            return Ok(());
        }
        self.turn(unity::transform(camera)?, turned)?;
        self.zoom(camera, lens)?;
        self.sky(camera)
    }

    fn turn(&mut self, camera: Obj, before: Option<Changed<Quat>>) -> Result<(), String> {
        let place = method!("UnityEngine", "Transform", "set_localRotation", 1)?;
        let now = || -> Result<Quat, String> {
            unbox(method!("UnityEngine", "Transform", "get_localRotation", 0)?.call(camera, &mut [])?)
        };
        // Still as we left it, the game didn't place it this frame
        let mut own = now()?;
        if let Some(before) = before.filter(|before| before.ours == own) {
            own = before.own;
            place.call(camera, &mut [arg(&mut own)])?;
        }
        if self.angles != Vec3::default() {
            place.call(camera, &mut [arg(&mut own.then(Quat::euler(self.angles)))])?;
            // What reads back, to know it again: Unity rounds a rotation a little on its way in
            self.turned = Some(Changed { own, ours: now()? });
        }
        Ok(())
    }

    fn zoom(&mut self, camera: Obj, before: Option<Changed<f32>>) -> Result<(), String> {
        if !self.narrow && before.is_none() {
            return Ok(());
        }
        let now: f32 = unbox(method!("UnityEngine", "Camera", "get_fieldOfView", 0)?.call(camera, &mut [])?)?;
        let own = before.filter(|before| before.ours == now).map_or(now, |before| before.own);
        let mut ours = if self.narrow { own * NARROW } else { own };
        method!("UnityEngine", "Camera", "set_fieldOfView", 1)?.call(camera, &mut [arg(&mut ours)])?;
        self.lens = self.narrow.then_some(Changed { own, ours });
        Ok(())
    }

    /// No sun, and black fog close by.
    fn darken(&mut self, dark: bool) -> Result<(), String> {
        if dark && self.dark.is_none() {
            self.dark = Some(Dark::fall()?);
        } else if !dark {
            if let Some(dark) = self.dark.take() {
                dark.lift()?;
            }
        }
        Ok(())
    }

    /// No sky either while it's dark: no fog covers it.
    fn sky(&mut self, camera: Obj) -> Result<(), String> {
        if self.dark.is_some() && self.behind.is_none() {
            self.behind = Some(Behind::now(camera)?);
            NO_SKY.set(camera)?;
        } else if self.dark.is_none() {
            if let Some(behind) = self.behind.take() {
                behind.set(camera)?;
            }
        }
        Ok(())
    }

    /// The world is gone: the lighting isn't its own, so it's put back all the same.
    pub fn end(mut self) -> Result<(), String> {
        self.darken(false)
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
