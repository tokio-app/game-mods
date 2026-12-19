using Tokio.Mods;
using TwoPixels.BackroomCleaner;
using TwoPixels.BackroomCleaner.Twitch;
using TwoPixels.Ball;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// Viewer robots without one in the world: the game's own effect copies a robot vacuum already there
/// (TwitchEffects.FindRobotPrefab), so with none the mod copies the prefab instead, as SpawnRobot does.
/// </summary>
internal static class Robots
{
    /// <summary>Whether the game has a robot to copy, active or not.</summary>
    public static bool InWorld()
    {
        foreach (var robot in Resources.FindObjectsOfTypeAll<RobotVacuum>())
            if (robot.gameObject.scene.IsValid()) return true;
        return false;
    }

    public static Reply Spawn(TwitchEffects effects, int count, string who)
    {
        RobotVacuum? prefab = null;
        foreach (var robot in Resources.FindObjectsOfTypeAll<RobotVacuum>())
            if (!robot.gameObject.scene.IsValid()) prefab = robot;
        if (prefab == null) return Reply.Fail(Codes.NotNow, "No robot vacuum loaded to copy");
        var player = SeasonalEventDrop.PlayerTransform();
        if (player == null) return Services.NotInGame<RobotVacuum>();
        var rules = TwitchRules.Set;

        var spawned = 0;
        for (var i = 0; i < count && (rules == null || effects._guests.Count < rules.guestRobotMax); i++)
        {
            if (!TwitchEffects.TryFindSpawnPoint(player, out var position)) break;
            var toPlayer = player.position - position;
            toPlayer.y = 0f;
            var rotation = toPlayer.sqrMagnitude > 0.01f ? Quaternion.LookRotation(toPlayer) : Quaternion.identity;
            var robot = Object.Instantiate(prefab, position, rotation);
            robot.name = "TwitchRobot_" + who;
            // The rules' lifetime, as the game's own guests get it; ten minutes without them
            robot.ConfigureGuest(who, effects.FreeGuestIndex(), position, rotation,
                rules?.guestRobotLifetime ?? 600f, rules?.guestRobotLifetimeDays ?? false);
            // Where the robot strike finds its robots
            effects._guests.Add(robot);
            spawned++;
        }
        return spawned > 0 ? Reply.Done : Reply.Fail(Codes.NotNow, "No room for a robot near the player");
    }
}
