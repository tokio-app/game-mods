//! When a mod's own timed effect ends, in the game's seconds: more seconds add to one still running.

/// When an effect ends, in game seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timer(Option<f64>);

impl Timer {
    /// Starts it, or adds the seconds to it while it runs. Says whether it was running.
    pub fn add(&mut self, now: f64, seconds: f64) -> bool {
        match self.0 {
            Some(end) if end > now => {
                self.0 = Some(end + seconds);
                true
            }
            _ => {
                self.0 = Some(now + seconds);
                false
            }
        }
    }

    pub fn on(&self) -> bool {
        self.0.is_some()
    }

    /// The seconds until it ends.
    pub fn left(&self, now: f64) -> Option<f64> {
        self.0.map(|end| (end - now).max(0.0))
    }

    /// True once, on the first frame past its end.
    pub fn ended(&mut self, now: f64) -> bool {
        let ended = self.0.is_some_and(|end| now >= end);
        if ended {
            self.0 = None;
        }
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_adds_seconds_while_it_runs() {
        let mut t = Timer::default();
        assert!(!t.add(100.0, 10.0));
        assert!(t.add(105.0, 10.0), "still running");
        assert!(!t.ended(119.9));
        assert_eq!(t.left(116.0), Some(4.0));
        assert!(t.ended(120.0));
        assert!(!t.on() && t.left(120.0).is_none());
        assert!(!t.ended(121.0), "ends once");
    }

    #[test]
    fn a_timer_past_its_end_starts_over() {
        let mut t = Timer::default();
        t.add(0.0, 5.0);
        // Ran out, but no frame saw it end yet: it starts from now, not from its old end
        assert!(!t.add(8.0, 5.0));
        assert!(!t.ended(12.9));
        assert!(t.ended(13.0));
    }
}
