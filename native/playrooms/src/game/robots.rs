//! Viewer robots without one in the world: the game's own effect copies a robot vacuum already there
//! (TwitchEffects.FindRobotPrefab), so with none the loaded prefab is copied instead, as SpawnRobot does.

use super::{not_in_game, not_now, Done};
use std::ptr::null_mut;
use tokio_mod_core::runtime::{arg, class, field, method, string, unbox, unbox_bool, Class, Obj};
use tokio_mod_core::unity::{self, Quat, Vec3};

fn all_robots() -> Result<Obj, String> {
    unity::find_all(class!("TwoPixels.Ball", "RobotVacuum")?)
}

/// Whether the game has a robot to copy, active or not.
pub fn in_world() -> Result<bool, String> {
    Ok(unity::first_in(all_robots()?, unity::in_scene)?.is_some())
}

pub fn spawn(effects: Obj, count: i32, who: &str) -> Done {
    let robots = all_robots()?;
    // The last one that isn't in a scene: a prefab
    let mut prefab = null_mut();
    for i in 0..tokio_mod_core::runtime::array_len(robots) {
        let robot = tokio_mod_core::runtime::array_get(robots, i);
        if unity::alive(robot) && !unity::in_scene(robot)? {
            prefab = robot;
        }
    }
    if prefab.is_null() {
        return Err(not_now("No robot vacuum loaded to copy"));
    }
    let player =
        method!("TwoPixels.BackroomCleaner", "SeasonalEventDrop", "PlayerTransform", 0)?.call(null_mut(), &mut [])?;
    if !unity::alive(player) {
        return Err(not_in_game("RobotVacuum"));
    }
    let rules = method!("TwoPixels.BackroomCleaner.Twitch", "TwitchRules", "get_Set", 0)?.call(null_mut(), &mut [])?;
    let rule_set = class!("TwoPixels.BackroomCleaner.Twitch", "TwitchRuleSet")?;
    let rule = |name: &str| rule_set.field(name);
    // Where the robot strike finds its robots
    let guests: Obj = field!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "_guests")?.get(effects);
    let guests_class = Class::of(guests);
    let guest_count = guests_class.method("get_Count", 0, &[])?;
    let add_guest = guests_class.method("Add", 1, &[])?;
    let player_position = unity::position(player)?;

    let mut spawned = 0;
    for _ in 0..count {
        if !rules.is_null() {
            let max: i32 = rule("guestRobotMax")?.get(rules);
            if unbox::<i32>(guest_count.call(guests, &mut [])?)? >= max {
                break;
            }
        }
        let mut position = Vec3::default();
        let find = method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "TryFindSpawnPoint", 2)?;
        let found = find.call(null_mut(), &mut [player, arg(&mut position)])?;
        if !unbox_bool(found)? {
            break;
        }
        let mut to_player = player_position.sub(position);
        to_player.y = 0.0;
        let mut rotation = if to_player.sqr_len() > 0.01 { Quat::look_flat(to_player) } else { Quat::IDENTITY };
        let robot = unity::instantiate(prefab, position, rotation)?;
        unity::set_name(robot, &format!("TwitchRobot_{who}"))?;
        let mut index: i32 = unbox(
            method!("TwoPixels.BackroomCleaner.Twitch", "TwitchEffects", "FreeGuestIndex", 0)?
                .call(effects, &mut [])?,
        )?;
        // The rules' lifetime, as the game's own guests get it; ten minutes without them
        let (mut lifetime, mut in_days) = if rules.is_null() {
            (600f32, false)
        } else {
            (rule("guestRobotLifetime")?.get::<f32>(rules), rule("guestRobotLifetimeDays")?.get::<u8>(rules) != 0)
        };
        method!("TwoPixels.Ball", "RobotVacuum", "ConfigureGuest", 6)?.call(
            robot,
            &mut [
                string(who),
                arg(&mut index),
                arg(&mut position),
                arg(&mut rotation),
                arg(&mut lifetime),
                arg(&mut in_days),
            ],
        )?;
        add_guest.call(guests, &mut [robot])?;
        spawned += 1;
    }
    if spawned > 0 {
        Ok(())
    } else {
        Err(not_now("No room for a robot near the player"))
    }
}
