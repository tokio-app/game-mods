using Tokio.Mods;
using TwoPixels.DayTime;
using UnityEngine;

namespace Tokio.Playrooms;

/// <summary>
/// The shift's countdown. DayTimeService keeps its phase's time in _timer: by day it counts up to
/// _currentDayDuration, by night up from below to 0, and the HUD shows what's left of either.
/// </summary>
internal static class Clock
{
    // DayTimeService's phases: 0 day, 1 dusk, 2 night, 3 dawn.
    private const int Day = 0;
    private const int Night = 2;

    // Night comes only when the clock runs out on its own (the streamer's call): taking time away stops
    // this short of the day's end
    private const float DayLeftAtLeast = 10f;

    // The timer is a float: much past this much left, a frame's step rounds away and the clock stops
    private const float LeftAtMost = 100_000f;

    /// <summary>Adds seconds to the day or night left, or takes them away when negative.</summary>
    public static Reply Shift(int seconds)
    {
        var clock = Services.Get<DayTimeService>();
        if (clock == null) return Services.NotInGame<DayTimeService>();
        if (!clock.HasStarted) return Reply.Fail(Codes.NotNow, "The day hasn't started");
        switch ((int)clock._phase)
        {
            case Day:
                // Past a whole day left too: below 0 the timer just counts up longer, and the day's progress
                // (NormalizedTime) clamps, read only by the holiday event. At none left the game turns to dusk.
                var floor = clock._currentDayDuration - DayLeftAtLeast;
                clock._timer = seconds >= 0
                    ? Mathf.Max(clock._timer - seconds, clock._currentDayDuration - LeftAtMost)
                    : Mathf.Max(clock._timer, Mathf.Min(clock._timer - seconds, floor));
                return Reply.Done;
            case Night:
                // At 0 the game brings the morning by itself
                clock._timer = Mathf.Clamp(clock._timer - seconds, -LeftAtMost, 0f);
                return Reply.Done;
            default:
                return Reply.Fail(Codes.NotNow, "Between day and night");
        }
    }
}
