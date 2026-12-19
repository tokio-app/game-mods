using System;
using System.Collections.Generic;
using Tokio.Mods;
using TwoPixels.BackroomCleaner;
using TwoPixels.Ball;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>Ball rains and bursts, spawned a few per frame, and cleaning balls into the pits.</summary>
internal static class Balls
{
    public enum Kind { Plain, Golden, Rainbow }

    // In view: around a spot in front of the player. Around: anywhere near. Burst: out from the player.
    public enum Place { InView, Around, Burst }

    // More at once goes over the game's per-frame budget for new objects.
    private const int PerFrame = 50;

    private sealed class Batch
    {
        public Kind Kind;
        public Place Place;
        public int Left;
    }

    private static readonly Queue<Batch> Waiting = new();
    private static IntPtr _service; // The BallService the queued balls are for: a new shift has another.

    public static Reply Rain(int amount, Kind kind, Place place)
    {
        var service = Services.Get<BallService>();
        if (service == null) return Services.NotInGame<BallService>();
        // Golden balls are the game's event's: their look and value come from its rain, only during a run of it
        if (kind == Kind.Golden && (!SeasonalEvent.IsEventRun || SeasonalBallRain.Current == null))
            return Reply.Fail(Codes.NotNow, "No golden balls outside the game's event");
        if (service.Pointer != _service)
        {
            Waiting.Clear();
            _service = service.Pointer;
        }
        Waiting.Enqueue(new Batch { Kind = kind, Place = place, Left = amount });
        return Reply.Done;
    }

    public static void Tick()
    {
        if (Waiting.Count == 0) return;
        var service = Services.Get<BallService>();
        if (service == null || service.Pointer != _service)
        {
            Plugin.Logs.LogInfo($"Dropped {Left()} balls still to spawn: the shift ended.");
            Waiting.Clear();
            return;
        }
        var camera = Camera.main;
        if (camera == null) return;

        try
        {
            for (var budget = PerFrame; budget > 0 && Waiting.Count > 0;)
            {
                var batch = Waiting.Peek();
                var count = Math.Min(batch.Left, budget);
                for (var i = 0; i < count; i++) Spawn(service, camera.transform, batch);
                batch.Left -= count;
                budget -= count;
                if (batch.Left == 0) Waiting.Dequeue();
            }
        }
        catch (Exception e)
        {
            // Dropping the rest logs each failure once, instead of failing again every frame.
            Plugin.Logs.LogWarning($"Balls stopped, {Left()} dropped: {e.GetType().Name}: {e.Message}");
            Waiting.Clear();
        }
    }

    private static int Left()
    {
        var left = 0;
        foreach (var batch in Waiting) left += batch.Left;
        return left;
    }

    private static void Spawn(BallService service, Transform eye, Batch batch)
    {
        Vector3 position, velocity = Vector3.zero;
        if (batch.Place == Place.Burst)
        {
            // From chest height, outward and up, each from a slightly different spot so they don't collide at once
            position = eye.position + Flat(eye.forward) * 0.8f + Vector3.down * 0.4f + UnityEngine.Random.insideUnitSphere * 0.3f;
            var outward = Quaternion.Euler(0f, UnityEngine.Random.Range(0f, 360f), 0f) * Vector3.forward;
            velocity = outward * UnityEngine.Random.Range(4f, 8f) + Vector3.up * UnityEngine.Random.Range(2f, 5f);
        }
        else if (batch.Place == Place.InView)
        {
            position = DropPoint(eye.position, eye.position + Flat(eye.forward) * 2.5f, 2.5f, true);
        }
        else
        {
            position = DropPoint(eye.position, eye.position, 25f, false);
        }

        switch (batch.Kind)
        {
            case Kind.Golden:
                // Gone since it was queued: the rest drop as plain balls rather than not at all
                var rain = SeasonalBallRain.Current;
                if (rain != null) rain.SpawnRainGold(position, velocity);
                else service.SpawnLooseBall(position, velocity, null, null, 1f);
                break;
            case Kind.Rainbow:
                service.SpawnRainbowBall(position, velocity, null);
                break;
            default:
                service.SpawnLooseBall(position, velocity, null, null, 1f);
                break;
        }
    }

    /// <summary>
    /// A point within <paramref name="radius"/> of <paramref name="center"/>, just under the ceiling there,
    /// so the ball falls in the room instead of onto its roof. With <paramref name="sameRoom"/>, a point
    /// past a wall is pulled back to the player's side of it.
    /// </summary>
    private static Vector3 DropPoint(Vector3 eye, Vector3 center, float radius, bool sameRoom)
    {
        var offset = UnityEngine.Random.insideUnitCircle * radius;
        var point = new Vector3(center.x + offset.x, eye.y, center.z + offset.y);
        if (sameRoom && Physics.Linecast(eye, point, out var wall))
            point = wall.point - (point - eye).normalized * 0.4f;
        var top = Physics.Raycast(point, Vector3.up, out var ceiling, 6f) ? ceiling.point.y - 0.3f : point.y + 2.5f;
        return new Vector3(point.x, Mathf.Max(top, point.y + 0.3f), point.z);
    }

    private static Vector3 Flat(Vector3 direction)
    {
        direction.y = 0f;
        return direction.sqrMagnitude < 0.001f ? Vector3.forward : direction.normalized;
    }

    public static Reply Clean(int amount, bool around)
    {
        var service = Services.Get<BallService>();
        if (service == null) return Services.NotInGame<BallService>();
        var camera = Camera.main;
        if (camera == null) return Reply.Fail(Codes.NotInGame, "No camera");
        var player = camera.transform.position;

        if (!around)
        {
            IntoPits(service, player, 15f, amount);
            return Reply.Done;
        }
        var taken = 0;
        for (var attempt = 0; attempt < 5 && taken < amount; attempt++)
        {
            var x = player.x + (UnityEngine.Random.value * 2f - 1f) * 150f;
            var z = player.z + (UnityEngine.Random.value * 2f - 1f) * 150f;
            taken += IntoPits(service, new Vector3(x, player.y, z), 30f, amount - taken);
        }
        return Reply.Done;
    }

    /// <summary>
    /// Takes up to <paramref name="want"/> balls near <paramref name="center"/> into the pits, counted for the
    /// player as the game's vents count theirs. With every pit full they just go.
    /// </summary>
    private static int IntoPits(BallService service, Vector3 center, float radius, int want)
    {
        var noBounds = new Il2CppSystem.Nullable<Bounds>();
        var taken = 0;

        var spots = new Il2CppSystem.Collections.Generic.List<BallSpot>();
        service.GetNearestDormantSpots(center, radius, want, spots, null, null, noBounds);
        for (var i = 0; i < spots.Count && taken < want; i++)
        {
            var spot = spots[i];
            if (!service.CanTakeDormantSpot(spot)) continue;
            var color = spot.ColorIndex;
            service.TakeDormantSpot(spot);
            if (!service.AllPitsFull) service.DeliverCountToPit(BallDepositChannel.Vent, color);
            taken++;
        }

        if (taken < want)
        {
            var loose = new Il2CppSystem.Collections.Generic.List<Ball>();
            service.GetNearestLooseBalls(center, radius, want - taken, loose, null, null, noBounds);
            for (var i = 0; i < loose.Count && taken < want; i++)
            {
                var ball = loose[i];
                if (service.AllPitsFull || !service.DeliverBallToPit(ball)) service.DespawnLooseBall(ball);
                taken++;
            }
        }
        return taken;
    }
}
