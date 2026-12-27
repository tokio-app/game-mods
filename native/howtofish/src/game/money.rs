//! The money everybody in the game shares: dollars, and euros on some islands. The host's game keeps it.

use super::timed::On;
use super::Me;
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::protocol::{not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, field, method};

/// The game's Currency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Money {
    Dollars,
    Euros,
}

use Money::*;

impl Money {
    fn now(self) -> Result<i32, String> {
        let there = match self {
            Dollars => field!("", "MoneyManager", "<Money>k__BackingField"),
            Euros => field!("", "MoneyManager", "<Euro>k__BackingField"),
        };
        Ok(there?.get_static())
    }
}

/// So much more of it.
pub fn give(me: &Me, money: Money, more: i32) -> Done {
    me.hosting()?;
    // The game adds it up in an int, which would come out below zero past its end
    Ok(change(me, money, i64::from(more.min(i32::MAX - money.now()?)))?)
}

/// So much of it gone, as far as there is.
pub fn take(me: &Me, money: Money, fewer: i32) -> Done {
    some(me, money)?;
    Ok(change(me, money, -i64::from(fewer))?)
}

/// So much more, in percent of the dollars there are.
pub fn cash(me: &Me, percent: i32) -> Done {
    let now = some(me, Dollars)?;
    give(me, Dollars, share(now, percent).min(i64::from(i32::MAX)) as i32)
}

/// So much gone, in percent of the dollars there are.
pub fn robbery(me: &Me, percent: i32) -> Done {
    let now = some(me, Dollars)?;
    Ok(change(me, Dollars, -share(now, percent.min(100)))?)
}

/// `not_now` without any to take a part of.
fn some(me: &Me, money: Money) -> Result<i32, Reply> {
    me.hosting()?;
    match money.now()? {
        now if now > 0 => Ok(now),
        _ => Err(not_now("There's no money.")),
    }
}

/// The game's own way, with its sound and the number that flies up.
fn change(me: &Me, money: Money, by: i64) -> Result<(), String> {
    let change =
        if by < 0 { method!("", "MoneyManager", "RemoveMoney", 3) } else { method!("", "MoneyManager", "AddMoney", 3) };
    PURSES.with_borrow_mut(|purses| purses[money as usize].ours(by));
    let mut by = by.unsigned_abs().min(i32::MAX as u64) as i32;
    change?.call(null_mut(), &mut [arg(&mut by), me.player, arg(&mut { money as i32 })])?;
    Ok(())
}

/// A percentage of an amount, one at least.
fn share(of: i32, percent: i32) -> i64 {
    (i64::from(of) * i64::from(percent) / 100).max(1)
}

/// One of the moneys while an effect changes what the player earns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Purse {
    // What there was on the frame before, None while no effect looks
    before: Option<i32>,
    // What viewers gave that hasn't come in yet
    ours: i64,
}

thread_local! {
    static PURSES: RefCell<[Purse; 2]> = RefCell::default();
}

impl Purse {
    fn ours(&mut self, by: i64) {
        if self.before.is_some() {
            self.ours += by.max(0);
        }
    }

    /// What the player earned since the frame before, without what viewers gave.
    fn earned(&mut self, now: i32) -> i64 {
        let more = i64::from(now) - i64::from(self.before.replace(now).unwrap_or(now));
        let ours = more.clamp(0, self.ours);
        self.ours -= ours;
        (more - ours).max(0)
    }
}

/// On every frame: what the player earns pays double, or half, or as ever with both.
pub fn tick(me: &Me, on: &On) -> Result<(), String> {
    let (double, half) = (on.is("double_pay"), on.is("half_pay"));
    for money in [Dollars, Euros] {
        if double == half {
            PURSES.with_borrow_mut(|purses| purses[money as usize] = Purse::default());
            continue;
        }
        let now = money.now()?;
        let earned = PURSES.with_borrow_mut(|purses| purses[money as usize].earned(now));
        let more = if double { earned } else { -(earned / 2) };
        if more != 0 {
            change(me, money, more)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percentage_is_a_dollar_at_least() {
        assert_eq!(share(200, 50), 100);
        assert_eq!(share(3, 10), 1);
        assert_eq!(share(i32::MAX, 200), 2 * i64::from(i32::MAX));
    }

    #[test]
    fn what_viewers_give_and_what_is_spent_is_not_earned() {
        let mut purse = Purse::default();
        // No effect looks yet
        purse.ours(50);
        assert_eq!(purse.earned(100), 0);
        assert_eq!(purse.earned(130), 30);
        purse.ours(500);
        assert_eq!(purse.earned(130), 0);
        // A fish sold in the moment the viewer's money came in
        assert_eq!(purse.earned(650), 20);
        assert_eq!(purse.earned(400), 0);
        purse.ours(-10);
        assert_eq!(purse.earned(405), 5);
    }
}
