//! The requests' way from the socket's thread to the game's main thread: the socket's thread
//! queues each one (`handle`), and the game's tick source runs them all once a frame (`frame`).
//! A watchdog answers the ones that wait while nothing ticks.

use crate::connection::Outbox;
use crate::log::{self, Once};
use crate::notice;
use crate::protocol::{self, Parsed, Reply, Request, BUSY, FAILED, NOT_IN_GAME};
use crate::queue::Queue;
use crate::runtime::Obj;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// A request waiting for the main thread, with where its reply goes
struct Job {
    request: Request,
    outbox: Outbox,
    // The stops before it
    stops: u32,
}

static JOBS: Queue<Job> = Queue::new();
// How many stops came. A game that runs no frames stops on its next one
static STOPS: AtomicU32 = AtomicU32::new(0);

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
        Parsed::Request(request) => {
            JOBS.push(Job { request, outbox: outbox.clone(), stops: STOPS.load(Ordering::SeqCst) })
        }
        Parsed::Stop(id) => {
            stop();
            let _ = outbox.send(Some(Reply::Done.to_json(id)));
        }
        Parsed::Refuse(id, reply) => {
            let _ = outbox.send(Some(reply.to_json(id)));
        }
        Parsed::Ignore => log::write("Ignored a message from Tokio without a valid id."),
    }
}

/// Nothing more comes of what was sent so far, like the rest of a rain: Tokio asks for it when the streamer pauses it or
/// turns the action off, and is gone when they close it. On the socket's thread.
pub(crate) fn stop() {
    STOPS.fetch_add(1, Ordering::SeqCst);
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
    let run = |(job, queued): (Job, Instant)| {
        notice::heard(&job.request);
        let reply = if queued.elapsed() > MAX_WAIT {
            Reply::fail(FAILED, format!("The game was busy for over {} s.", MAX_WAIT.as_secs()))
        } else {
            catch_unwind(AssertUnwindSafe(|| (game.run)(&job.request, context)))
                .unwrap_or_else(|_| Reply::fail(FAILED, "The mod panicked."))
        };
        notice::answered(&job.request, &reply);
        let _ = job.outbox.send(Some(reply.to_json(job.request.id)));
    };
    static STOPPED: AtomicU32 = AtomicU32::new(0);
    // In this order: no job in the list came after a stop that isn't counted yet
    let jobs = JOBS.take_all();
    let stops = STOPS.load(Ordering::SeqCst);
    let (before, after): (Vec<_>, Vec<_>) = jobs.into_iter().partition(|(job, _)| job.stops != stops);
    before.into_iter().for_each(run);
    if STOPPED.swap(stops, Ordering::SeqCst) != stops {
        (game.stop)();
        notice::stop();
    }
    after.into_iter().for_each(run);
    (game.tick)(context);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_ends_what_came_before_it_and_nothing_after() {
        static RAN: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let ran = |what: &str| RAN.lock().unwrap().push(what.to_string());
        static GAME: crate::Game = crate::Game {
            engine: crate::Engine::Unity,
            id: "test",
            version: "0.0.0",
            name: "Test",
            stem: "TokioTest",
            exe: "Test.exe",
            catalog: || vec![("before", false), ("after", false)],
            start: || Ok(()),
            run: |request, _| {
                RAN.lock().unwrap().push(request.action.clone());
                Reply::Done
            },
            tick: |_| (),
            stop: || RAN.lock().unwrap().push("stop".into()),
        };
        let _ = crate::GAME.set(&GAME);
        let (outbox, replies) = std::sync::mpsc::channel();
        for (id, action) in ["before", "stop", "stop", "after"].iter().enumerate() {
            handle(&format!(r#"{{"id":{},"action":"{action}"}}"#, id + 1), &outbox);
        }
        frame(std::ptr::null_mut());
        ran("next frame");
        frame(std::ptr::null_mut());
        assert_eq!(*RAN.lock().unwrap(), ["before", "stop", "after", "next frame"]);
        // Each got its answer, the stops too
        let mut answers: Vec<_> = replies.try_iter().flatten().collect();
        answers.sort();
        assert_eq!(answers, [1, 2, 3, 4].map(|id| format!(r#"{{"id":{id},"ok":true}}"#)));
    }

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
