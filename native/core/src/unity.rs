//! Unity's calls the actions share, and the little vector math they need, done here rather than
//! through the engine.

use crate::protocol::{not_in_game, Reply};
use crate::runtime::{arg, field, find_class, method, read_string, unbox, unbox_bool, Class, Obj, Pin};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

// Plain methods: the actions chain them (`a.add(b).scale(k)`) without importing std::ops
#[allow(clippy::should_implement_trait)]
impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    pub fn scale(self, k: f32) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }

    pub fn sqr_len(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    // As Unity's: zero for a vector too short to point anywhere
    pub fn normalized(self) -> Vec3 {
        let len = self.sqr_len().sqrt();
        if len > 1e-5 {
            self.scale(1.0 / len)
        } else {
            Vec3::default()
        }
    }

    /// Level with the floor, of length 1; forward when it points straight up or down.
    pub fn flat(self) -> Vec3 {
        let d = Vec3::new(self.x, 0.0, self.z);
        if d.sqr_len() < 0.001 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            d.normalized()
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Quat = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    /// Facing along a level direction, as Quaternion.LookRotation with up being up.
    pub fn look_flat(d: Vec3) -> Quat {
        let half = d.x.atan2(d.z) / 2.0;
        Quat { x: 0.0, y: half.sin(), z: 0.0, w: half.cos() }
    }

    /// Unity's Quaternion.Euler, in degrees: around z, then x, then y.
    pub fn euler(angles: Vec3) -> Quat {
        let half = |degrees: f32| (degrees.to_radians() / 2.0).sin_cos();
        let ((sx, cx), (sy, cy), (sz, cz)) = (half(angles.x), half(angles.y), half(angles.z));
        let around = |x, y, z, w| Quat { x, y, z, w };
        around(0.0, sy, 0.0, cy).then(around(sx, 0.0, 0.0, cx)).then(around(0.0, 0.0, sz, cz))
    }

    /// This turn with another one inside it: `self * inner`, as Transform.Rotate turns something by
    /// `inner` on its own axes.
    pub fn then(self, inner: Quat) -> Quat {
        let (a, b) = (self, inner);
        Quat {
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y + a.y * b.w + a.z * b.x - a.x * b.z,
            z: a.w * b.z + a.z * b.w + a.x * b.y - a.y * b.x,
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        }
    }
}

/// Whether a Unity object is there and not destroyed (what `!= null` means for one in C#).
pub fn alive(obj: Obj) -> bool {
    if obj.is_null() {
        return false;
    }
    match field!("UnityEngine", "Object", "m_CachedPtr") {
        Ok(native) => native.get::<usize>(obj) != 0,
        Err(_) => true,
    }
}

/// A game service, found as a MonoBehaviour in the scene: `not_in_game` when it isn't there.
pub fn service(class: Result<Class, String>) -> Result<Obj, Reply> {
    let class = class?;
    let found = find_any(class)?;
    if alive(found) {
        Ok(found)
    } else {
        Err(not_in_game(&class.name()))
    }
}

// How long after a search that found nothing the next one goes
const AGAIN: Duration = Duration::from_millis(250);

/// The scene's one object of a type, or null. Unity goes through every object there is to find it, 4 ms in Playrooms, so
/// the last one found is kept while it's there and active.
pub fn find_any(class: Class) -> Result<Obj, String> {
    thread_local! {
        // Or when there was none
        static FOUND: RefCell<HashMap<Class, Result<Pin, Instant>>> = RefCell::default();
    }
    let last = FOUND.with_borrow(|found| match found.get(&class) {
        Some(Ok(last)) => Some(last.get()).filter(|last| alive(*last)),
        Some(Err(none)) => (none.elapsed() < AGAIN).then_some(null_mut()),
        None => None,
    });
    if let Some(last) = last {
        if last.is_null() || is_active(game_object(last)?)? {
            return Ok(last);
        }
    }
    let found = method!("UnityEngine", "Object", "FindAnyObjectByType", 1, "System.Type")?
        .call(null_mut(), &mut [class.type_object()])?;
    let now = if alive(found) { Ok(Pin::new(found)) } else { Err(Instant::now()) };
    if let Some(Ok(old)) = FOUND.with_borrow_mut(|all| all.insert(class, now)) {
        old.free();
    }
    Ok(found)
}

/// Every object of a type that Unity has loaded, in scenes or not (prefabs), as a managed array.
pub fn find_all(class: Class) -> Result<Obj, String> {
    method!("UnityEngine", "Resources", "FindObjectsOfTypeAll", 1)?.call(null_mut(), &mut [class.type_object()])
}

/// Has Unity call `tick` on the main thread once a frame from now on, before it renders, menus and
/// loading screens included. Mono only: the delegate wraps the native function
/// (Marshal.GetDelegateForFunctionPointer).
///
/// It registers with BeforeRenderHelper, all that Application.onBeforeRender does. BepInEx 5 starts
/// its plugins in Application's static constructor, so using Application here, before Unity is
/// ready, would start them too early.
pub fn call_each_frame(tick: unsafe extern "system" fn()) -> Result<(), String> {
    let action = find_class("UnityEngine.Events", "UnityAction")?;
    let mut function = tick as usize;
    let delegate = method!(
        "System.Runtime.InteropServices",
        "Marshal",
        "GetDelegateForFunctionPointer",
        2,
        "IntPtr",
        "System.Type"
    )?
    .call(null_mut(), &mut [arg(&mut function), action.type_object()])?;
    method!("UnityEngine", "BeforeRenderHelper", "RegisterCallback", 1)?.call(null_mut(), &mut [delegate])?;
    // The event holds it too; the handle, never freed, makes sure the collector never takes it
    Pin::new(delegate);
    Ok(())
}

/// The main camera's transform; none at the main menu or while loading.
pub fn camera_transform() -> Result<Option<Obj>, String> {
    let camera = method!("UnityEngine", "Camera", "get_main", 0)?.call(null_mut(), &mut [])?;
    if !alive(camera) {
        return Ok(None);
    }
    transform(camera).map(Some)
}

pub fn transform(component: Obj) -> Result<Obj, String> {
    method!("UnityEngine", "Component", "get_transform", 0)?.call(component, &mut [])
}

pub fn game_object(component: Obj) -> Result<Obj, String> {
    method!("UnityEngine", "Component", "get_gameObject", 0)?.call(component, &mut [])
}

/// A game object's component of a class, or null.
pub fn get_component(game_object: Obj, class: Class) -> Result<Obj, String> {
    method!("UnityEngine", "GameObject", "GetComponent", 1, "System.Type")?
        .call(game_object, &mut [class.type_object()])
}

pub fn position(transform: Obj) -> Result<Vec3, String> {
    unbox(method!("UnityEngine", "Transform", "get_position", 0)?.call(transform, &mut [])?)
}

pub fn forward(transform: Obj) -> Result<Vec3, String> {
    unbox(method!("UnityEngine", "Transform", "get_forward", 0)?.call(transform, &mut [])?)
}

/// Whether a component is in a scene: a prefab asset's scene handle is 0.
pub fn in_scene(component: Obj) -> Result<bool, String> {
    let scene = method!("UnityEngine", "GameObject", "get_scene", 0)?.call(game_object(component)?, &mut [])?;
    Ok(unbox::<i32>(scene)? != 0)
}

/// Whether an object shows: it's on, and so is all it's under.
pub fn is_active(game_object: Obj) -> Result<bool, String> {
    unbox_bool(method!("UnityEngine", "GameObject", "get_activeInHierarchy", 0)?.call(game_object, &mut [])?)
}

pub fn set_active(game_object: Obj, mut active: bool) -> Result<(), String> {
    method!("UnityEngine", "GameObject", "SetActive", 1)?.call(game_object, &mut [arg(&mut active)])?;
    Ok(())
}

/// Game time in seconds (Time.time), which a pause holds.
pub fn time() -> Result<f32, String> {
    unbox(method!("UnityEngine", "Time", "get_time", 0)?.call(null_mut(), &mut [])?)
}

/// Whether the game stopped its time, as a pause does.
pub fn paused() -> Result<bool, String> {
    let scale: f32 = unbox(method!("UnityEngine", "Time", "get_timeScale", 0)?.call(null_mut(), &mut [])?)?;
    Ok(scale <= 0.0)
}

/// Physics.DefaultRaycastLayers, what the shorter overloads pass.
pub const DEFAULT_LAYERS: i32 = -5;
// QueryTriggerInteraction: UseGlobal, which the shorter overloads pass too, and Ignore
const USE_GLOBAL: i32 = 0;
pub const IGNORE_TRIGGERS: i32 = 1;

// RaycastHit's point is its first field; the rest of its 44 bytes isn't read
#[repr(C)]
struct Hit {
    point: Vec3,
    rest: [u32; 13],
}

/// Where the line from `a` to `b` first hits something.
pub fn linecast(mut a: Vec3, mut b: Vec3) -> Result<Option<Vec3>, String> {
    let mut hit = Hit { point: Vec3::default(), rest: [0; 13] };
    let (mut layers, mut triggers) = (DEFAULT_LAYERS, USE_GLOBAL);
    let m = method!(
        "UnityEngine",
        "Physics",
        "Linecast",
        5,
        "Vector3",
        "Vector3",
        "RaycastHit&",
        "Int32",
        "QueryTriggerInteraction"
    )?;
    let found =
        m.call(null_mut(), &mut [arg(&mut a), arg(&mut b), arg(&mut hit), arg(&mut layers), arg(&mut triggers)])?;
    Ok(unbox_bool(found)?.then_some(hit.point))
}

/// Where a ray hits something within `max` metres.
pub fn raycast(origin: Vec3, direction: Vec3, max: f32) -> Result<Option<Vec3>, String> {
    cast(origin, direction, max, DEFAULT_LAYERS, USE_GLOBAL)
}

/// Where a ray hits something solid within `max` metres: it goes through trigger zones.
pub fn raycast_solid(origin: Vec3, direction: Vec3, max: f32) -> Result<Option<Vec3>, String> {
    cast(origin, direction, max, DEFAULT_LAYERS, IGNORE_TRIGGERS)
}

/// Where a ray hits something solid of some layers only, like the ground.
pub fn raycast_on(layers: i32, origin: Vec3, direction: Vec3, max: f32) -> Result<Option<Vec3>, String> {
    cast(origin, direction, max, layers, IGNORE_TRIGGERS)
}

fn cast(
    mut origin: Vec3,
    mut direction: Vec3,
    mut max: f32,
    mut layers: i32,
    mut triggers: i32,
) -> Result<Option<Vec3>, String> {
    let mut hit = Hit { point: Vec3::default(), rest: [0; 13] };
    let m = method!(
        "UnityEngine",
        "Physics",
        "Raycast",
        6,
        "Vector3",
        "Vector3",
        "RaycastHit&",
        "Single",
        "Int32",
        "QueryTriggerInteraction"
    )?;
    let found = m.call(
        null_mut(),
        &mut [
            arg(&mut origin),
            arg(&mut direction),
            arg(&mut hit),
            arg(&mut max),
            arg(&mut layers),
            arg(&mut triggers),
        ],
    )?;
    Ok(unbox_bool(found)?.then_some(hit.point))
}

/// A copy of a Unity object (Object.Instantiate); for a component, of its whole game object.
pub fn instantiate(original: Obj, mut position: Vec3, mut rotation: Quat) -> Result<Obj, String> {
    let m = method!("UnityEngine", "Object", "Instantiate", 3, "UnityEngine.Object", "Vector3", "Quaternion")?;
    m.call(null_mut(), &mut [original, arg(&mut position), arg(&mut rotation)])
}

pub fn name(obj: Obj) -> Result<String, String> {
    let name = method!("UnityEngine", "Object", "get_name", 0)?.call(obj, &mut [])?;
    Ok(read_string(name).unwrap_or_default())
}

pub fn set_name(obj: Obj, name: &str) -> Result<(), String> {
    method!("UnityEngine", "Object", "set_name", 1)?.call(obj, &mut [crate::runtime::string(name)])?;
    Ok(())
}

/// The first object in `array` that's alive and passes `keep`.
pub fn first_in(array: Obj, mut keep: impl FnMut(Obj) -> Result<bool, String>) -> Result<Option<Obj>, String> {
    for i in 0..crate::runtime::array_len(array) {
        let item = crate::runtime::array_get(array, i);
        if alive(item) && keep(item)? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

pub fn class_of(obj: Obj) -> Class {
    Class::of(obj)
}

// Random numbers for where balls go; xorshift is plenty, and keeps them off Unity's own sequence
thread_local! {
    static SEED: Cell<u64> = Cell::new(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x9E37_79B9_7F4A_7C15, |d| d.as_nanos() as u64 | 1));
}

/// A number from 0 to 1.
pub fn random() -> f32 {
    SEED.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 40) as f32 / (1u64 << 24) as f32
    })
}

pub fn range(min: f32, max: f32) -> f32 {
    min + random() * (max - min)
}

/// One of them, at random.
pub fn pick<T: Copy>(items: &[T]) -> T {
    items[((random() * items.len() as f32) as usize).min(items.len() - 1)]
}

/// A point within the unit circle, as (x, y).
pub fn inside_unit_circle() -> (f32, f32) {
    loop {
        let (x, y) = (range(-1.0, 1.0), range(-1.0, 1.0));
        if x * x + y * y <= 1.0 {
            return (x, y);
        }
    }
}

pub fn inside_unit_sphere() -> Vec3 {
    loop {
        let v = Vec3::new(range(-1.0, 1.0), range(-1.0, 1.0), range(-1.0, 1.0));
        if v.sqr_len() <= 1.0 {
            return v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_flat_turns_forward_onto_the_direction() {
        // Rotating forward (0, 0, 1) by q gives (2(xz + wy), ..., 1 - 2(x² + y²)) for x = z = 0
        for d in [Vec3::new(1.0, 0.0, 0.0), Vec3::new(-3.0, 0.0, -4.0), Vec3::new(0.0, 0.0, 2.0)] {
            let q = Quat::look_flat(d);
            let turned = Vec3::new(2.0 * q.w * q.y, 0.0, 1.0 - 2.0 * q.y * q.y);
            let want = d.normalized();
            assert!((turned.x - want.x).abs() < 1e-5 && (turned.z - want.z).abs() < 1e-5, "{d:?}");
        }
    }

    #[test]
    fn randoms_stay_in_range() {
        for _ in 0..10_000 {
            let r = random();
            assert!((0.0..1.0).contains(&r));
            let (x, y) = inside_unit_circle();
            assert!(x * x + y * y <= 1.0);
        }
    }

    #[test]
    fn turns_add_up_as_in_unity() {
        let near = |a: Quat, b: [f32; 4]| [a.x, a.y, a.z, a.w].iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(near(Quat::euler(Vec3::default()), [0.0, 0.0, 0.0, 1.0]));
        assert!(near(Quat::euler(Vec3::new(0.0, 0.0, 180.0)), [0.0, 0.0, 1.0, 0.0]));
        // Quaternion.Euler(30, 60, 90) in Unity
        assert!(near(Quat::euler(Vec3::new(30.0, 60.0, 90.0)), [0.5, 0.18301271, 0.5, 0.68301266]));
        let turned = Quat::euler(Vec3::new(10.0, 20.0, 0.0)).then(Quat::euler(Vec3::new(0.0, 0.0, 30.0)));
        let whole = Quat::euler(Vec3::new(10.0, 20.0, 30.0));
        assert!(near(turned, [whole.x, whole.y, whole.z, whole.w]));
    }
}
