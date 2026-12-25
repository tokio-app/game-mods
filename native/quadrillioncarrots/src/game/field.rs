//! The carrot fields, and where their ground is: the game outlines each with polygons (PolygonArea).

use super::{its, Scene};
use tokio_mod_core::runtime::{arg, array_items, field, list_items, method, unbox, Class, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

/// The field the player is in, or the nearest one they may enter.
pub fn here(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    nearest(scene, feet, |_| Ok(true))
}

/// The same, among the fields whose carrots aren't all sold.
pub fn with_carrots(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    nearest(scene, feet, |one| Ok(sold(one)? < total(one)?))
}

/// The field to take carrots from: one that still has some, or any, for the ones lying around it.
pub fn to_take_from(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    Ok(with_carrots(scene, feet)?.or(here(scene, feet)?))
}

/// The same as `here`, among the fields whose carrots are partly sold: a finished one gave its reward, and stays so.
pub fn with_sold(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    nearest(scene, feet, |one| Ok((1..total(one)?).contains(&sold(one)?)))
}

fn total(field: Obj) -> Result<i32, String> {
    Ok(field!("QuadrillionCarrots", "Field", "<Total>k__BackingField")?.get(field))
}

/// How many of a field's carrots are sold.
fn sold(field: Obj) -> Result<i32, String> {
    Ok(field!("QuadrillionCarrots", "Field", "_target")?.get(field))
}

/// Up to so many of a field's carrots aren't sold after all: how many. The number the game shows climbs
/// to the count by itself, but never comes down with it.
pub fn unsell(field: Obj, count: i32) -> Result<i32, String> {
    let sold = sold(field)?;
    let count = count.clamp(0, sold.max(0));
    let left = sold - count;
    field!("QuadrillionCarrots", "Field", "_target")?.set(field, left);
    let shown = field!("QuadrillionCarrots", "Field", "<Collected>k__BackingField")?;
    shown.set(field, shown.get::<i32>(field).min(left));
    let climbing = field!("QuadrillionCarrots", "Field", "_collectedSmooth")?;
    climbing.set(field, climbing.get::<f32>(field).min(left as f32));
    Ok(count)
}

/// Has the screen show a field's count, as the game does after each sale.
pub fn redraw(field: Obj) -> Result<(), String> {
    let changed: Obj = field!("QuadrillionCarrots", "Field", "OnProgressChanged")?.get(field);
    if !changed.is_null() {
        Class::of(changed).method("Invoke", 1, &[])?.call(changed, &mut [field])?;
    }
    Ok(())
}

pub fn id(field: Obj) -> Result<i32, String> {
    Ok(field!("QuadrillionCarrots", "Field", "Id")?.get(field))
}

fn nearest(scene: &Scene, feet: Vec3, fits: impl Fn(Obj) -> Result<bool, String>) -> Result<Option<Obj>, String> {
    let active: Obj = its!(scene.world, "<ActiveField>k__BackingField")?.get(scene.world);
    if unity::alive(active) && fits(active)? {
        return Ok(Some(active));
    }
    let mut nearest: Option<(f32, Obj)> = None;
    for one in list_items(its!(scene.world, "<Fields>k__BackingField")?.get(scene.world))? {
        let unlocked = field!("QuadrillionCarrots", "Field", "<IsUnlocked>k__BackingField")?;
        if !unity::alive(one) || unlocked.get::<u8>(one) == 0 || !fits(one)? {
            continue;
        }
        let far = unity::position(unity::transform(one)?)?.sub(feet).sqr_len();
        if nearest.is_none_or(|(best, _)| far < best) {
            nearest = Some((far, one));
        }
    }
    Ok(nearest.map(|(_, one)| one))
}

const TRIES: u32 = 40;
// Of so many spots, the farthest: a field may be 10 metres wide or 150
const SPOTS: usize = 4;
// How far over and under the outline the ground is looked for, and how far from it it may be
const OVER: f32 = 20.0;
const UNDER: f32 = 40.0;
const SLOPE: f32 = 5.0;

/// A spot on the ground of the player's field, away from their feet.
pub fn spot(scene: &Scene, feet: Vec3) -> Result<Option<Vec3>, String> {
    here(scene, feet)?.map_or(Ok(None), |here| spot_in(here, feet))
}

/// The outlines of the areas a field's carrots grow in.
fn outlines(field: Obj) -> Result<Vec<Vec<Vec3>>, String> {
    let areas = list_items(field!("QuadrillionCarrots", "Field", "_spawnAreas")?.get(field))?;
    let outlines = areas.into_iter().map(outline).collect::<Result<Vec<_>, _>>()?;
    Ok(outlines.into_iter().filter(|points| points.len() > 2).collect())
}

/// The area of the player's field, or of the nearest open one, that they're in: any of them when they're in none.
pub fn area(scene: &Scene, feet: Vec3) -> Result<Option<Obj>, String> {
    let Some(here) = here(scene, feet)? else { return Ok(None) };
    let areas = list_items(field!("QuadrillionCarrots", "Field", "_spawnAreas")?.get(here))?;
    let mut any = None;
    for area in areas {
        let outline = outline(area)?;
        if outline.len() > 2 {
            any = Some(area);
            if inside(&outline, feet.x, feet.z) {
                break;
            }
        }
    }
    Ok(any)
}

/// Whether a place is in the field, whatever its height.
pub fn contains(field: Obj, place: Vec3) -> Result<bool, String> {
    Ok(outlines(field)?.iter().any(|outline| inside(outline, place.x, place.z)))
}

/// A spot on the ground of a field, away from a place.
pub fn spot_in(field: Obj, feet: Vec3) -> Result<Option<Vec3>, String> {
    let outlines = outlines(field)?;
    let outlines: Vec<&Vec<Vec3>> = outlines.iter().collect();
    if outlines.is_empty() {
        return Ok(None);
    }
    let mut spots = Vec::new();
    for _ in 0..TRIES {
        let outline = unity::pick(&outlines);
        let Some(at) = within(outline, unity::random(), unity::random()) else { continue };
        let ground = unity::raycast_solid(at.add(UP.scale(OVER)), UP.scale(-1.0), UNDER)?;
        spots.extend(ground.filter(|ground| (ground.y - at.y).abs() < SLOPE));
        if spots.len() == SPOTS {
            break;
        }
    }
    let far = |spot: &Vec3| spot.sub(feet).flat().sqr_len();
    Ok(spots.into_iter().max_by(|a, b| far(a).total_cmp(&far(b))))
}

/// An area's corners in the world.
fn outline(area: Obj) -> Result<Vec<Vec3>, String> {
    if !unity::alive(area) {
        return Ok(Vec::new());
    }
    let points: Obj = field!("QuadrillionCarrots", "PolygonArea", "_points")?.get(area);
    let count: i32 = its!(points, "_size")?.get(points);
    let corners: *const Vec3 = array_items(its!(points, "_items")?.get(points));
    let to_world = method!("UnityEngine", "Transform", "TransformPoint", 1, "Vector3")?;
    let place = unity::transform(area)?;
    (0..count.max(0) as usize)
        .map(|i| unbox(to_world.call(place, &mut [arg(&mut unsafe { corners.add(i).read() })])?))
        .collect()
}

/// The point of the outline's box at `x` and `z` (0 to 1), when it's inside the outline: at the height
/// its corners have on average.
fn within(outline: &[Vec3], x: f32, z: f32) -> Option<Vec3> {
    let box_of = |of: fn(&Vec3) -> f32| {
        outline.iter().map(of).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)))
    };
    let ((x0, x1), (z0, z1)) = (box_of(|p| p.x), box_of(|p| p.z));
    let (x, z) = (x0 + (x1 - x0) * x, z0 + (z1 - z0) * z);
    let height = outline.iter().map(|p| p.y).sum::<f32>() / outline.len() as f32;
    inside(outline, x, z).then(|| Vec3::new(x, height, z))
}

/// Inside when a line to one side crosses the outline an odd number of times.
fn inside(outline: &[Vec3], x: f32, z: f32) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline
        .iter()
        .zip(next)
        .filter(|(a, b)| (a.z > z) != (b.z > z) && x < (b.x - a.x) * (z - a.z) / (b.z - a.z) + a.x);
    crossed.count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_inside_the_outline_or_none() {
        // An L: its box's upper right quarter is outside
        let l = [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (2.0, 2.0), (2.0, 4.0), (0.0, 4.0)];
        let l: Vec<_> = l.iter().map(|&(x, z)| Vec3::new(x, 35.0, z)).collect();
        assert_eq!(within(&l, 0.25, 0.25), Some(Vec3::new(1.0, 35.0, 1.0)));
        assert_eq!(within(&l, 0.25, 0.75), Some(Vec3::new(1.0, 35.0, 3.0)));
        assert_eq!(within(&l, 0.75, 0.25), Some(Vec3::new(3.0, 35.0, 1.0)));
        assert_eq!(within(&l, 0.75, 0.75), None);
    }
}
