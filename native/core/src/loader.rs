//! How the DLL gets into the game's runtime. UnityPlayer.dll looks up the runtime's functions by
//! name with GetProcAddress, so its import of GetProcAddress is pointed at ours, which hands Unity
//! a wrapper for the runtime's init function. The wrapper calls the real one and then sets up.
//!
//! - IL2CPP: `il2cpp_init` loads the game's assemblies too, so its wrapper sets up right after it,
//!   on the main thread.
//! - Mono: `mono_jit_init_version` only starts the runtime; Unity loads its assemblies and calls
//!   into them later. So its wrapper loads the API, and the setup waits for Unity's first call into
//!   managed code on the main thread (`mono_runtime_invoke`, wrapped for good: Unity keeps the
//!   pointer) once UnityEngine's classes are there.

use crate::log;
use crate::runtime::{self, Backend};
use crate::GetProcAddress;
use std::ffi::{c_char, c_void, CStr};
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering};

extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetCurrentThreadId() -> u32;
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
}

/// From DllMain: UnityPlayer.dll's imports are bound by then, and its own DllMain hasn't run.
pub(crate) unsafe fn hook_unity() {
    hook_import("UnityPlayer.dll", "kernel32.dll", "GetProcAddress", get_proc_address_hook as *const () as usize);
}

/// Points one entry of a module's import table at another function.
unsafe fn hook_import(module: &str, dll: &str, function: &str, to: usize) -> bool {
    let base = GetModuleHandleW(crate::wide(module).as_ptr()) as *const u8;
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

// The runtime's DLL, where Unity found the function we wrapped
static RUNTIME: AtomicUsize = AtomicUsize::new(0);
static REAL_IL2CPP_INIT: AtomicUsize = AtomicUsize::new(0);
static REAL_MONO_INIT: AtomicUsize = AtomicUsize::new(0);
static REAL_MONO_INVOKE: AtomicUsize = AtomicUsize::new(0);

// Unity asks the runtime's DLL for these by name, and gets our wrappers
unsafe extern "system" fn get_proc_address_hook(module: *mut c_void, name: *const c_char) -> *mut c_void {
    let found = GetProcAddress(module, name);
    if name as usize <= 0xffff || found.is_null() {
        return found;
    }
    let (real, wrapper) = match CStr::from_ptr(name).to_bytes() {
        b"il2cpp_init" => (&REAL_IL2CPP_INIT, il2cpp_init_hook as *const () as usize),
        b"mono_jit_init_version" => (&REAL_MONO_INIT, mono_jit_init_version_hook as *const () as usize),
        b"mono_runtime_invoke" => (&REAL_MONO_INVOKE, mono_runtime_invoke_hook as *const () as usize),
        _ => return found,
    };
    real.store(found as usize, Ordering::SeqCst);
    RUNTIME.store(module as usize, Ordering::SeqCst);
    wrapper as *mut c_void
}

unsafe extern "C" fn il2cpp_init_hook(domain: *const c_char) -> i32 {
    let real: unsafe extern "C" fn(*const c_char) -> i32 = std::mem::transmute(REAL_IL2CPP_INIT.load(Ordering::SeqCst));
    let result = real(domain);
    // On the main thread, with the runtime and the game's assemblies loaded
    let module = RUNTIME.load(Ordering::SeqCst) as *mut c_void;
    if catch_unwind(|| crate::setup(|| unsafe { runtime::init(Backend::Il2cpp, module) })).is_err() {
        log!("Setup panicked: the mod is off.");
    }
    result
}

// The thread that started Mono: Unity's main thread
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
const WAITING: u8 = 0;
const TRYING: u8 = 1;
const DONE: u8 = 2;
static MONO_SETUP: AtomicU8 = AtomicU8::new(DONE);
static MONO_TRIES: AtomicU32 = AtomicU32::new(0);
// Each try walks every assembly, so a game that never shows UnityEngine's classes isn't slowed for good
const MAX_TRIES: u32 = 1000;

unsafe extern "C" fn mono_jit_init_version_hook(name: *const c_char, version: *const c_char) -> *mut c_void {
    let real: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void =
        std::mem::transmute(REAL_MONO_INIT.load(Ordering::SeqCst));
    let domain = real(name, version);
    let module = RUNTIME.load(Ordering::SeqCst) as *mut c_void;
    let loaded = catch_unwind(|| match unsafe { runtime::init(Backend::Mono, module) } {
        Ok(()) => true,
        Err(e) => {
            crate::setup(move || Err(e));
            false
        }
    });
    if loaded.unwrap_or(false) {
        MAIN_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        MONO_SETUP.store(WAITING, Ordering::SeqCst);
    }
    domain
}

unsafe extern "C" fn mono_runtime_invoke_hook(
    method: *const c_void,
    obj: *mut c_void,
    params: *mut *mut c_void,
    exception: *mut *mut c_void,
) -> *mut c_void {
    if MONO_SETUP.load(Ordering::Relaxed) == WAITING
        && GetCurrentThreadId() == MAIN_THREAD.load(Ordering::Relaxed)
        && MONO_SETUP.compare_exchange(WAITING, TRYING, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    {
        MONO_SETUP.store(try_mono_setup(), Ordering::SeqCst);
    }
    let real: unsafe extern "C" fn(*const c_void, *mut c_void, *mut *mut c_void, *mut *mut c_void) -> *mut c_void =
        std::mem::transmute(REAL_MONO_INVOKE.load(Ordering::Relaxed));
    real(method, obj, params, exception)
}

// Before the game's own code runs: UnityEngine's classes are loaded before Unity calls any of it
fn try_mono_setup() -> u8 {
    let ready = catch_unwind(|| {
        let ready = runtime::find_class("UnityEngine", "Application").is_ok();
        if ready {
            crate::setup(|| Ok(()));
        }
        ready
    });
    match ready {
        Ok(true) => DONE,
        Ok(false) if MONO_TRIES.fetch_add(1, Ordering::SeqCst) + 1 < MAX_TRIES => WAITING,
        Ok(false) => {
            log!("UnityEngine.Application never loaded: the mod is off.");
            DONE
        }
        Err(_) => {
            log!("Setup panicked: the mod is off.");
            DONE
        }
    }
}
