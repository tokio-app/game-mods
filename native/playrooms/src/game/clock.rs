//! The shift's countdown. DayTimeService keeps its phase's time in _timer: by day it counts up to
//! _currentDayDuration, by night up from below to 0, and the HUD shows what's left of either.

use super::{busy, not_now, Done};
use tokio_mod_core::runtime::{field, method, unbox_bool, Obj};

// DayTimeService's phases: 0 day, 1 dusk, 2 night, 3 dawn
const DAY: i32 = 0;
const NIGHT: i32 = 2;

// Night comes only when the clock runs out on its own (the streamer's call): taking time away stops
// this short of the day's end
const DAY_LEFT_AT_LEAST: f32 = 10.0;

// The timer is a float: much past this much left, a frame's step rounds away and the clock stops
const LEFT_AT_MOST: f32 = 100_000.0;

fn phase(day: Obj) -> Result<i32, String> {
    Ok(field!("TwoPixels.DayTime", "DayTimeService", "_phase")?.get(day))
}

/// Ends the night.
pub fn sunrise(day: Obj) -> Done {
    match phase(day)? {
        NIGHT => method!("TwoPixels.DayTime", "DayTimeService", "WakeUp", 0)?.call(day, &mut [])?,
        DAY => return Err(not_now("It's day.")),
        _ => return Err(busy("Between day and night")),
    };
    Ok(())
}

/// Starts the day over. The game's own does nothing by night, so a new day starts then.
pub fn restart(day: Obj) -> Done {
    if phase(day)? != DAY {
        return sunrise(day);
    }
    method!("TwoPixels.DayTime", "DayTimeService", "RestartDay", 0)?.call(day, &mut [])?;
    Ok(())
}

/// Adds seconds to the day or night left, or takes them away when negative.
pub fn shift(day: Obj, seconds: f32) -> Done {
    let started = method!("TwoPixels.DayTime", "DayTimeService", "get_HasStarted", 0)?.call(day, &mut [])?;
    if !unbox_bool(started)? {
        return Err(busy("The day hasn't started"));
    }
    let timer = field!("TwoPixels.DayTime", "DayTimeService", "_timer")?;
    let now: f32 = timer.get(day);
    let next = match phase(day)? {
        DAY => {
            let duration: f32 = field!("TwoPixels.DayTime", "DayTimeService", "_currentDayDuration")?.get(day);
            day_timer(now, duration, seconds)
        }
        // At 0 the game brings the morning by itself
        NIGHT => (now - seconds).clamp(-LEFT_AT_MOST, 0.0),
        _ => return Err(busy("Between day and night")),
    };
    timer.set(day, next);
    Ok(())
}

// Past a whole day left too: below 0 the timer just counts up longer, and the day's progress
// (NormalizedTime) clamps, read only by the holiday event. At none left the game turns to dusk.
fn day_timer(timer: f32, duration: f32, seconds: f32) -> f32 {
    if seconds >= 0.0 {
        (timer - seconds).max(duration - LEFT_AT_MOST)
    } else {
        timer.max((timer - seconds).min(duration - DAY_LEFT_AT_LEAST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_and_takes_day_time_within_the_limits() {
        // 600 s day, 100 s gone
        assert_eq!(day_timer(100.0, 600.0, 50.0), 50.0);
        assert_eq!(day_timer(100.0, 600.0, 1e8), 600.0 - LEFT_AT_MOST);
        assert_eq!(day_timer(100.0, 600.0, -50.0), 150.0);
        // Never under 10 s left, and never adds time back by taking it
        assert_eq!(day_timer(100.0, 600.0, -1e8), 590.0);
        assert_eq!(day_timer(595.0, 600.0, -50.0), 595.0);
    }
}
