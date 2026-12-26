//! What viewers send that the game keeps by an id: the ids ours have, and how they leave the save again.

use super::Scene;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio_mod_core::runtime::{array_items, read_string, Class, Obj};

// What the ids of ours start with
const OURS: &str = "tokio-";

/// The game knows its creatures and robots by an id, which it saves: another one each time.
pub fn new_id() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{OURS}{:x}", now.as_nanos())
}

/// An id, when it's one of ours.
pub fn ours(id: Obj) -> Option<String> {
    read_string(id).filter(|id| id.starts_with(OURS))
}

/// One of the lists the save keeps by id.
pub fn list(scene: &Scene, name: &str) -> Result<Obj, String> {
    ["_save", "<World>k__BackingField", "_value", name].into_iter().try_fold(scene.world, inside)
}

pub fn inside(of: Obj, name: &str) -> Result<Obj, String> {
    match Class::of(of).field(name)?.get::<Obj>(of) {
        found if found.is_null() => Err(format!("The world has no {name}")),
        found => Ok(found),
    }
}

/// Takes an id out of a list, a dictionary or a set.
pub fn remove(from: Obj, id: Obj) -> Result<(), String> {
    Class::of(from).method("Remove", 1, &[])?.call(from, &mut [id])?;
    Ok(())
}

/// What a dictionary holds: a hash and the next one's place, the key, the value. One that was removed has
/// no value left, nor a key that's an object.
pub fn entries(map: Obj) -> Result<Vec<[Obj; 3]>, String> {
    let count: i32 = Class::of(map).field("_count")?.get(map);
    let entries: *const [Obj; 3] = array_items(Class::of(map).field("_entries")?.get(map));
    Ok((0..count.max(0) as usize).map(|i| unsafe { entries.add(i).read() }).collect())
}
