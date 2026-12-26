//! Tokio for Quadrillion Carrots as one native DLL. The game loads it as version.dll from its own folder.
//!
//! The shared core (`tokio-mod-core`) gets in through IL2CPP's init. Then `start` swaps the code
//! pointers of five methods Unity calls on every frame for ours. The event system's Update, menus
//! included, runs the queued requests and the work spread over frames. The player's Update has just read
//! the input, so the effects change it there. The tool selector's reads which tool the player picks, and
//! each tool's own may look at whether it was bought, so the ones viewers gave them are theirs around both
//! (`game::tools`). Cinemachine's LateUpdate has just placed the camera, so the effects turn it there
//! (`game::view`).

mod game;

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_mod_core::runtime::find_class;

tokio_mod_core::main! {
    id: "quadrillioncarrots",
    name: "Quadrillion Carrots",
    stem: "TokioQuadrillionCarrots",
    exe: "Quadrillion_Carrots.exe",
    catalog: game::catalog,
    start: start,
    run: game::run,
    tick: game::tick,
    stop: game::stop,
}

/// A method Unity calls by itself, as IL2CPP compiles it: the object, then the method's own info.
type Message = unsafe extern "C" fn(*mut c_void, *const c_void);

static UPDATE: AtomicUsize = AtomicUsize::new(0);
static INPUT: AtomicUsize = AtomicUsize::new(0);
static PICK: AtomicUsize = AtomicUsize::new(0);
static TOOL: AtomicUsize = AtomicUsize::new(0);
static CAMERA: AtomicUsize = AtomicUsize::new(0);

fn start() -> Result<(), String> {
    hook(("UnityEngine.EventSystems", "EventSystem", "Update"), update, &UPDATE)?;
    hook(("QuadrillionCarrots", "PlayerCharacter", "Update"), input, &INPUT)?;
    hook(("QuadrillionCarrots", "ToolSelector", "Update"), pick, &PICK)?;
    hook(("QuadrillionCarrots", "Tool", "Update"), tool, &TOOL)?;
    hook(("Unity.Cinemachine", "CinemachineBrain", "LateUpdate"), camera, &CAMERA)
}

/// Has Unity call ours. A MethodInfo starts with the method's code pointer, which Unity calls it through.
fn hook((space, class, method): (&str, &str, &str), ours: Message, original: &AtomicUsize) -> Result<(), String> {
    let slot = find_class(space, class)?.method(method, 0, &[])?.code_slot();
    unsafe {
        original.store(slot.read(), Ordering::SeqCst);
        slot.write(ours as *const () as usize);
    }
    Ok(())
}

unsafe fn original(of: &AtomicUsize, this: *mut c_void, method: *const c_void) {
    let original: Message = std::mem::transmute(of.load(Ordering::Relaxed));
    original(this, method);
}

unsafe extern "C" fn update(this: *mut c_void, method: *const c_void) {
    original(&UPDATE, this, method);
    tokio_mod_core::frame(this);
}

unsafe extern "C" fn input(this: *mut c_void, method: *const c_void) {
    original(&INPUT, this, method);
    game::after_input(this);
}

unsafe extern "C" fn pick(this: *mut c_void, method: *const c_void) {
    game::before_pick(this);
    original(&PICK, this, method);
    game::after_tools();
}

unsafe extern "C" fn tool(this: *mut c_void, method: *const c_void) {
    game::before_use(this);
    original(&TOOL, this, method);
    game::after_tools();
}

unsafe extern "C" fn camera(this: *mut c_void, method: *const c_void) {
    original(&CAMERA, this, method);
    game::late_tick();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_marker_names_the_game_and_its_version() {
        assert_eq!(super::MARKER, format!("TokioMod/quadrillioncarrots/{}\0", env!("CARGO_PKG_VERSION")));
        // What Tokio's reader takes: digits and dots, no pre-release suffix
        let version = super::MARKER.trim_end_matches('\0').rsplit('/').next().unwrap();
        assert!(!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'), "{version}");
    }
}
