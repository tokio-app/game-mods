//! What the effects do to the view. The game places the camera on every frame, and this runs right before it's drawn.

use super::timed::On;
use std::ptr::null_mut;
use tokio_mod_core::runtime::{arg, field, method, unbox, Obj};
use tokio_mod_core::unity::{self, Quat, Vec3};

/// Something of the camera's before we changed it, and after: the game may not place it on a frame.
#[derive(Clone, Copy)]
struct Changed<T> {
    own: T,
    ours: T,
}

#[derive(Default)]
pub struct View {
    turned: Option<Changed<Quat>>,
    lens: Option<Changed<f32>>,
    // How far the dizzy view sways, from 0 to 1: it starts and ends gently
    sway: f32,
    // What there was before our fog, all over and behind the camera
    fog: Option<Changed<Fog>>,
    behind: Option<Behind>,
    sunset: bool,
    // Whether we hid the game's own pieces of the screen
    hidden: bool,
}

/// What hides what's far away. The sea has a fog of its own.
#[derive(Clone, Copy, PartialEq)]
struct Fog {
    thick: f32,
    color: [f32; 4],
}

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
// Nothing shows a few metres away
const DARK: Fog = Fog { thick: 0.4, color: BLACK };
const MIST: Fog = Fog { thick: 0.13, color: [0.72, 0.77, 0.8, 1.0] };

impl Fog {
    fn now() -> Result<Fog, String> {
        let thick = method!("UnityEngine", "RenderSettings", "get_fogDensity", 0)?.call(null_mut(), &mut [])?;
        let color = method!("UnityEngine", "RenderSettings", "get_fogColor", 0)?.call(null_mut(), &mut [])?;
        Ok(Fog { thick: unbox(thick)?, color: unbox(color)? })
    }

    fn set(mut self) -> Result<(), String> {
        method!("UnityEngine", "RenderSettings", "set_fogDensity", 1)?.call(null_mut(), &mut [arg(&mut self.thick)])?;
        method!("UnityEngine", "RenderSettings", "set_fogColor", 1)?.call(null_mut(), &mut [arg(&mut self.color)])?;
        Ok(())
    }
}

/// What the camera shows behind everything: the sky, or a plain color.
#[derive(Clone, Copy)]
struct Behind {
    clear: i32,
    color: [f32; 4],
}

// CameraClearFlags
const SOLID_COLOR: i32 = 2;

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
        self.turned.is_none()
            && self.lens.is_none()
            && self.sway <= 0.0
            && self.fog.is_none()
            && self.behind.is_none()
            && !self.sunset
            && !self.hidden
    }

    pub fn tick(&mut self, on: &On, now: f64, dt: f32) -> Result<(), String> {
        self.sway = (self.sway + if on.is("dizzy") { dt / EASE } else { -dt / EASE }).clamp(0.0, 1.0);
        let mut angles = sway(now).scale(self.sway);
        if on.is("earthquake") {
            angles = angles.add(shake(now));
        }
        if on.is("upside_down") {
            angles.z += 180.0;
        }
        self.redden(on.is("sunset"))?;
        // The dark hides the mist too
        let fog = [("blackout", DARK), ("fog", MIST)].into_iter().find(|(id, _)| on.is(id));
        self.cover(fog.map(|(_, fog)| fog))?;
        self.hide(on.is("hide_hud"))?;
        let camera: Obj = field!("", "GameInfo", "<CurCamera>k__BackingField")?.get_static();
        if !unity::alive(camera) {
            (self.turned, self.lens, self.behind) = (None, None, None);
            return Ok(());
        }
        self.turn(unity::transform(camera)?, angles)?;
        self.zoom(camera, on.is("tunnel_vision"))?;
        self.sky(camera)
    }

    fn turn(&mut self, camera: Obj, angles: Vec3) -> Result<(), String> {
        let before = self.turned.take();
        if before.is_none() && angles == Vec3::default() {
            return Ok(());
        }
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
        if angles != Vec3::default() {
            place.call(camera, &mut [arg(&mut own.then(Quat::euler(angles)))])?;
            // What reads back, to know it again: Unity rounds a rotation a little on its way in
            self.turned = Some(Changed { own, ours: now()? });
        }
        Ok(())
    }

    fn zoom(&mut self, camera: Obj, narrow: bool) -> Result<(), String> {
        let before = self.lens.take();
        if !narrow && before.is_none() {
            return Ok(());
        }
        let now: f32 = unbox(method!("UnityEngine", "Camera", "get_fieldOfView", 0)?.call(camera, &mut [])?)?;
        let own = before.filter(|before| before.ours == now).map_or(now, |before| before.own);
        let mut ours = if narrow { own * NARROW } else { own };
        method!("UnityEngine", "Camera", "set_fieldOfView", 1)?.call(camera, &mut [arg(&mut ours)])?;
        self.lens = narrow.then_some(Changed { own, ours });
        Ok(())
    }

    /// Fog all over, on every frame: the game writes its own when the player goes under water or comes up.
    fn cover(&mut self, fog: Option<Fog>) -> Result<(), String> {
        let before = self.fog.take();
        if fog.is_none() && before.is_none() {
            return Ok(());
        }
        let now = Fog::now()?;
        let own = before.filter(|before| before.ours == now).map_or(now, |before| before.own);
        fog.unwrap_or(own).set()?;
        self.fog = if fog.is_some() { Some(Changed { own, ours: Fog::now()? }) } else { None };
        // It doesn't cover the clouds
        let light: Obj = field!("", "ShaderManager", "_instance")?.get_static();
        if unity::alive(light) && before.is_some() != fog.is_some() {
            let clouds: Obj = field!("", "ShaderManager", "_cloudHolder")?.get(light);
            unity::set_active(unity::game_object(clouds)?, fog.is_none())?;
        }
        Ok(())
    }

    /// Nor does it cover the sky: the fog's own color goes there.
    fn sky(&mut self, camera: Obj) -> Result<(), String> {
        if let Some(fog) = self.fog {
            if self.behind.is_none() {
                self.behind = Some(Behind::now(camera)?);
            }
            Behind { clear: SOLID_COLOR, color: fog.ours.color }.set(camera)?;
        } else if let Some(behind) = self.behind.take() {
            behind.set(camera)?;
        }
        Ok(())
    }

    /// The game's own pieces of the screen. Ours stay.
    fn hide(&mut self, mut hide: bool) -> Result<(), String> {
        if hide || self.hidden {
            let hidden = field!("", "PlayerUI", "<UIDisabled>k__BackingField")?.get_static::<u8>() != 0;
            if hidden != hide {
                method!("", "PlayerUI", "ToggleUIDisabled", 1)?.call(null_mut(), &mut [arg(&mut hide)])?;
            }
            self.hidden = hide;
        }
        Ok(())
    }

    /// The game's own sunset, from its ending.
    fn redden(&mut self, mut sunset: bool) -> Result<(), String> {
        if self.sunset != sunset {
            self.sunset = sunset;
            method!("", "ShaderManager", "ToggleSunset", 1)?.call(null_mut(), &mut [arg(&mut sunset)])?;
        }
        Ok(())
    }

    /// The game is over: its light isn't its own, so it's put back all the same.
    pub fn end(mut self) -> Result<(), String> {
        // The game shows its own screen again by itself
        self.redden(false).and(self.cover(None))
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
