//! Tokio for Playrooms as one native DLL. The game loads it as version.dll from its own folder.
//!
//! The shared core (`tokio-mod-core`) gets in through IL2CPP's init. Then `start` swaps
//! DayTimeService.Update's code pointer for ours, which runs the queued requests and the work
//! spread over frames on the main thread, every frame of a shift.

mod game;

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_mod_core::runtime::find_class;

tokio_mod_core::main! {
    id: "playrooms",
    name: "Playrooms",
    stem: "TokioPlayrooms",
    exe: "Playrooms.exe",
    catalog: game::catalog,
    start: start,
    run: game::run,
    tick: game::tick,
    stop: game::stop,
}

static ORIGINAL_UPDATE: AtomicUsize = AtomicUsize::new(0);

fn start() -> Result<(), String> {
    let update = find_class("TwoPixels.DayTime", "DayTimeService")?.method("Update", 0, &[])?;
    // A MethodInfo starts with the method's code pointer, which the engine calls Update through
    let slot = update.code_slot();
    unsafe {
        ORIGINAL_UPDATE.store(slot.read(), Ordering::SeqCst);
        slot.write(update_hook as *const () as usize);
    }
    Ok(())
}

unsafe extern "C" fn update_hook(this: *mut c_void, method: *const c_void) {
    let original: unsafe extern "C" fn(*mut c_void, *const c_void) =
        std::mem::transmute(ORIGINAL_UPDATE.load(Ordering::Relaxed));
    original(this, method);
    // The shift's DayTimeService, which the actions work on
    tokio_mod_core::frame(this);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_marker_names_the_game_and_its_version() {
        assert_eq!(super::MARKER, format!("TokioMod/playrooms/{}\0", env!("CARGO_PKG_VERSION")));
        // What Tokio's reader takes: digits and dots, no pre-release suffix
        let version = super::MARKER.trim_end_matches('\0').rsplit('/').next().unwrap();
        assert!(!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'), "{version}");
    }
}
