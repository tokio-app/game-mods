//! How the DLL gets into the game's runtime. UnityPlayer.dll looks up the runtime's functions by
//! name with GetProcAddress, so its import of GetProcAddress is pointed at ours, which hands Unity
//! a wrapper for the runtime's init function. The wrapper calls the real one and then sets up.

use crate::log;
use crate::runtime::{self, Backend};
use crate::GetProcAddress;
use std::ffi::{c_char, c_void, CStr};
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};

extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
}

/// From DllMain: UnityPlayer.dll's imports are bound by then, and its own DllMain hasn't run.
pub(crate) unsafe fn hook_unity() {
    hook_import("UnityPlayer.dll", "kernel32.dll", "GetProcAddress", get_proc_address_hook as usize);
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

// Unity asks the runtime's DLL for these by name, and gets our wrappers
unsafe extern "system" fn get_proc_address_hook(module: *mut c_void, name: *const c_char) -> *mut c_void {
    let found = GetProcAddress(module, name);
    if name as usize <= 0xffff || found.is_null() {
        return found;
    }
    let (real, wrapper) = match CStr::from_ptr(name).to_bytes() {
        b"il2cpp_init" => (&REAL_IL2CPP_INIT, il2cpp_init_hook as usize),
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
