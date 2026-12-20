//! Ball rains and bursts, spawned a few per frame, and cleaning balls into the pits.

use super::{not_in_game, not_now, Done};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ptr::null_mut;
use tokio_mod_core::log;
use tokio_mod_core::runtime::{arg, class, method, unbox, unbox_bool, Method, Obj};
use tokio_mod_core::unity::{self, Vec3, UP};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    Golden,
    Rainbow,
}

// In view: around a spot in front of the player. Around: anywhere near. Burst: out from the player.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    InView,
    Around,
    Burst,
}

// More at once goes over the game's per-frame budget for new objects
const PER_FRAME: i32 = 50;

struct Batch {
    kind: Kind,
    place: Place,
    left: i32,
}

#[derive(Default)]
struct Rain {
    waiting: VecDeque<Batch>,
    // The BallService the queued balls are for, compared only: a new shift has another
    service: usize,
}

thread_local! {
    static RAIN: RefCell<Rain> = RefCell::default();
}

fn ball_service() -> Result<Obj, tokio_mod_core::protocol::Reply> {
    unity::service(class!("TwoPixels.Ball", "BallService"))
}

fn is_event_run() -> Result<bool, String> {
    unbox_bool(method!("TwoPixels.BackroomCleaner", "SeasonalEvent", "get_IsEventRun", 0)?.call(null_mut(), &mut [])?)
}

fn seasonal_rain() -> Result<Obj, String> {
    let rain = method!("TwoPixels.BackroomCleaner", "SeasonalBallRain", "get_Current", 0)?.call(null_mut(), &mut [])?;
    Ok(if unity::alive(rain) { rain } else { null_mut() })
}

pub fn rain(amount: i32, kind: Kind, place: Place) -> Done {
    let service = ball_service()?;
    // Golden balls are the game's event's: their look and value come from its rain, only during a run of it
    if kind == Kind::Golden && (!is_event_run()? || seasonal_rain()?.is_null()) {
        return Err(not_now("No golden balls outside the game's event"));
    }
    RAIN.with_borrow_mut(|rain| {
        if rain.service != service as usize {
            rain.waiting.clear();
            rain.service = service as usize;
        }
        rain.waiting.push_back(Batch { kind, place, left: amount });
    });
    Ok(())
}

fn left(rain: &Rain) -> i64 {
    rain.waiting.iter().map(|b| b.left as i64).sum()
}

pub fn tick() -> Result<(), String> {
    if RAIN.with_borrow(|rain| rain.waiting.is_empty()) {
        return Ok(());
    }
    let service = unity::find_any(class!("TwoPixels.Ball", "BallService")?)?;
    if !unity::alive(service) || RAIN.with_borrow(|rain| rain.service != service as usize) {
        RAIN.with_borrow_mut(|rain| {
            log!("Dropped {} balls still to spawn: the shift ended.", left(rain));
            rain.waiting.clear();
        });
        return Ok(());
    }
    let Some(eye) = unity::camera_transform()? else {
        return Ok(());
    };

    let spawned = (|| {
        let (eye, forward) = (unity::position(eye)?, unity::forward(eye)?);
        let mut budget = PER_FRAME;
        while budget > 0 {
            let Some((kind, place, count)) =
                RAIN.with_borrow(|rain| rain.waiting.front().map(|b| (b.kind, b.place, b.left.min(budget))))
            else {
                break;
            };
            for _ in 0..count {
                spawn(service, eye, forward, kind, place)?;
            }
            budget -= count;
            RAIN.with_borrow_mut(|rain| {
                let batch = rain.waiting.front_mut().unwrap();
                batch.left -= count;
                if batch.left == 0 {
                    rain.waiting.pop_front();
                }
            });
        }
        Ok::<(), String>(())
    })();
    if let Err(e) = spawned {
        // Dropping the rest logs each failure once, instead of failing again every frame
        RAIN.with_borrow_mut(|rain| {
            log!("Balls stopped, {} dropped: {e}", left(rain));
            rain.waiting.clear();
        });
    }
    Ok(())
}

fn spawn(service: Obj, eye: Vec3, forward: Vec3, kind: Kind, place: Place) -> Result<(), String> {
    let mut velocity = Vec3::default();
    let mut position = match place {
        Place::Burst => {
            // From chest height, outward and up, each from a slightly different spot so they don't collide at once
            let yaw = unity::range(0.0, 360.0).to_radians();
            let outward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            velocity = outward.scale(unity::range(4.0, 8.0)).add(UP.scale(unity::range(2.0, 5.0)));
            eye.add(forward.flat().scale(0.8)).add(UP.scale(-0.4)).add(unity::inside_unit_sphere().scale(0.3))
        }
        Place::InView => drop_point(eye, eye.add(forward.flat().scale(2.5)), 2.5, true)?,
        Place::Around => drop_point(eye, eye, 25.0, false)?,
    };

    let loose = |position: &mut Vec3, velocity: &mut Vec3| -> Result<(), String> {
        let mut scale = 1.0f32;
        let m = method!("TwoPixels.Ball", "BallService", "SpawnLooseBall", 5)?;
        m.call(service, &mut [arg(position), arg(velocity), null_mut(), null_mut(), arg(&mut scale)])?;
        Ok(())
    };
    match kind {
        Kind::Golden => {
            // Gone since it was queued: the rest drop as plain balls rather than not at all
            let rain = seasonal_rain()?;
            if rain.is_null() {
                loose(&mut position, &mut velocity)?;
            } else {
                let m = method!("TwoPixels.BackroomCleaner", "SeasonalBallRain", "SpawnRainGold", 2)?;
                m.call(rain, &mut [arg(&mut position), arg(&mut velocity)])?;
            }
        }
        Kind::Rainbow => {
            let m = method!("TwoPixels.Ball", "BallService", "SpawnRainbowBall", 3)?;
            m.call(service, &mut [arg(&mut position), arg(&mut velocity), null_mut()])?;
        }
        Kind::Plain => loose(&mut position, &mut velocity)?,
    }
    Ok(())
}

/// A point within `radius` of `center`, just under the ceiling there, so the ball falls in the room
/// instead of onto its roof. With `same_room`, a point past a wall is pulled back to the player's side.
fn drop_point(eye: Vec3, center: Vec3, radius: f32, same_room: bool) -> Result<Vec3, String> {
    let (ox, oz) = unity::inside_unit_circle();
    let mut point = Vec3::new(center.x + ox * radius, eye.y, center.z + oz * radius);
    if same_room {
        if let Some(wall) = unity::linecast(eye, point)? {
            point = wall.sub(point.sub(eye).normalized().scale(0.4));
        }
    }
    let top = match unity::raycast(point, UP, 6.0)? {
        Some(ceiling) => ceiling.y - 0.3,
        None => point.y + 2.5,
    };
    Ok(Vec3::new(point.x, top.max(point.y + 0.3), point.z))
}

pub fn clean(amount: i32, around: bool) -> Done {
    let service = ball_service()?;
    let Some(camera) = unity::camera_transform()? else {
        return Err(not_in_game("Camera"));
    };
    let player = unity::position(camera)?;
    if !around {
        into_pits(service, player, 15.0, amount)?;
        return Ok(());
    }
    let mut taken = 0;
    for _ in 0..5 {
        if taken >= amount {
            break;
        }
        let x = player.x + (unity::random() * 2.0 - 1.0) * 150.0;
        let z = player.z + (unity::random() * 2.0 - 1.0) * 150.0;
        taken += into_pits(service, Vec3::new(x, player.y, z), 30.0, amount - taken)?;
    }
    Ok(())
}

/// A new, empty list of the type a method's parameter `index` takes (a `List<BallSpot>`).
fn new_list(method: Method, index: u32) -> Result<Obj, String> {
    let class = method.param_class(index);
    let list = class.new_object();
    class.method(".ctor", 0, &[])?.call(list, &mut [])?;
    Ok(list)
}

/// A list's Count and its indexer, for reading it.
fn list_reader(list: Obj) -> Result<impl Fn(i32) -> Result<Obj, String>, String> {
    let class = tokio_mod_core::runtime::Class::of(list);
    let item = class.method("get_Item", 1, &[])?;
    let count: i32 = unbox(class.method("get_Count", 0, &[])?.call(list, &mut [])?)?;
    Ok(move |mut index: i32| {
        if index >= count {
            return Ok(null_mut());
        }
        item.call(list, &mut [arg(&mut index)])
    })
}

/// Takes up to `want` balls near `center` into the pits, counted for the player as the game's vents
/// count theirs. With every pit full they just go.
fn into_pits(service: Obj, mut center: Vec3, mut radius: f32, want: i32) -> Result<i32, String> {
    // Nullable<Bounds> without a value: all zeros
    let mut no_bounds = [0u64; 4];
    let all_full = || -> Result<bool, String> {
        unbox_bool(method!("TwoPixels.Ball", "BallService", "get_AllPitsFull", 0)?.call(service, &mut [])?)
    };
    let mut taken = 0;

    let nearest = method!("TwoPixels.Ball", "BallService", "GetNearestDormantSpots", 7)?;
    let spots = new_list(nearest, 3)?;
    let mut max = want;
    nearest.call(
        service,
        &mut [arg(&mut center), arg(&mut radius), arg(&mut max), spots, null_mut(), null_mut(), arg(&mut no_bounds)],
    )?;
    let spot_at = list_reader(spots)?;
    let mut i = 0;
    while taken < want {
        let spot = spot_at(i)?;
        if spot.is_null() {
            break;
        }
        i += 1;
        if !unbox_bool(method!("TwoPixels.Ball", "BallService", "CanTakeDormantSpot", 1)?.call(service, &mut [spot])?)?
        {
            continue;
        }
        let mut color: i32 = unbox(method!("TwoPixels.Ball", "BallSpot", "get_ColorIndex", 0)?.call(spot, &mut [])?)?;
        method!("TwoPixels.Ball", "BallService", "TakeDormantSpot", 1)?.call(service, &mut [spot])?;
        if !all_full()? {
            // BallDepositChannel.Vent
            let mut vent = 2i32;
            method!("TwoPixels.Ball", "BallService", "DeliverCountToPit", 2)?
                .call(service, &mut [arg(&mut vent), arg(&mut color)])?;
        }
        taken += 1;
    }

    if taken < want {
        let nearest = method!("TwoPixels.Ball", "BallService", "GetNearestLooseBalls", 7)?;
        let loose = new_list(nearest, 3)?;
        let mut max = want - taken;
        nearest.call(
            service,
            &mut [
                arg(&mut center),
                arg(&mut radius),
                arg(&mut max),
                loose,
                null_mut(),
                null_mut(),
                arg(&mut no_bounds),
            ],
        )?;
        let ball_at = list_reader(loose)?;
        let mut i = 0;
        while taken < want {
            let ball = ball_at(i)?;
            if ball.is_null() {
                break;
            }
            i += 1;
            let delivered = !all_full()?
                && unbox_bool(
                    method!("TwoPixels.Ball", "BallService", "DeliverBallToPit", 1)?.call(service, &mut [ball])?,
                )?;
            if !delivered {
                method!("TwoPixels.Ball", "BallService", "DespawnLooseBall", 1)?.call(service, &mut [ball])?;
            }
            taken += 1;
        }
    }
    Ok(taken)
}
