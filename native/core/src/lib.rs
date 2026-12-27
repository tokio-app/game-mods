//! What every native Tokio mod shares, whatever the game: the version.dll proxy, the way into the
//! game's engine, the socket to Tokio and its protocol, and the queue that hands requests to the
//! game's main thread. For Unity games also one API over their runtime (IL2CPP or Mono), and for
//! Godot games a node with a script (`godot`).
//!
//! A game crate describes itself with `main!`, which writes its DllMain and its exports:
//!
//! - `DllMain` has the loader hook UnityPlayer.dll's imports, so that when Unity asks the runtime
//!   for its init function it gets the loader's, which calls the real one and then sets up on the
//!   main thread (`setup`). In a Godot game the DLL becomes one of the engine's extensions, and sets
//!   up at the first frame.
//! - The game's `start` hooks a per-frame tick source, which calls `frame` on the main thread.
//!   `frame` runs the queued requests with the game's `run`, then the game's own `tick`.
//! - The socket to Tokio runs on its own threads, which never touch the runtime: its garbage
//!   collector stops the game when a thread it doesn't know allocates.

pub mod connection;
pub mod godot;
pub mod hud;
mod jobs;
pub mod lent;
mod loader;
pub mod log;
pub mod notice;
pub mod protocol;
#[doc(hidden)]
pub mod proxy;
pub mod queue;
pub mod runtime;
pub mod timer;
pub mod unity;

pub use jobs::frame;

use protocol::{Reply, Request};
use runtime::Obj;
use std::ffi::{c_char, c_void};
use std::panic::catch_unwind;
use std::sync::OnceLock;

extern "system" {
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
    fn GetPrivateProfileStringW(
        section: *const u16,
        key: *const u16,
        default: *const u16,
        out: *mut u16,
        size: u32,
        file: *const u16,
    ) -> u32;
    pub(crate) fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// What a game is made with, which decides how the DLL gets in.
pub enum Engine {
    Unity,
    /// Godot 4, with the entry point of the extension whose place the DLL takes (`godot`).
    Godot {
        entry: &'static str,
    },
}

/// A game, as its crate describes it to `main!`.
pub struct Game {
    pub engine: Engine,
    /// Its id in Tokio, the socket's path (`playrooms`).
    pub id: &'static str,
    pub version: &'static str,
    /// For the log and the ini (`Playrooms`).
    pub name: &'static str,
    /// The ini's and the log's name, and the User-Agent's (`TokioPlayrooms`).
    pub stem: &'static str,
    /// The game's exe: the DLL stays out of any other process that loads it, like the crash handler.
    pub exe: &'static str,
    /// Every action id Tokio may send, and whether it takes an amount.
    pub catalog: fn() -> Vec<(&'static str, bool)>,
    /// Hooks the per-frame tick source, which calls `frame`, or adds the game's node in Godot, whose frames call it
    /// anyway. On the main thread, the runtime loaded.
    pub start: fn() -> Result<(), String>,
    /// Runs one request on the main thread. The second argument is what the tick source passed to
    /// `frame`, null in a Godot game.
    pub run: fn(&Request, Obj) -> Reply,
    /// The work spread over frames, after the frame's requests ran.
    pub tick: fn(Obj),
    /// Drops what's still to come of what ran, like the rest of a rain. What's there already stays, and so do effects
    /// with a time of their own. On the main thread, once Tokio is paused or gone.
    pub stop: fn(),
}

static GAME: OnceLock<&'static Game> = OnceLock::new();

pub(crate) fn game() -> Option<&'static Game> {
    GAME.get().copied()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The game crate's DllMain, which `main!` writes.
///
/// # Safety
/// Called from DllMain only.
#[doc(hidden)]
pub unsafe fn dll_main(game: &'static Game, module: *mut c_void, reason: u32) -> i32 {
    if reason == 1 {
        DisableThreadLibraryCalls(module);
        let _ = GAME.set(game);
        let mut name = [0u16; 1024];
        let n = GetModuleFileNameW(std::ptr::null_mut(), name.as_mut_ptr(), 1024) as usize;
        // Only in the game: its crash handler loads this folder's version.dll too
        if String::from_utf16_lossy(&name[..n]).to_lowercase().ends_with(&game.exe.to_lowercase()) {
            stay_loaded(module);
            match game.engine {
                Engine::Unity => loader::hook_unity(),
                Engine::Godot { entry } => godot::hook(entry),
            }
        }
    }
    1
}

/// Keeps the DLL until the process ends. The exe goes on calling what's hooked, and the threads run in here, but
/// Windows would unload it with the DLL that imported it: Godot unloads its extensions as it closes, and the game
/// crashed there every time.
unsafe fn stay_loaded(module: *mut c_void) {
    // GET_MODULE_HANDLE_EX_FLAG_PIN | FROM_ADDRESS
    let mut pinned = std::ptr::null_mut();
    GetModuleHandleExW(0x1 | 0x4, module, &mut pinned);
}

/// Loads the runtime with `init`, hooks the game's tick source and starts connecting to Tokio. On
/// the main thread, once the runtime is up.
pub(crate) fn setup(init: impl FnOnce() -> Result<(), String>) {
    let Some(game) = game() else { return };
    log!("Tokio for {} {}.", game.name, game.version);
    if let Err(e) = init().and_then(|()| (game.start)()) {
        log!("Can't hook the game: {e}. The mod is off.");
        return;
    }
    let Some(address) = address(game) else { return };
    let user_agent = format!("{}/{}", game.stem, game.version);
    std::thread::spawn(move || {
        if catch_unwind(|| connection::run(&address, protocol::PORT, game.id, &user_agent, jobs::handle)).is_err() {
            log!("Stopped connecting to Tokio: it panicked.");
        }
    });
    jobs::watch();
}

/// Tokio's address from the game's ini next to the exe, written with the default when missing.
fn address(game: &Game) -> Option<String> {
    let path = log::beside_exe(&format!("{}.ini", game.stem));
    if !path.exists() {
        let ini = format!(
            "; Tokio for {}\r\n\
             ; Address: the IP address or name of the PC that runs Tokio. Change it only when\r\n\
             ; Tokio runs on another PC, then restart the game.\r\n\
             [Tokio]\r\n\
             Address=127.0.0.1\r\n",
            game.name
        );
        if let Err(e) = std::fs::write(&path, ini) {
            log!("Can't write {}: {e}", path.display());
        }
    }
    let mut buffer = [0u16; 256];
    let file = wide(&path.to_string_lossy());
    let n = unsafe {
        GetPrivateProfileStringW(
            wide("Tokio").as_ptr(),
            wide("Address").as_ptr(),
            wide("127.0.0.1").as_ptr(),
            buffer.as_mut_ptr(),
            256,
            file.as_ptr(),
        )
    };
    let address = String::from_utf16_lossy(&buffer[..n as usize]).trim().to_string();
    if address.is_empty() || !address.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c)) {
        log!("Address \"{address}\" in {} isn't an IP address or a PC's name.", path.display());
        return None;
    }
    Some(address)
}

/// The marker Tokio reads in a version.dll to tell its own mod, and its version, from another
/// mod's: `TokioMod/<id>/<version>`, ended by a NUL so whatever the linker puts after it can't run
/// into the version.
#[macro_export]
macro_rules! marker {
    ($id:literal) => {
        concat!("TokioMod/", $id, "/", env!("CARGO_PKG_VERSION"), "\0")
    };
}

/// A game crate's DllMain, its version.dll exports and its marker (`MARKER`), from its description:
/// `id` and the other fields of `Game` but `version`, which is the crate's, and `engine`. That's Unity
/// unless it starts with `godot` and the entry point of the extension whose place the DLL takes.
#[macro_export]
macro_rules! main {
    (@ $engine:expr, $id:literal, $($field:ident: $value:expr),*) => {
        // Kept whole in the DLL, where Tokio looks for it
        #[used]
        pub static MARKER: &str = $crate::marker!($id);

        static GAME: $crate::Game = $crate::Game {
            engine: $engine,
            id: $id,
            version: env!("CARGO_PKG_VERSION"),
            $($field: $value),*
        };

        unsafe extern "system" fn dll_main(module: *mut ::std::ffi::c_void, reason: u32, _: *mut ::std::ffi::c_void) -> i32 {
            ::std::hint::black_box(MARKER);
            $crate::dll_main(&GAME, module, reason)
        }
        // DllMain for the C runtime, and not among the DLL's exports, as a function Rust names would be: it came first
        // there, so the ones of version.dll all had the number after their own in Windows' file
        ::std::arch::global_asm!(".globl DllMain", "DllMain:", "jmp {}", sym dll_main);

        $crate::version_dll_exports!();
    };
    (id: $id:literal, $($field:ident: $value:expr),* $(,)?) => {
        $crate::main!(@ $crate::Engine::Unity, $id, $($field: $value),*);
    };
    (godot: $entry:literal, id: $id:literal, $($field:ident: $value:expr),* $(,)?) => {
        $crate::main!(@ $crate::Engine::Godot { entry: $entry }, $id, $($field: $value),*);
    };
}
