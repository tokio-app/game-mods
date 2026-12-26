//! Games made with Godot 4: the DLL gets in as one of the engine's own extensions, and the game's mod is a script
//! (GDScript) that runs as a node of ours beside the game's scene.
//!
//! The engine is inside the game's exe, which loads its extensions by itself. One of them imports version.dll, so ours
//! is loaded with it, and points the exe's import of `GetProcAddress` at its own. When Godot then asks for that
//! extension's entry point it gets `enter`: the DLL takes the extension's place, with the table of functions Godot
//! hands to extensions. So the game has to do without that one: take one it checks for, like a crash reporter, whose
//! reports would be about a game with a mod in it anyway.
//!
//! Calls go by name, through Variants, so an update of the game or of Godot doesn't move them. Everything here runs on
//! the main thread, where Godot calls `enter` and `frame`.

use crate::{loader, log};
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::catch_unwind;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

type Ptr = *mut c_void;
type GetProc = unsafe extern "C" fn(*const c_char) -> Ptr;

// The entry point of the extension whose place this takes
static ENTRY: OnceLock<&'static str> = OnceLock::new();
static NEXT_GET_PROC_ADDRESS: AtomicUsize = AtomicUsize::new(0);

/// From DllMain: the exe's imports are bound by then, and it hasn't asked for the extension's entry point yet.
pub(crate) unsafe fn hook(entry: &'static str) {
    let _ = ENTRY.set(entry);
    let to = get_proc_address_hook as *const () as usize;
    if !loader::hook_import(None, "kernel32.dll", "GetProcAddress", to, &NEXT_GET_PROC_ADDRESS) {
        log!("The game's exe doesn't import GetProcAddress: the mod is off.");
    }
}

unsafe extern "system" fn get_proc_address_hook(module: Ptr, name: *const c_char) -> Ptr {
    let next: unsafe extern "system" fn(Ptr, *const c_char) -> Ptr =
        std::mem::transmute(NEXT_GET_PROC_ADDRESS.load(Ordering::SeqCst));
    let found = next(module, name);
    // Below that it's an ordinal, not a name
    if name as usize <= 0xffff || found.is_null() {
        return found;
    }
    if ENTRY.get().is_some_and(|entry| CStr::from_ptr(name).to_bytes() == entry.as_bytes()) {
        return enter as *const () as Ptr;
    }
    found
}

/// GDExtensionInitialization.
#[repr(C)]
struct Initialization {
    minimum_level: i32,
    userdata: Ptr,
    initialize: unsafe extern "C" fn(Ptr, i32),
    deinitialize: unsafe extern "C" fn(Ptr, i32),
}

/// GDExtensionMainLoopCallbacks.
#[repr(C)]
struct MainLoop {
    startup: Option<unsafe extern "C" fn()>,
    shutdown: Option<unsafe extern "C" fn()>,
    frame: Option<unsafe extern "C" fn()>,
}

static MAIN_LOOP: MainLoop = MainLoop { startup: None, shutdown: None, frame: Some(frame) };

/// GDExtensionCallError.
#[repr(C)]
#[derive(Default)]
struct CallError {
    error: i32,
    argument: i32,
    expected: i32,
}

/// Godot's value of any kind. It takes 24 bytes, or 40 in a build with double precision: only Godot reads and writes it.
#[repr(C, align(16))]
struct Variant([u8; 48]);

/// A String or a StringName: one pointer of Godot's.
#[repr(C)]
struct Text(usize);

// GDExtensionVariantType
const NIL: i32 = 0;
const INT: i32 = 2;
const STRING: i32 = 4;
const STRING_NAME: i32 = 21;
const OBJECT: i32 = 24;

type FromType = unsafe extern "C" fn(*mut Variant, Ptr);
type ToType = unsafe extern "C" fn(Ptr, *mut Variant);
type Destructor = unsafe extern "C" fn(Ptr);

macro_rules! interface {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// Godot's functions for extensions, the ones needed here.
        struct Interface { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?),* }

        impl Interface {
            unsafe fn load(get: GetProc) -> Result<Interface, String> {
                Ok(Interface {
                    $($name: {
                        let f = get(concat!(stringify!($name), "\0").as_ptr() as *const c_char);
                        if f.is_null() {
                            return Err(format!("this Godot has no {}", stringify!($name)));
                        }
                        std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(f)
                    },)*
                })
            }
        }
    };
}

interface! {
    string_new_with_utf8_chars_and_len: fn(*mut Text, *const c_char, i64);
    string_name_new_with_utf8_chars: fn(*mut Text, *const c_char);
    string_to_utf8_chars: fn(*const Text, *mut u8, i64) -> i64;
    variant_call: fn(*mut Variant, *const Text, *const *const Variant, i64, *mut Variant, *mut CallError);
    variant_destroy: fn(*mut Variant);
    variant_new_copy: fn(*mut Variant, *const Variant);
    variant_get_type: fn(*const Variant) -> i32;
    variant_stringify: fn(*const Variant, *mut Text);
    get_variant_from_type_constructor: fn(i32) -> Option<FromType>;
    get_variant_to_type_constructor: fn(i32) -> Option<ToType>;
    variant_get_ptr_destructor: fn(i32) -> Option<Destructor>;
    global_get_singleton: fn(*const Text) -> Ptr;
    register_main_loop_callbacks: fn(Ptr, *const MainLoop);
}

static INTERFACE: OnceLock<Interface> = OnceLock::new();

// Everything below runs after `enter` filled it
fn godot() -> &'static Interface {
    INTERFACE.get().expect("Godot let the DLL in")
}

/// The entry point Godot calls in place of the extension's own, which is never called.
unsafe extern "C" fn enter(get: GetProc, library: Ptr, init: *mut Initialization) -> u8 {
    unsafe extern "C" fn nothing(_: Ptr, _: i32) {}
    let entered = catch_unwind(|| {
        INTERFACE.set(Interface::load(get)?).map_err(|_| "it asked twice".to_string())?;
        // Godot calls both, so they can't be missing
        init.write(Initialization {
            minimum_level: 0,
            userdata: null_mut(),
            initialize: nothing,
            deinitialize: nothing,
        });
        (godot().register_main_loop_callbacks)(library, &MAIN_LOOP);
        Ok::<(), String>(())
    });
    match entered {
        Ok(Ok(())) => 1,
        Ok(Err(e)) => {
            log!("Can't get into Godot: {e}. The mod is off.");
            0
        }
        Err(_) => {
            log!("Getting into Godot panicked: the mod is off.");
            0
        }
    }
}

/// Called by Godot after each frame, from the first one on, menus included.
unsafe extern "C" fn frame() {
    static SET_UP: AtomicBool = AtomicBool::new(false);
    if !SET_UP.swap(true, Ordering::SeqCst) && catch_unwind(|| crate::setup(|| Ok(()))).is_err() {
        log!("Setup panicked: the mod is off.");
    }
    crate::frame(null_mut());
}

impl Text {
    fn string(s: &str) -> Text {
        let mut text = Text(0);
        unsafe { (godot().string_new_with_utf8_chars_and_len)(&mut text, s.as_ptr() as *const c_char, s.len() as i64) };
        text
    }

    /// The name of a class, a function or a singleton.
    fn name(s: &str) -> Text {
        let mut text = Text(0);
        let s = CString::new(s).unwrap_or_default();
        unsafe { (godot().string_name_new_with_utf8_chars)(&mut text, s.as_ptr()) };
        text
    }

    fn read(&self) -> String {
        unsafe {
            let length = (godot().string_to_utf8_chars)(self, null_mut(), 0).max(0);
            let mut bytes = vec![0u8; length as usize];
            (godot().string_to_utf8_chars)(self, bytes.as_mut_ptr(), length);
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }

    fn free(mut self, kind: i32) {
        unsafe {
            if let Some(destroy) = (godot().variant_get_ptr_destructor)(kind) {
                destroy(&mut self as *mut Text as Ptr);
            }
        }
    }
}

impl Drop for Variant {
    fn drop(&mut self) {
        unsafe { (godot().variant_destroy)(self) }
    }
}

impl Variant {
    fn from<T>(kind: i32, value: &mut T) -> Result<Variant, String> {
        let make = unsafe { (godot().get_variant_from_type_constructor)(kind) };
        let make = make.ok_or_else(|| format!("Godot makes no Variant of type {kind}"))?;
        let mut variant = Variant([0; 48]);
        unsafe { make(&mut variant, value as *mut T as Ptr) };
        Ok(variant)
    }

    fn text(s: &str) -> Result<Variant, String> {
        let mut text = Text::string(s);
        let variant = Variant::from(STRING, &mut text);
        text.free(STRING);
        variant
    }

    fn number(mut n: i64) -> Result<Variant, String> {
        Variant::from(INT, &mut n)
    }

    fn singleton(name: &str) -> Result<Variant, String> {
        let text = Text::name(name);
        let mut object = unsafe { (godot().global_get_singleton)(&text) };
        text.free(STRING_NAME);
        if object.is_null() {
            return Err(format!("Godot has no {name}"));
        }
        Variant::from(OBJECT, &mut object)
    }

    fn kind(&self) -> i32 {
        unsafe { (godot().variant_get_type)(self) }
    }

    fn copy(&self) -> Variant {
        let mut copy = Variant([0; 48]);
        unsafe { (godot().variant_new_copy)(&mut copy, self) };
        copy
    }

    fn to_number(&self) -> Option<i64> {
        if self.kind() != INT {
            return None;
        }
        let mut n = 0i64;
        // It may change the Variant it reads
        unsafe { (godot().get_variant_to_type_constructor)(INT)?(&mut n as *mut i64 as Ptr, &mut self.copy()) };
        Some(n)
    }

    fn to_text(&self) -> String {
        let mut text = Text(0);
        unsafe { (godot().variant_stringify)(self, &mut text) };
        let s = text.read();
        text.free(STRING);
        s
    }

    fn call(&mut self, function: &str, args: &[&Variant]) -> Result<Variant, String> {
        let name = Text::name(function);
        let args: Vec<*const Variant> = args.iter().map(|arg| *arg as *const Variant).collect();
        let (mut returned, mut error) = (Variant([0; 48]), CallError::default());
        unsafe {
            (godot().variant_call)(self, &name, args.as_ptr(), args.len() as i64, &mut returned, &mut error);
        }
        name.free(STRING_NAME);
        match error.error {
            0 => Ok(returned),
            code => Err(format!(
                "Godot can't call {function}: error {code}, argument {}, expected {}",
                error.argument, error.expected
            )),
        }
    }
}

/// What a script's function takes.
pub enum Arg<'a> {
    Text(&'a str),
    Number(i64),
}

/// A node of ours in the game, with a script.
pub struct Node(Variant);

impl Node {
    /// Compiles the script and puts a node with it beside the game's own scene, where a change of scene leaves it.
    pub fn add(name: &str, source: &str) -> Result<Node, String> {
        let mut script = Variant::singleton("ClassDB")?.call("instantiate", &[&Variant::text("GDScript")?])?;
        script.call("set_source_code", &[&Variant::text(source)?])?;
        if let Some(error) = script.call("reload", &[])?.to_number().filter(|error| *error != 0) {
            return Err(format!("the script doesn't compile (error {error}), see the game's own log"));
        }
        let mut node = script.call("new", &[])?;
        if node.kind() == NIL {
            return Err("the script made no node".into());
        }
        node.call("set_name", &[&Variant::text(name)?])?;
        let mut tree = Variant::singleton("Engine")?.call("get_main_loop", &[])?;
        tree.call("get_root", &[])?.call("add_child", &[&node])?;
        Ok(Node(node))
    }

    /// Calls one of the script's functions and returns what it returned, as text.
    pub fn call(&mut self, function: &str, args: &[Arg]) -> Result<String, String> {
        let args = args.iter().map(|arg| match arg {
            Arg::Text(s) => Variant::text(s),
            Arg::Number(n) => Variant::number(*n),
        });
        let args: Vec<Variant> = args.collect::<Result<_, _>>()?;
        Ok(self.0.call(function, &args.iter().collect::<Vec<_>>())?.to_text())
    }
}
