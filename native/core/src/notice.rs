//! What a mod tells the streamer on the game's screen: what just happened, and a line for what still runs. Both name
//! the actions as Tokio does, in its language. Where they're drawn is each game's business: in its own messages and
//! lists, or in ours (`hud`). No game here, so `cargo test` covers it.

use crate::protocol::{Reply, Request, BUSY};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// What's left of an action that still runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Left {
    /// The seconds until it ends.
    Seconds(f64),
    /// How many are left of all that came, like the balls of a rain. A game says 0 too: more may wait in Tokio.
    Count(i64),
    /// It's on until something else turns it off.
    On,
}

/// In place of an action, for the one counter of several: how many are left of all that viewers sent of something, whatever
/// the action.
pub const COUNTER: &str = "";

/// A line of what still runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub action: &'static str,
    /// The action's name, or what the counter counts, without what a game's rich text would take for a tag.
    pub name: String,
    /// "8 s", or "6,750 / 10,000" for the balls of a rain and "6,750" for the counter; empty for what has no end.
    pub amount: String,
    /// How full its clock is, from 1 to 0.
    pub full: f32,
}

/// Something that comes bit by bit, like the balls of a rain.
#[derive(Default)]
struct Sent {
    // All the game took since the last time none was left
    taken: i64,
    // Those Tokio still has, by its last word on them, and when that was
    waiting: i64,
    heard: Option<Instant>,
}

struct Shown {
    line: Line,
    // The most seconds it had left: its clock is full there
    whole: f64,
    // Whether it counts what comes
    counts: bool,
    // When its number last changed, and when the last of a rain came
    said: Instant,
    over: Option<Instant>,
}

#[derive(Default)]
struct Notices {
    // What Tokio calls each action, as it last sent it
    names: HashMap<String, String>,
    sent: HashMap<String, Sent>,
    shown: Vec<Shown>,
}

// How long a rain's line stays once the last came, so a short one can be read and a gift's streak is one rain
const STAYS: Duration = Duration::from_millis(1500);
// A rain's number changes on every frame: this often it can be read
const EVERY: Duration = Duration::from_millis(100);
// Tokio sends what waits again every second: what it hasn't for this long isn't coming
const FORGOTTEN: Duration = Duration::from_secs(3);

thread_local! {
    static NOTICES: RefCell<Notices> = RefCell::default();
}

/// Before a request runs.
pub(crate) fn heard(request: &Request) {
    NOTICES.with_borrow_mut(|notices| {
        for (key, name) in [(request.action.as_str(), &request.name), (COUNTER, &request.counts)] {
            if let Some(name) = name {
                notices.names.insert(key.into(), name.clone());
            }
        }
    });
}

/// After it ran: the ones it brings still wait in Tokio while the game is busy.
pub(crate) fn answered(request: &Request, reply: &Reply) {
    let busy = matches!(reply, Reply::Fail { code: BUSY, .. });
    let waiting = request.waiting + if busy { i64::from(request.amount) } else { 0 };
    NOTICES.with_borrow_mut(|notices| {
        let key = if request.counts.is_some() { COUNTER } else { &request.action };
        let sent = notices.sent.entry(key.into()).or_default();
        (sent.waiting, sent.heard) = (waiting, Some(Instant::now()));
    });
}

/// The game took so many of something that comes bit by bit.
pub fn taken(action: &str, amount: i64) {
    NOTICES.with_borrow_mut(|notices| notices.sent.entry(action.into()).or_default().taken += amount);
}

/// Nothing more comes of what was sent. What has seconds left runs on.
pub(crate) fn stop() {
    NOTICES.with_borrow_mut(|notices| {
        notices.sent.clear();
        notices.shown.retain(|shown| !shown.counts);
    });
}

/// What just happened, who set it off and with what: "Ana (Rose): Blackout 10 s".
pub fn what(request: &Request) -> String {
    let mut what = request.text.clone().unwrap_or_else(|| in_words(&request.action));
    if request.amount >= 1_000 {
        // As the lines write it
        what = what.replacen(&request.amount.to_string(), &grouped(request.amount.into(), thousands()), 1);
    }
    match (&request.who, &request.cause) {
        (Some(who), Some(cause)) => format!("{who} ({cause}): {what}"),
        (Some(from), None) | (None, Some(from)) => format!("{from}: {what}"),
        (None, None) => what,
    }
}

/// Without what rich text takes for a tag, which a viewer's name mustn't be able to write.
pub fn plain(text: &str) -> String {
    text.replace(['<', '>'], "")
}

/// An action Tokio sent without its name.
fn in_words(action: &str) -> String {
    action.replace('_', " ")
}

/// The lines for what still runs, in the order it started. On every frame.
pub fn lines(running: &[(&'static str, Left)]) -> Vec<Line> {
    NOTICES.with_borrow_mut(|notices| notices.lines(running, Instant::now(), thousands()))
}

impl Notices {
    fn lines(&mut self, running: &[(&'static str, Left)], now: Instant, thousands: &str) -> Vec<Line> {
        self.shown.retain(|shown| running.iter().any(|(action, _)| *action == shown.line.action));
        for (action, left) in running {
            let at = self.shown.iter().position(|shown| shown.line.action == *action);
            let mut whole = 0.0;
            let (amount, full) = match *left {
                Left::On => (String::new(), 1.0),
                Left::Seconds(left) => {
                    whole = at.map_or(0.0, |at| self.shown[at].whole).max(left);
                    (format!("{} s", left.ceil()), left / whole.max(f64::MIN_POSITIVE))
                }
                Left::Count(left) => {
                    let mut sent = self.sent.get_mut(*action);
                    let (taken, waiting) = sent.as_ref().map_or((0, 0), |sent| {
                        let forgotten = sent.heard.is_none_or(|heard| now.duration_since(heard) > FORGOTTEN);
                        (sent.taken, if forgotten { 0 } else { sent.waiting })
                    });
                    let left = left + waiting;
                    let over = at.map(|at| &mut self.shown[at].over);
                    if left > 0 {
                        over.into_iter().for_each(|over| *over = None);
                    } else if over.is_none_or(|over| now.duration_since(*over.get_or_insert(now)) >= STAYS) {
                        if let Some(sent) = &mut sent {
                            sent.taken = 0;
                        }
                        self.shown.retain(|shown| shown.line.action != *action);
                        continue;
                    }
                    let whole = (taken + waiting).max(left).max(1);
                    let mut amount = grouped(left, thousands);
                    if *action != COUNTER {
                        amount = format!("{amount} / {}", grouped(whole, thousands));
                    }
                    (amount, left as f64 / whole as f64)
                }
            };
            let (full, counts) = (full as f32, matches!(left, Left::Count(_)));
            let Some(at) = at else {
                let name = plain(self.names.get(*action).unwrap_or(&in_words(action)));
                let line = Line { action, name, amount, full };
                self.shown.push(Shown { line, whole, counts, said: now, over: None });
                continue;
            };
            let shown = &mut self.shown[at];
            (shown.whole, shown.line.full) = (whole, full);
            let soon = now.duration_since(shown.said) < EVERY && shown.over.is_none();
            if shown.line.amount != amount && !(soon && counts) {
                (shown.line.amount, shown.said) = (amount, now);
            }
        }
        self.shown.iter().map(|shown| shown.line.clone()).collect()
    }
}

/// A whole number with its thousands apart.
fn grouped(number: i64, thousands: &str) -> String {
    let digits = number.to_string();
    let first = (digits.len() - 1) % 3 + 1;
    let mut text = digits[..first].to_string();
    for group in digits.as_bytes()[first..].chunks(3) {
        text.push_str(thousands);
        text.extend(group.iter().map(|digit| *digit as char));
    }
    text
}

extern "system" {
    fn GetLocaleInfoEx(locale: *const u16, kind: u32, data: *mut u16, size: i32) -> i32;
}

/// What Windows puts between the thousands for this user, as the games write their own numbers.
fn thousands() -> &'static str {
    static THOUSANDS: OnceLock<String> = OnceLock::new();
    THOUSANDS.get_or_init(|| {
        const LOCALE_STHOUSAND: u32 = 0xF;
        let mut text = [0u16; 8];
        let size = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_STHOUSAND, text.as_mut_ptr(), text.len() as i32) };
        let text = String::from_utf16_lossy(&text[..(size - 1).max(0) as usize]);
        // A narrow or fixed space, which few games' fonts have
        if text.is_ascii() {
            text
        } else {
            " ".into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(action: &str, amount: i32, waiting: i64) -> Request {
        Request { action: action.into(), amount, waiting, ..Request::default() }
    }

    #[test]
    fn a_notice_says_what_happened_who_did_it_and_why() {
        let line = |who: Option<&str>, cause: Option<&str>, text: Option<&str>| {
            let some = |s: Option<&str>| s.map(String::from);
            what(&Request { who: some(who), cause: some(cause), text: some(text), ..request("carrot_rain", 0, 0) })
        };
        assert_eq!(line(Some("Ana"), Some("Rose"), Some("Carrot rain ×50")), "Ana (Rose): Carrot rain ×50");
        assert_eq!(line(Some("Ana"), None, Some("Carrot rain")), "Ana: Carrot rain");
        assert_eq!(line(None, Some("Music change"), Some("Carrot rain")), "Music change: Carrot rain");
        assert_eq!(line(None, None, None), "carrot rain");
        let many = Request { text: Some("Carrot rain ×5000".into()), ..request("carrot_rain", 5_000, 0) };
        assert_eq!(what(&many), format!("Carrot rain ×5{}000", thousands()));
        assert_eq!(plain("<size=900>Ana"), "size=900Ana");
    }

    #[test]
    fn a_clock_empties_and_fills_up_again_with_more_seconds() {
        let (mut notices, now) = (Notices::default(), Instant::now());
        notices.names.insert("fly".into(), "Fly <3".into());
        let mut turn = |left: f64| {
            let line = notices.lines(&[("fly", Left::Seconds(left))], now, ",").remove(0);
            (line.name, line.amount, line.full)
        };
        let shows = |amount: &str, full| ("Fly 3".to_string(), amount.to_string(), full);
        assert_eq!(turn(10.0), shows("10 s", 1.0));
        assert_eq!(turn(9.5), shows("10 s", 0.95));
        assert_eq!(turn(4.0), shows("4 s", 0.4));
        // Three more seconds, then more than it ever had
        assert_eq!(turn(7.0), shows("7 s", 0.7));
        assert_eq!(turn(20.0), shows("20 s", 1.0));
        assert_eq!(turn(0.0), shows("0 s", 0.0));
        assert_eq!(notices.lines(&[], now, ","), []);
    }

    #[test]
    fn a_rain_says_whats_left_of_all_that_was_sent() {
        let (mut notices, start) = (Notices::default(), Instant::now());
        let at = |millis| start + Duration::from_millis(millis);
        let show = |notices: &mut Notices, left, millis| {
            let lines = notices.lines(&[("rain", Left::Count(left))], at(millis), ",");
            lines.into_iter().next().map(|line| line.amount)
        };
        let some = |amount: &str| Some(amount.to_string());
        assert_eq!(show(&mut notices, 0, 0), None);
        notices.sent.entry("rain".into()).or_default().taken += 1_000;
        assert_eq!(show(&mut notices, 990, 0), some("990 / 1,000"));
        // Too soon to be read, then a gift adds to it
        assert_eq!(show(&mut notices, 980, 50), some("990 / 1,000"));
        notices.sent.get_mut("rain").unwrap().taken += 500;
        assert_eq!(show(&mut notices, 700, 200), some("700 / 1,500"));
        // The last ones, for a moment
        assert_eq!(show(&mut notices, 0, 300), some("0 / 1,500"));
        assert_eq!(show(&mut notices, 0, 1_700), some("0 / 1,500"));
        assert_eq!(show(&mut notices, 0, 1_800), None);
        // The next rain is another
        notices.sent.get_mut("rain").unwrap().taken += 20;
        assert_eq!(show(&mut notices, 20, 2_000), some("20 / 20"));
    }

    #[test]
    fn a_rain_counts_what_still_waits_in_tokio() {
        NOTICES.take();
        let amount =
            |left| lines(&[("rain", Left::Count(left))]).first().map(|line| line.amount.replace(thousands(), ""));
        let some = |amount: &str| Some(amount.to_string());
        // The game took 10,000 of 25,000
        taken("rain", 10_000);
        answered(&request("rain", 10_000, 15_000), &Reply::Done);
        assert_eq!(amount(10_000), some("25000 / 25000"));
        // It has no room for the next ones yet
        std::thread::sleep(EVERY);
        answered(&request("rain", 10_000, 5_000), &Reply::fail(BUSY, ""));
        assert_eq!(amount(4_000), some("19000 / 25000"));
        // None of its own left, and Tokio still has some
        std::thread::sleep(EVERY);
        assert_eq!(amount(0), some("15000 / 25000"));
        // A pause drops them all
        stop();
        assert_eq!(amount(0), None);
    }

    #[test]
    fn a_counter_says_how_many_are_left_of_all_that_several_actions_sent() {
        NOTICES.take();
        let counter = |left| {
            let line = lines(&[(COUNTER, Left::Count(left))]).into_iter().next()?;
            Some(format!("{} {}", line.amount, line.name))
        };
        let balls = |action, amount, waiting| Request {
            counts: Some("Balls".into()),
            name: Some("Rain balls".into()),
            ..request(action, amount, waiting)
        };
        assert_eq!(counter(0), None);
        for (rain, amount, waiting) in [("rain_balls", 300, 120), ("rain_rainbow", 20, 100)] {
            heard(&balls(rain, amount, waiting));
            answered(&balls(rain, amount, waiting), &Reply::Done);
        }
        // 20 were picked up, and Tokio has 100 more
        assert_eq!(counter(300).as_deref(), Some("400 Balls"));
    }

    #[test]
    fn what_tokio_no_longer_sends_isnt_waited_for() {
        let mut notices = Notices::default();
        let start = Instant::now();
        notices.sent.insert("rain".into(), Sent { taken: 0, waiting: 500, heard: Some(start) });
        let shown = |notices: &mut Notices, secs| {
            notices.lines(&[("rain", Left::Count(0))], start + Duration::from_secs(secs), ",").len()
        };
        assert_eq!(shown(&mut notices, 2), 1);
        shown(&mut notices, 4);
        assert_eq!(shown(&mut notices, 6), 0);
    }

    #[test]
    fn lines_stay_in_the_order_they_started() {
        let (mut notices, now) = (Notices::default(), Instant::now());
        let mut order = |running: &[(&'static str, Left)]| {
            notices.lines(running, now, ",").iter().map(|line| line.action).collect::<Vec<_>>()
        };
        assert_eq!(order(&[("fly", Left::Seconds(5.0))]), ["fly"]);
        assert_eq!(order(&[("calm", Left::On), ("fly", Left::Seconds(4.0))]), ["fly", "calm"]);
        assert_eq!(order(&[("calm", Left::On)]), ["calm"]);
    }

    #[test]
    fn numbers_have_their_thousands_apart() {
        for (number, text) in
            [(0, "0"), (999, "999"), (1_000, "1.000"), (25_300, "25.300"), (100_000_000, "100.000.000")]
        {
            assert_eq!(grouped(number, "."), text);
        }
        assert!(thousands().chars().count() <= 1, "{:?}", thousands());
    }
}
