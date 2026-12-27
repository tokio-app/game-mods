//! Tokio for How to Fish as one native DLL. The game loads it as version.dll from its own folder.
//!
//! The shared core (`tokio-mod-core`) gets in through Mono. Then `start` has Unity call `tick` once
//! a frame (unity::call_each_frame), right before it draws, which runs the queued requests on the main
//! thread and does what's spread over frames.

mod game;

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio_mod_core::{log, unity};

tokio_mod_core::main! {
    id: "howtofish",
    name: "How to Fish",
    stem: "TokioHowToFish",
    exe: "How to Fish.exe",
    catalog: game::catalog,
    start: start,
    run: game::run,
    tick: game::tick,
    stop: game::stop,
}

fn start() -> Result<(), String> {
    unity::call_each_frame(tick)
}

// Unity calls it through a delegate, on the main thread, every frame: menus and loading screens too
extern "system" fn tick() {
    static TICKING: AtomicBool = AtomicBool::new(false);
    if !TICKING.swap(true, Ordering::Relaxed) {
        log!("Ticking on the game's frames.");
    }
    tokio_mod_core::frame(null_mut());
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_marker_names_the_game_and_its_version() {
        assert_eq!(super::MARKER, format!("TokioMod/howtofish/{}\0", env!("CARGO_PKG_VERSION")));
        // What Tokio's reader takes: digits and dots, no pre-release suffix
        let version = super::MARKER.trim_end_matches('\0').rsplit('/').next().unwrap();
        assert!(!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'), "{version}");
    }
}
