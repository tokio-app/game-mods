//! Tokio for Playrooms as one native DLL. The game loads it as version.dll from its own folder.
//!
//! - `DllMain` points UnityPlayer.dll's import of GetProcAddress at ours, so that when Unity asks
//!   GameAssembly.dll for il2cpp_init it gets ours, which calls IL2CPP's and then sets up on the main
//!   thread with every assembly loaded.
//! - The setup swaps DayTimeService.Update's code pointer for ours, which runs the queued requests
//!   and the work spread over frames on the main thread, every frame of a shift.
//! - The socket to Tokio runs on its own threads, which never touch IL2CPP: its garbage collector
//!   stops the game when a thread it doesn't know allocates.

mod connection;
mod game;
mod il2cpp;
mod log;
mod protocol;
mod proxy;
mod queue;

use crate::log::log;
use connection::Outbox;
use protocol::{Parsed, Reply, Request, BUSY, FAILED, NOT_IN_GAME};
use queue::Queue;
use std::ffi::{c_char, c_void, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

type Hmodule = *mut c_void;

extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hmodule;
    fn GetModuleFileNameW(module: Hmodule, name: *mut u16, size: u32) -> u32;
    fn DisableThreadLibraryCalls(module: Hmodule) -> i32;
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
    fn GetPrivateProfileStringW(
        section: *const u16,
        key: *const u16,
        default: *const u16,
        out: *mut u16,
        size: u32,
        file: *const u16,
    ) -> u32;
    pub(crate) fn GetProcAddress(module: Hmodule, name: *const c_char) -> *mut c_void;
}

const GAME: &str = "playrooms";
const VERSION: &str = env!("CARGO_PKG_VERSION");

// A request waiting for the main thread, with where its reply goes
struct Job {
    request: Request,
    outbox: Outbox,
}

static JOBS: Queue<Job> = Queue::new();

// No tick for this long means no shift: the main menu or loading
const NO_SHIFT_AFTER: Duration = Duration::from_secs(1);
// Nothing ticks while the next shift loads, so this soon after a tick a request waits (busy) for it
const LOADING_FOR: Duration = Duration::from_secs(60);
static LAST_TICK: Mutex<Option<Instant>> = Mutex::new(None);
// Tokio gives up at 10 s, so what waited longer than this mustn't run late
const MAX_WAIT: Duration = Duration::from_secs(9);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// # Safety
/// Called by Windows' loader only.
#[no_mangle]
pub unsafe extern "system" fn DllMain(module: Hmodule, reason: u32, _: *mut c_void) -> i32 {
    if reason == 1 {
        DisableThreadLibraryCalls(module);
        let mut name = [0u16; 1024];
        let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), name.as_mut_ptr(), 1024) } as usize;
        // Only in the game: its crash handler loads this folder's version.dll too
        if String::from_utf16_lossy(&name[..n]).to_lowercase().ends_with("playrooms.exe") {
            // UnityPlayer.dll's imports are bound by now, and its own DllMain hasn't run
            unsafe { hook_import("UnityPlayer.dll", "kernel32.dll", "GetProcAddress", get_proc_address_hook as usize) };
        }
    }
    1
}

/// Points one entry of a module's import table at another function.
unsafe fn hook_import(module: &str, dll: &str, function: &str, to: usize) -> bool {
    let base = GetModuleHandleW(wide(module).as_ptr()) as *const u8;
    if base.is_null() {
        return false;
    }
    let nt = base.add((base.add(0x3c) as *const u32).read_unaligned() as usize);
    // The optional header's import directory, on PE32+
    let imports = (nt.add(24 + 112 + 8) as *const u32).read_unaligned() as usize;
    let mut descriptor = base.add(imports) as *const u32;
    while descriptor.add(3).read_unaligned() != 0 {
        let name = CStr::from_ptr(base.add(descriptor.add(3).read_unaligned() as usize) as *const c_char);
        if name.to_string_lossy().eq_ignore_ascii_case(dll) {
            let names = base.add(descriptor.read_unaligned() as usize) as *const u64;
            let slots = base.add(descriptor.add(4).read_unaligned() as usize) as *mut usize;
            let mut i = 0;
            while names.add(i).read_unaligned() != 0 {
                let entry = names.add(i).read_unaligned();
                // Imported by name, not by ordinal
                if entry >> 63 == 0 {
                    let imported = CStr::from_ptr(base.add(entry as usize + 2) as *const c_char);
                    if imported.to_bytes() == function.as_bytes() {
                        let slot = slots.add(i);
                        let mut old = 0u32;
                        VirtualProtect(slot as *mut c_void, 8, 0x04, &mut old);
                        slot.write(to);
                        VirtualProtect(slot as *mut c_void, 8, old, &mut old);
                        return true;
                    }
                }
                i += 1;
            }
        }
        descriptor = descriptor.add(5);
    }
    false
}

static REAL_INIT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_UPDATE: AtomicUsize = AtomicUsize::new(0);

// UnityPlayer asks GameAssembly for il2cpp_init by name: it gets ours, which calls IL2CPP's
unsafe extern "system" fn get_proc_address_hook(module: Hmodule, name: *const c_char) -> *mut c_void {
    let found = GetProcAddress(module, name);
    if name as usize > 0xffff && !found.is_null() && CStr::from_ptr(name).to_bytes() == b"il2cpp_init" {
        REAL_INIT.store(found as usize, Ordering::SeqCst);
        return il2cpp_init_hook as *mut c_void;
    }
    found
}

unsafe extern "C" fn il2cpp_init_hook(domain: *const c_char) -> i32 {
    let real: unsafe extern "C" fn(*const c_char) -> i32 = std::mem::transmute(REAL_INIT.load(Ordering::SeqCst));
    let result = real(domain);
    // On the main thread, with the runtime and the game's assemblies loaded
    if catch_unwind(setup).is_err() {
        log!("Setup panicked: the mod is off.");
    }
    result
}

fn setup() {
    log!("Tokio for Playrooms {VERSION}.");
    let hooked = unsafe {
        il2cpp::init(GetModuleHandleW(wide("GameAssembly.dll").as_ptr())).and_then(|()| {
            let update = il2cpp::find_class("TwoPixels.DayTime", "DayTimeService")?.method("Update", 0, &[])?;
            // A MethodInfo starts with the method's code pointer, which the engine calls Update through
            let slot = update.code_slot();
            ORIGINAL_UPDATE.store(slot.read(), Ordering::SeqCst);
            slot.write(update_hook as usize);
            Ok(())
        })
    };
    if let Err(e) = hooked {
        log!("Can't hook the game: {e}. The mod is off.");
        return;
    }
    let Some(address) = address() else { return };
    std::thread::spawn(move || {
        if catch_unwind(|| {
            connection::run(&address, protocol::PORT, GAME, &format!("TokioPlayrooms/{VERSION}"), handle)
        })
        .is_err()
        {
            log!("Stopped connecting to Tokio: it panicked.");
        }
    });
    // Without ticks nothing takes the queue, so a request that saw none for a second is answered here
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
        Some(at) if now.saturating_duration_since(at) < LOADING_FOR => Reply::fail(BUSY, "Loading the next shift"),
        _ => Reply::fail(NOT_IN_GAME, "No shift running"),
    }
}

/// Tokio's address from TokioPlayrooms.ini next to the exe, written with the default when missing.
fn address() -> Option<String> {
    let path = log::beside_exe("TokioPlayrooms.ini");
    if !path.exists() {
        let ini = "; Tokio for Playrooms\r\n\
                   ; Address: the IP address or name of the PC that runs Tokio. Change it only when\r\n\
                   ; Tokio runs on another PC, then restart the game.\r\n\
                   [Tokio]\r\n\
                   Address=127.0.0.1\r\n";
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

// On the socket's thread: never touches the game
fn handle(text: &str, outbox: &Outbox) {
    static CATALOG: OnceLock<Vec<(&str, bool)>> = OnceLock::new();
    match protocol::parse(text, CATALOG.get_or_init(game::catalog)) {
        Parsed::Request(request) => JOBS.push(Job { request, outbox: outbox.clone() }),
        Parsed::Refuse(id, reply) => {
            let _ = outbox.send(Some(reply.to_json(id)));
        }
        Parsed::Ignore => log!("Ignored a message from Tokio without a valid id."),
    }
}

unsafe extern "C" fn update_hook(this: *mut c_void, method: *const c_void) {
    let original: unsafe extern "C" fn(*mut c_void, *const c_void) =
        std::mem::transmute(ORIGINAL_UPDATE.load(Ordering::Relaxed));
    original(this, method);
    if catch_unwind(AssertUnwindSafe(|| tick(this))).is_err() {
        static PANICKED: log::Once = log::Once::new();
        PANICKED.log("The tick panicked.");
    }
}

// On the main thread, every frame of a shift
fn tick(day: *mut c_void) {
    *LAST_TICK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    for (job, queued) in JOBS.take_all() {
        let reply = if queued.elapsed() > MAX_WAIT {
            Reply::fail(FAILED, format!("The game was busy for over {} s.", MAX_WAIT.as_secs()))
        } else {
            catch_unwind(AssertUnwindSafe(|| game::run(&job.request, day)))
                .unwrap_or_else(|_| Reply::fail(FAILED, "The mod panicked."))
        };
        let _ = job.outbox.send(Some(reply.to_json(job.request.id)));
    }
    game::tick(day);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_without_ticks_waits_only_soon_after_a_shift() {
        let tick = Instant::now();
        let code = |reply: Reply| match reply {
            Reply::Fail { code, .. } => code,
            Reply::Done => "done",
        };
        assert_eq!(code(no_tick_reply(Some(tick), tick + Duration::from_secs(5))), BUSY);
        assert_eq!(code(no_tick_reply(Some(tick), tick + LOADING_FOR)), NOT_IN_GAME);
        // Before the first shift: the main menu
        assert_eq!(code(no_tick_reply(None, tick)), NOT_IN_GAME);
    }
}
