using System;
using System.Collections.Generic;
using Il2CppInterop.Runtime.InteropTypes;
using Tokio.Mods;
using TwoPixels.DayTime;
using TwoPixels.Enemy;
using TwoPixels.LightSystem;

namespace Tokio.Playrooms;

/// <summary>The actions Tokio can send (its MOD_ACTIONS.playrooms), run on the main thread.</summary>
internal static class Actions
{
    /// <summary>Each action id, and whether it takes an amount.</summary>
    public static readonly IReadOnlyDictionary<string, bool> Catalog = WithEffects(new Dictionary<string, bool>
    {
        ["rain_balls"] = true,
        ["rain_balls_around"] = true,
        ["rain_golden"] = true,
        ["rain_rainbow"] = true,
        ["ball_burst"] = true,
        ["clean_balls"] = true,
        ["clean_balls_around"] = true,
        ["add_time"] = true,
        ["remove_time"] = true,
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
        ["jumpscare"] = false,
        ["creature_kill"] = false,
    });

    public static Reply Run(Request request) => request.Action switch
    {
        "rain_balls" => Balls.Rain(request.Amount, Balls.Kind.Plain, Balls.Place.InView),
        "rain_balls_around" => Balls.Rain(request.Amount, Balls.Kind.Plain, Balls.Place.Around),
        "rain_golden" => Balls.Rain(request.Amount, Balls.Kind.Golden, Balls.Place.InView),
        "rain_rainbow" => Balls.Rain(request.Amount, Balls.Kind.Rainbow, Balls.Place.InView),
        "ball_burst" => Balls.Rain(request.Amount, Balls.Kind.Plain, Balls.Place.Burst),
        "clean_balls" => Balls.Clean(request.Amount, around: false),
        "clean_balls_around" => Balls.Clean(request.Amount, around: true),
        "add_time" => Clock.Shift(request.Amount),
        "remove_time" => Clock.Shift(-request.Amount),
        "night" => With<DayTimeService>(s => s.BeginNightNow()),
        "sunrise" => With<DayTimeService>(s => s.WakeUp()),
        "restart_day" => With<DayTimeService>(s => s.RestartDay()),
        "dusk" => With<LightSystemService>(s => s.BeginDusk(1f)),
        "blackout" => With<LightSystemService>(s => s.EnterTurningOff()),
        "creature_harmless" => With<EnemyService>(s => s.IsHarmless = true),
        "creature_dangerous" => With<EnemyService>(s => s.IsHarmless = false),
        "creature_leaves" => With<EnemyService>(s => s.StandDownForNight()),
        "coffee" or "apple" or "banana" or "lemon" or "pear" => Foods.Eat(request.Action),
        "jumpscare" => Jumpscare.Start(),
        "creature_kill" => Jumpscare.Kill(),
        var id when Effects.Catalog.ContainsKey(id) => Effects.Run(request),
        _ => Reply.Fail(Codes.UnknownAction, $"Unknown action \"{request.Action}\"."),
    };

    // The game's viewer effects are actions too
    private static Dictionary<string, bool> WithEffects(Dictionary<string, bool> actions)
    {
        foreach (var (id, effect) in Effects.Catalog) actions.Add(id, effect.Amount);
        return actions;
    }

    private static Reply With<T>(Action<T> act) where T : Il2CppObjectBase
    {
        var service = Services.Get<T>();
        if (service == null) return Services.NotInGame<T>();
        act(service);
        return Reply.Done;
    }
}
