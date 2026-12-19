using System;
using Tokio.Mods;
using TwoPixels.Ball;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>Ball rains, spawned a few per frame, and ball cleaning.</summary>
internal static class Balls
{
    // More at once goes over the game's per-frame budget for new objects.
    private const int PerFrame = 50;

    private static int _near;
    private static int _around;
    private static IntPtr _service; // The BallService the queued balls are for: a new shift has another.

    public static Reply Rain(int amount, bool around)
    {
        var service = Services.Get<BallService>();
        if (service == null) return Services.NotInGame<BallService>();
        if (service.Pointer != _service)
        {
            _near = _around = 0;
            _service = service.Pointer;
        }
        if (around) _around += amount;
        else _near += amount;
        return Reply.Done;
    }

    public static void Tick()
    {
        if (_near == 0 && _around == 0) return;
        var service = Services.Get<BallService>();
        if (service == null || service.Pointer != _service)
        {
            Plugin.Logs.LogInfo($"Dropped {_near + _around} balls still to rain: the shift ended.");
            _near = _around = 0;
            return;
        }
        if (Aim() is not { } player) return;

        try
        {
            var near = Math.Min(_near, PerFrame);
            for (var i = 0; i < near; i++)
            {
                var offset = UnityEngine.Random.insideUnitCircle * 2f;
                service.SpawnLooseBall(new Vector3(player.x + offset.x, player.y + 5f, player.z + offset.y), Vector3.zero, null, null, 1f);
            }
            _near -= near;

            var around = Math.Min(_around, PerFrame - near);
            for (var i = 0; i < around; i++)
            {
                var x = player.x + (UnityEngine.Random.value * 2f - 1f) * 60f;
                var z = player.z + (UnityEngine.Random.value * 2f - 1f) * 60f;
                if (Physics.Raycast(new Vector3(x, 50f, z), Vector3.down, out var hit, 200f))
                    service.SpawnLooseBall(hit.point + Vector3.up * 4f, Vector3.zero, null, null, 1f);
            }
            _around -= around;
        }
        catch (Exception e)
        {
            // Dropping the rest logs each failure once, instead of failing again every frame.
            Plugin.Logs.LogWarning($"Ball rain stopped, {_near + _around} balls dropped: {e.GetType().Name}: {e.Message}");
            _near = _around = 0;
        }
    }

    public static Reply Clean(int amount, bool around)
    {
        var service = Services.Get<BallService>();
        if (service == null) return Services.NotInGame<BallService>();
        if (Aim() is not { } player) return Reply.Fail(Codes.NotInGame, "No camera");

        if (!around)
        {
            RemoveAt(service, player, 15f, amount);
            return Reply.Done;
        }
        var removed = 0;
        for (var attempt = 0; attempt < 5 && removed < amount; attempt++)
        {
            var x = player.x + (UnityEngine.Random.value * 2f - 1f) * 150f;
            var z = player.z + (UnityEngine.Random.value * 2f - 1f) * 150f;
            removed += RemoveAt(service, new Vector3(x, player.y, z), 30f, amount - removed);
        }
        return Reply.Done;
    }

    private static int RemoveAt(BallService service, Vector3 center, float radius, int want)
    {
        var noBounds = new Il2CppSystem.Nullable<Bounds>();
        var removed = 0;

        var spots = new Il2CppSystem.Collections.Generic.List<BallSpot>();
        service.GetNearestDormantSpots(center, radius, want, spots, null, null, noBounds);
        for (var i = 0; i < spots.Count && removed < want; i++)
        {
            if (!service.CanTakeDormantSpot(spots[i])) continue;
            service.TakeDormantSpot(spots[i]);
            removed++;
        }

        if (removed < want)
        {
            var loose = new Il2CppSystem.Collections.Generic.List<Ball>();
            service.GetNearestLooseBalls(center, radius, want - removed, loose, null, null, noBounds);
            for (var i = 0; i < loose.Count && removed < want; i++)
            {
                service.DespawnLooseBall(loose[i]);
                removed++;
            }
        }
        return removed;
    }

    /// <summary>2 m in front of the camera, where the player looks.</summary>
    private static Vector3? Aim()
    {
        var camera = Camera.main;
        if (camera == null) return null;
        var t = camera.transform;
        return t.position + t.forward * 2f;
    }
}
