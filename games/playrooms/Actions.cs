using System;
using System.Collections.Generic;
using Il2CppInterop.Runtime.InteropTypes;
using Tokio.Mods;
using TwoPixels.DayTime;
using TwoPixels.Enemy;
using TwoPixels.LightSystem;
using TwoPixels.Services.Status;

namespace Tokio.Playrooms;

/// <summary>The actions Tokio can send (its MOD_ACTIONS.playrooms), run on the main thread.</summary>
internal static class Actions
{
    /// <summary>Each action id, and whether it takes an amount.</summary>
    public static readonly IReadOnlyDictionary<string, bool> Catalog = new Dictionary<string, bool>
    {
        ["rain_balls"] = true,
        ["rain_balls_around"] = true,
        ["clean_balls"] = true,
        ["clean_balls_around"] = true,
        ["night"] = false,
        ["sunrise"] = false,
        ["dusk"] = false,
        ["blackout"] = false,
        ["restart_day"] = false,
        ["creature_harmless"] = false,
        ["creature_dangerous"] = false,
        ["creature_leaves"] = false,
        ["coffee"] = false,
        ["apple"] = false,
        ["banana"] = false,
        ["lemon"] = false,
        ["pear"] = false,
        // Not in Tokio's catalog until it passes a check in the game (README.md).
        ["jumpscare"] = false,
    };

    public static Reply Run(Request request) => request.Action switch
    {
        "rain_balls" => Balls.Rain(request.Amount, around: false),
        "rain_balls_around" => Balls.Rain(request.Amount, around: true),
        "clean_balls" => Balls.Clean(request.Amount, around: false),
        "clean_balls_around" => Balls.Clean(request.Amount, around: true),
        "night" => With<DayTimeService>(s => s.BeginNightNow()),
        "sunrise" => With<DayTimeService>(s => s.WakeUp()),
        "restart_day" => With<DayTimeService>(s => s.RestartDay()),
        "dusk" => With<LightSystemService>(s => s.BeginDusk(1f)),
        "blackout" => With<LightSystemService>(s => s.EnterTurningOff()),
        "creature_harmless" => With<EnemyService>(s => s.IsHarmless = true),
        "creature_dangerous" => With<EnemyService>(s => s.IsHarmless = false),
        "creature_leaves" => With<EnemyService>(s => s.StandDownForNight()),
        "coffee" or "apple" or "banana" or "lemon" or "pear" => Eat(request.Action),
        "jumpscare" => Jumpscare.Start(),
        _ => Reply.Fail(Codes.UnknownAction, $"Unknown action \"{request.Action}\"."),
    };

    private static Reply With<T>(Action<T> act) where T : Il2CppObjectBase
    {
        var service = Services.Get<T>();
        if (service == null) return Services.NotInGame<T>();
        act(service);
        return Reply.Done;
    }

    private static Reply Eat(string food)
    {
        var status = Services.Get<StatusService>();
        if (status == null) return Services.NotInGame<StatusService>();
        // It returns the new effect's id, which RemoveStatusEffect takes, and nothing when none was added.
        return string.IsNullOrEmpty(status.ApplyStatusEffect(food))
            ? Reply.Fail(Codes.Failed, $"StatusService didn't apply \"{food}\".")
            : Reply.Done;
    }
}
