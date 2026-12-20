//! The requests' way from the socket's thread to the game's main thread: the socket's thread
//! queues each one (`handle`), and the game's tick source runs them all once a frame (`frame`).
//! A watchdog answers the ones that wait while nothing ticks.

use crate::connection::Outbox;
use crate::log::{self, Once};
use crate::protocol::{self, Parsed, Reply, Request, BUSY, FAILED, NOT_IN_GAME};
use crate::queue::Queue;
use crate::runtime::Obj;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// A request waiting for the main thread, with where its reply goes
struct Job {
    request: Request,
    outbox: Outbox,
}

static JOBS: Queue<Job> = Queue::new();

// No tick for this long means the game isn't where actions run: its main menu, or loading
const NO_SHIFT_AFTER: Duration = Duration::from_secs(1);
// Nothing ticks while the game loads, so this soon after a tick a request waits (busy) for it
const LOADING_FOR: Duration = Duration::from_secs(60);
static LAST_TICK: Mutex<Option<Instant>> = Mutex::new(None);
// Tokio gives up at 10 s, so what waited longer than this mustn't run late
const MAX_WAIT: Duration = Duration::from_secs(9);

/// On the socket's thread: never touches the game.
pub(crate) fn handle(text: &str, outbox: &Outbox) {
    static CATALOG: OnceLock<Vec<(&str, bool)>> = OnceLock::new();
    let Some(game) = crate::game() else { return };
    match protocol::parse(text, CATALOG.get_or_init(game.catalog)) {
        Parsed::Request(request) => JOBS.push(Job { request, outbox: outbox.clone() }),
        Parsed::Refuse(id, reply) => {
            let _ = outbox.send(Some(reply.to_json(id)));
        }
        Parsed::Ignore => log::write("Ignored a message from Tokio without a valid id."),
    }
}

/// Without ticks nothing takes the queue, so a request that saw none for a second is answered here.
pub(crate) fn watch() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(200));
        let now = Instant::now();
        for job in JOBS.take_older_than(NO_SHIFT_AFTER, now) {
            let reply = no_tick_reply(*LAST_TICK.lock().unwrap_or_else(|e| e.into_inner()), now);
            let _ = job.outbox.send(Some(reply.to_json(job.request.id)));
        }
    });
}

fn no_tick_reply(last_tick: Option<Instant>, now: Instant) -> Reply {
    match last_tick {
        Some(at) if now.saturating_duration_since(at) < LOADING_FOR => Reply::fail(BUSY, "The game is loading"),
        _ => Reply::fail(NOT_IN_GAME, "The game isn't running its frames"),
    }
}

/// Runs the queued requests with the game's `run`, then its `tick`. The game's tick source calls it
/// once a frame on the main thread, with what the game's `run` and `tick` take.
pub fn frame(context: Obj) {
    if catch_unwind(AssertUnwindSafe(|| tick(context))).is_err() {
        static PANICKED: Once = Once::new();
        PANICKED.log("The tick panicked.");
    }
}

fn tick(context: Obj) {
    let Some(game) = crate::game() else { return };
    *LAST_TICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    for (job, queued) in JOBS.take_all() {
        let reply = if queued.elapsed() > MAX_WAIT {
            Reply::fail(FAILED, format!("The game was busy for over {} s.", MAX_WAIT.as_secs()))
        } else {
            catch_unwind(AssertUnwindSafe(|| (game.run)(&job.request, context)))
                .unwrap_or_else(|_| Reply::fail(FAILED, "The mod panicked."))
        };
        let _ = job.outbox.send(Some(reply.to_json(job.request.id)));
    }
    (game.tick)(context);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_without_ticks_waits_only_soon_after_a_tick() {
        let tick = Instant::now();
        let code = |reply: Reply| match reply {
            Reply::Fail { code, .. } => code,
            Reply::Done => "done",
        };
        assert_eq!(code(no_tick_reply(Some(tick), tick + Duration::from_secs(5))), BUSY);
        assert_eq!(code(no_tick_reply(Some(tick), tick + LOADING_FOR)), NOT_IN_GAME);
        // Before the first tick: the main menu
        assert_eq!(code(no_tick_reply(None, tick)), NOT_IN_GAME);
    }
}
