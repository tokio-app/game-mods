using System.Collections.Generic;
using Tokio.Mods;
using TwoPixels.BackroomCleaner;
using TwoPixels.BackroomCleaner.Twitch;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// The game's own viewer effects, made for its Twitch integration (TwitchEffects): the game caps their
/// amounts (TwitchRules.MaxAmount) and names the viewer in its notice. Its queue runs them only during its
/// holiday event (TwitchEffects.Tick drops them otherwise), so the mod runs each at once, as Tick does when
/// the game isn't busy. Its ball rains are left out: rain_balls and rain_golden are ours.
/// </summary>
internal static class Effects
{
    /// <summary>Each action id, the game's effect, and whether it takes an amount.</summary>
    public static readonly IReadOnlyDictionary<string, (TwitchActionType Action, bool Amount)> Catalog =
        new Dictionary<string, (TwitchActionType, bool)>
        {
            ["money_give"] = (TwitchActionType.MoneyGive, true),
            ["money_take"] = (TwitchActionType.MoneyTake, true),
            ["robots"] = (TwitchActionType.Robot, true),
            ["gingerbread_swarm"] = (TwitchActionType.GingerbreadSwarm, false),
            ["gift_drop"] = (TwitchActionType.GiftDrop, false),
            ["gold_turn"] = (TwitchActionType.GoldTurn, false),
            ["lights_out"] = (TwitchActionType.LightsOut, true),
            ["vent_scare"] = (TwitchActionType.VentScare, false),
            ["bag_hole"] = (TwitchActionType.BagHole, true),
            ["cage"] = (TwitchActionType.Cage, true),
            ["elves"] = (TwitchActionType.Elf, true),
            ["scare_elves"] = (TwitchActionType.ScareElf, true),
            ["fake_closing"] = (TwitchActionType.FakeClosing, false),
            ["robot_strike"] = (TwitchActionType.RobotStrike, true),
            ["noise"] = (TwitchActionType.Noise, true),
        };

    // The holiday event's own, which need a run of it: outside one the game's queue drops them, and run
    // anyway the gold turn crashed the game in a room where the event's ball rain was set up but not running.
    // The cage releases itself outside one (TwitchCage.Update), and the bell's sounds are the event's.
    private static readonly HashSet<TwitchActionType> Holiday = new()
    {
        TwitchActionType.GingerbreadSwarm,
        TwitchActionType.GiftDrop,
        TwitchActionType.GoldTurn,
        TwitchActionType.Elf,
        TwitchActionType.ScareElf,
        TwitchActionType.FakeClosing,
        TwitchActionType.Cage,
        TwitchActionType.Noise,
    };

    // Ours, when the game has no Twitch host to run its own, set up by Plugin
    internal static MonoBehaviour? Host;
    private static TwitchEffects? _own;

    public static Reply Run(Request request)
    {
        var (action, takesAmount) = Catalog[request.Action];
        var effects = Instance();
        if (effects == null) return Reply.Fail(Codes.NotNow, "The game's viewer effects aren't loaded");
        if (Holiday.Contains(action) && !SeasonalEvent.IsEventRun)
            return Reply.Fail(Codes.NotNow, "Only in a run of the game's holiday event");
        // Death, loading, a day changing: what Tick waits out, in the game's words
        if (TwitchEffects.IsBusy(out var busy)) return Reply.Fail(Codes.NotNow, $"The game is busy: {busy}");
        // The game's robots are copies of one in the world; with none, the mod copies the prefab
        if (action == TwitchActionType.Robot && !Robots.InWorld())
            return Robots.Spawn(effects, Mathf.Clamp(request.Amount, 1, TwitchRules.MaxAmount(action)), request.Who ?? "Tokio");
        var effect = new TwitchEffect
        {
            Action = action,
            Amount = takesAmount ? Mathf.Clamp(request.Amount, 1, TwitchRules.MaxAmount(action)) : 1,
            // What the game's notice names: the viewer, and what they did
            Who = request.Who ?? "Tokio",
            Cause = request.Cause ?? "",
            Message = "",
            FromChat = false,
        };
        // Retry and Defer are the game's "not yet", which its queue would keep for later
        var outcome = effects.Execute(effect);
        return outcome == TwitchEffects.Outcome.Done
            ? Reply.Done
            : Reply.Fail(Codes.NotNow, $"{outcome}: {effects.LastResult}");
    }

    // The game's own while its Twitch host is there; else ours
    private static TwitchEffects? Instance()
    {
        var host = TwitchHost.Instance;
        if (host != null && host._effects != null) return host._effects;
        if (Host == null) return null;
        if (_own != null) return _own;
        // Only the game's host loads its rules, and without them its effects run but skip their notice
        if (TwitchRules.Set == null) TwitchRules.Load();
        return _own = new TwitchEffects(Host);
    }

    public static void Tick()
    {
        // Paused, Tick only hooks the new day and loading, which end timed effects like lights out
        _own?.Tick(true);
    }
}
