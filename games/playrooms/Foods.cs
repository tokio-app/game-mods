using System;
using System.Collections.Generic;
using Tokio.Mods;
using TwoPixels.Services.Status;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// The coffee machine's and the fruit basket's boosts. The game's stations remove a boost themselves
/// when it runs out, so one the mod gives is removed here, after the stations' fallback duration.
/// </summary>
internal static class Foods
{
    // The stations' defaults (CoffeeStation.DefaultTierEffectIds, FruitBasketStation.DefaultFruitEffectIds)
    // and fallback durations in seconds. A plain "coffee" or "apple" isn't an effect the game knows.
    private static readonly Dictionary<string, (string Effect, float Seconds)> Boosts = new()
    {
        ["coffee"] = ("CoffeeBoost_Base", 60f),
        ["apple"] = ("FruitBoost_Apple", 90f),
        ["banana"] = ("FruitBoost_Banana", 90f),
        ["lemon"] = ("FruitBoost_Lemon", 90f),
        ["pear"] = ("FruitBoost_Pear", 90f),
    };

    // Each food's boost still on: the id RemoveStatusEffect takes, and when it ends in game time, so a
    // pause holds it as it holds the stations'
    private static readonly Dictionary<string, (string Handle, float Until)> Active = new();
    private static IntPtr _service; // The StatusService the boosts are in: a new shift has another.

    public static Reply Eat(string food)
    {
        var status = Services.Get<StatusService>();
        if (status == null) return Services.NotInGame<StatusService>();
        if (status.Pointer != _service)
        {
            Active.Clear();
            _service = status.Pointer;
        }
        var (effect, seconds) = Boosts[food];
        // The same food again starts its boost over, as the stations do
        if (Active.Remove(food, out var old)) status.RemoveStatusEffect(old.Handle);
        var handle = status.ApplyStatusEffect(effect);
        // The stations read an empty id the same way: nothing was added
        if (string.IsNullOrEmpty(handle)) return Reply.Fail(Codes.Failed, $"StatusService didn't apply \"{effect}\".");
        Active[food] = (handle, Time.time + seconds);
        return Reply.Done;
    }

    public static void Tick()
    {
        if (Active.Count == 0) return;
        try
        {
            var status = Services.Get<StatusService>();
            // The shift ended, and its boosts with it
            if (status == null || status.Pointer != _service)
            {
                Active.Clear();
                return;
            }
            foreach (var food in new List<string>(Active.Keys))
            {
                var (handle, until) = Active[food];
                if (Time.time < until) continue;
                Active.Remove(food);
                status.RemoveStatusEffect(handle);
            }
        }
        catch (Exception e)
        {
            // Forgetting them logs this once, instead of failing again every frame.
            Plugin.Logs.LogWarning($"Food boosts forgotten, {Active.Count} may stay on: {e.GetType().Name}: {e.Message}");
            Active.Clear();
        }
    }
}
