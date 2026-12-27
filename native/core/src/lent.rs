//! What viewers hand over and take away, like a game's tools: until the save is loaded again, or for some seconds,
//! after which the player has what they had.

use crate::timer::Timer;

/// How an action's id ends: whether it hands the thing over, and whether only for some seconds.
pub const WAYS: [(&str, bool, bool); 4] =
    [("_on", true, false), ("_off", false, false), ("_lend", true, true), ("_take", false, true)];

/// Each thing's actions, in the order of `WAYS`, and whether each takes an amount: its seconds.
pub fn actions<'a>(things: impl IntoIterator<Item = &'a str>) -> Vec<(String, bool)> {
    let each = |thing: &str| WAYS.map(|(end, _, timed)| (format!("{thing}{end}"), timed));
    things.into_iter().flat_map(each).collect()
}

/// What viewers said last about one thing: that the player has it, or not.
#[derive(Clone, Copy, Debug, Default)]
pub struct Said {
    // Until the save is loaded again
    kept: Option<bool>,
    // For now, and until when
    for_now: Option<bool>,
    until: Timer,
}

impl Said {
    /// Whether the player has it, if viewers said anything about it.
    pub fn has(&self) -> Option<bool> {
        self.for_now.or(self.kept)
    }

    /// Whether saying it changes something for a player who has it now or not. Lent for now, it can still be handed over
    /// for good; lent again, it stays longer.
    pub fn changes(&self, has: bool, on: bool, timed: bool) -> bool {
        has != on || if timed { self.for_now == Some(on) } else { self.for_now.is_some() }
    }

    /// From now on, or for so many seconds from `now`: more of the same add to them.
    pub fn say(&mut self, on: bool, seconds: Option<(f64, f64)>) {
        let Some((now, seconds)) = seconds else {
            *self = Said { kept: Some(on), ..Said::default() };
            return;
        };
        if self.for_now != Some(on) {
            *self = Said { kept: self.kept, for_now: Some(on), until: Timer::default() };
        }
        self.until.add(now, seconds);
    }

    /// Whether what was said for now is over, once.
    pub fn over(&mut self, now: f64) -> bool {
        let over = self.until.ended(now);
        if over {
            self.for_now = None;
        }
        over
    }

    /// Whether something was said for now only.
    pub fn for_now(&self) -> bool {
        self.for_now.is_some()
    }

    /// Which of its `WAYS` it's lent or taken for now, and the seconds left.
    pub fn left(&self, now: f64) -> Option<(usize, f64)> {
        let (on, left) = (self.for_now?, self.until.left(now)?);
        WAYS.iter().position(|(_, way, timed)| *timed && *way == on).map(|way| (way, left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whats_said_for_now_goes_over_the_rest_until_its_over() {
        let mut said = Said::default();
        assert_eq!(said.has(), None);
        said.say(true, None);
        said.say(false, Some((100.0, 10.0)));
        assert_eq!(said.has(), Some(false));
        // More of the same add their seconds
        said.say(false, Some((105.0, 10.0)));
        assert_eq!(said.left(116.0), Some((3, 4.0)));
        assert!(!said.over(119.0));
        assert!(said.over(120.0));
        assert_eq!((said.has(), said.left(120.0)), (Some(true), None));
        // The other way starts over
        said.say(false, Some((200.0, 100.0)));
        said.say(true, Some((210.0, 5.0)));
        assert!(said.over(215.0));
    }

    #[test]
    fn nobody_hands_over_what_the_player_has() {
        let mut said = Said::default();
        assert!(said.changes(false, true, false) && said.changes(true, false, true));
        assert!(!said.changes(true, true, false) && !said.changes(true, true, true));
        // Lent, it can stay longer or for good
        said.say(true, Some((0.0, 10.0)));
        assert!(said.changes(true, true, true) && said.changes(true, true, false));
        said.say(true, None);
        assert!(!said.changes(true, true, false) && !said.changes(true, true, true));
    }

    #[test]
    fn each_thing_has_its_four_actions() {
        let actions = actions(["fork", "cart"]);
        assert_eq!(actions.len(), 8);
        assert!(actions.contains(&("fork_on".into(), false)) && actions.contains(&("cart_take".into(), true)));
    }
}
