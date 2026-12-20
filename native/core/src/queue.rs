//! Hands requests from the socket's thread to the game's main thread, whose per-frame tick takes
//! them all. Nothing waits: the main thread replies through each item's own channel.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Queue<T> {
    items: Mutex<VecDeque<(T, Instant)>>,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Queue<T> {
    pub const fn new() -> Self {
        Queue { items: Mutex::new(VecDeque::new()) }
    }

    pub fn push(&self, item: T) {
        self.lock().push_back((item, Instant::now()));
    }

    /// Everything queued, with when it was queued.
    pub fn take_all(&self) -> VecDeque<(T, Instant)> {
        std::mem::take(&mut *self.lock())
    }

    /// What waited longer than `age` at `now`. Since each tick takes everything, these saw no tick.
    pub fn take_older_than(&self, age: Duration, now: Instant) -> Vec<T> {
        let mut items = self.lock();
        let mut old = Vec::new();
        while items.front().is_some_and(|(_, queued)| now.saturating_duration_since(*queued) > age) {
            old.push(items.pop_front().unwrap().0);
        }
        old
    }

    // A panic while holding the lock leaves the queue usable
    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(T, Instant)>> {
        self.items.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_everything_in_order() {
        let queue = Queue::new();
        queue.push(1);
        queue.push(2);
        let all: Vec<_> = queue.take_all().into_iter().map(|(item, _)| item).collect();
        assert_eq!(all, [1, 2]);
        assert!(queue.take_all().is_empty());
    }

    #[test]
    fn takes_only_what_waited_too_long() {
        let queue = Queue::new();
        queue.push("old");
        std::thread::sleep(Duration::from_millis(30));
        queue.push("new");
        let now = Instant::now();
        assert_eq!(queue.take_older_than(Duration::from_millis(20), now), ["old"]);
        assert!(queue.take_older_than(Duration::from_millis(20), now).is_empty());
        assert_eq!(queue.take_older_than(Duration::ZERO, now + Duration::from_millis(1)), ["new"]);
    }
}
