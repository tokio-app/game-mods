//! The game's managed runtime, IL2CPP or Mono, behind one API: classes, methods and fields looked up
//! by name, calls, GC handles. The loader picks the backend by which init function Unity asks for,
//! so game code doesn't know which one runs. Main thread only: both garbage collectors stop the
//! game when a thread they don't know touches managed memory.
//!
//! Both collectors are Boehm: they don't move objects and scan the main thread's stack, not Rust's
//! heap. So managed pointers live in locals within the frame that got them, and anything kept
//! across frames is held through a GC handle (`Pin`).

// Objects and the runtime's metadata come from the runtime and go back to it, as through its own C
// API: marking every call unsafe would only spread `unsafe` over the game code
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::any::TypeId;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

extern "system" {
    fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
}

pub type Obj = *mut c_void;
type Ptr = *const c_void;

// A runtime's C API, each function looked up by name in its DLL
macro_rules! api {
    ($prefix:literal, $dll:literal, $($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
        pub struct Api {
            $(pub $name: unsafe extern "C" fn($($arg),*) -> $ret,)*
        }

        impl Api {
            pub unsafe fn load(module: *mut std::ffi::c_void) -> Result<Api, String> {
                Ok(Api {
                    $($name: {
                        let name = concat!($prefix, stringify!($name), "\0");
                        let f = crate::GetProcAddress(module, name.as_ptr() as *const std::ffi::c_char);
                        if f.is_null() {
                            return Err(format!("{} has no {}", $dll, name.trim_end_matches('\0')));
                        }
                        std::mem::transmute::<*mut std::ffi::c_void, unsafe extern "C" fn($($arg),*) -> $ret>(f)
                    },)*
                })
            }
        }
    };
}

mod il2cpp;
mod mono;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backend {
    Il2cpp,
    Mono,
}

static BACKEND: OnceLock<Backend> = OnceLock::new();

// The same function of whichever backend runs
macro_rules! rt {
    ($f:ident($($a:expr),*)) => {
        match BACKEND.get().expect("the runtime used before init") {
            Backend::Il2cpp => il2cpp::$f($($a),*),
            Backend::Mono => mono::$f($($a),*),
        }
    };
}

/// Loads the runtime's functions from its DLL (GameAssembly.dll, or mono-2.0-bdwgc.dll).
///
/// # Safety
/// `module` is that DLL's handle.
pub unsafe fn init(backend: Backend, module: *mut c_void) -> Result<(), String> {
    match backend {
        Backend::Il2cpp => il2cpp::init(module)?,
        Backend::Mono => mono::init(module)?,
    }
    let _ = BACKEND.set(backend);
    Ok(())
}

// Pointers to the runtime's metadata, which never moves or goes away
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Class(Ptr);
#[derive(Clone, Copy)]
pub struct Method(Ptr);
#[derive(Clone, Copy, PartialEq)]
pub struct Field(Ptr);
unsafe impl Send for Class {}
unsafe impl Sync for Class {}
unsafe impl Send for Method {}
unsafe impl Sync for Method {}
unsafe impl Send for Field {}
unsafe impl Sync for Field {}

fn cstr(s: &str) -> CString {
    CString::new(s).expect("no NUL in names")
}

unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// A class by namespace and name, in any of the game's assemblies.
pub fn find_class(namespace: &str, name: &str) -> Result<Class, String> {
    let class = unsafe { rt!(find_class(&cstr(namespace), &cstr(name))) };
    if class.is_null() {
        Err(format!("The game has no {namespace}.{name}"))
    } else {
        Ok(Class(class))
    }
}

/// One of the engine's functions that Unity's C# only passes calls on to, like
/// "UnityEngine.Canvas::set_renderMode_Injected". It's there even when an IL2CPP build left the C# out, as it does with
/// what its game never calls.
pub fn engine_call(name: &str) -> Option<usize> {
    let name = CString::new(name).ok()?;
    let call = unsafe { rt!(engine_call(&name)) };
    (!call.is_null()).then_some(call as usize)
}

impl Class {
    pub fn of(obj: Obj) -> Class {
        Class(unsafe { rt!(object_class(obj)) })
    }

    pub fn name(self) -> String {
        unsafe { text(rt!(class_name(self.0))) }
    }

    /// A method of this class itself, by name and parameter count. `params`, when not empty, picks
    /// an overload by the ends of its parameters' type names (`"Vector3"`, `"RaycastHit&"`).
    pub fn method(self, name: &str, count: u32, params: &[&str]) -> Result<Method, String> {
        unsafe {
            let mut iter: *mut c_void = std::ptr::null_mut();
            loop {
                let m = rt!(methods(self.0, &mut iter));
                if m.is_null() {
                    break;
                }
                if text(rt!(method_name(m))) != name {
                    continue;
                }
                let types = rt!(method_params(m));
                if types.len() != count as usize || rt!(method_is_generic(m)) {
                    continue;
                }
                let fits = params.iter().zip(&types).all(|(want, &t)| {
                    let got = rt!(type_name(t));
                    got == *want || got.ends_with(&format!(".{want}"))
                });
                if fits {
                    return Ok(Method(m));
                }
            }
        }
        Err(format!("The game has no {}.{name} with {count} parameters", self.name()))
    }

    /// The one method of this class that takes these parameters, for a game whose obfuscator renames its
    /// methods with each update. None or several is an error: never a guess.
    pub fn method_taking(self, params: &[&str]) -> Result<Method, String> {
        match self.methods_taking(params)[..] {
            [method] => Ok(method),
            ref found => Err(format!("{} methods of {} take ({})", found.len(), self.name(), params.join(", "))),
        }
    }

    /// Every method of this class itself that takes these parameters.
    pub fn methods_taking(self, params: &[&str]) -> Vec<Method> {
        let mut found = Vec::new();
        unsafe {
            let mut iter: *mut c_void = std::ptr::null_mut();
            loop {
                let m = rt!(methods(self.0, &mut iter));
                if m.is_null() {
                    break;
                }
                let types = rt!(method_params(m));
                let fits = types.len() == params.len()
                    && !rt!(method_is_generic(m))
                    && params.iter().zip(&types).all(|(want, &t)| {
                        let got = rt!(type_name(t));
                        got == *want || got.ends_with(&format!(".{want}"))
                    });
                if fits {
                    found.push(Method(m));
                }
            }
        }
        found
    }

    /// A field of this class or of a class it derives from.
    pub fn field(self, name: &str) -> Result<Field, String> {
        let f = unsafe { rt!(field(self.0, &cstr(name))) };
        if f.is_null() {
            Err(format!("The game has no {}.{name}", self.name()))
        } else {
            Ok(Field(f))
        }
    }

    /// The class's System.Type, for Unity's lookups.
    pub fn type_object(self) -> Obj {
        unsafe { rt!(type_object(self.0)) }
    }

    /// A new object, its constructor not run yet.
    pub fn new_object(self) -> Obj {
        unsafe { rt!(new_object(self.0)) }
    }
}

impl Method {
    pub fn name(self) -> String {
        unsafe { text(rt!(method_name(self.0))) }
    }

    /// Where an IL2CPP MethodInfo keeps the method's code pointer: its first field. IL2CPP only.
    pub fn code_slot(self) -> *mut usize {
        self.0 as *mut usize
    }

    /// Where a Mono method's machine code is, to call it straight, as the game's own code does: the object first, and
    /// a bool in a byte.
    pub fn code(self) -> Result<usize, String> {
        if BACKEND.get() != Some(&Backend::Mono) {
            return Err("Only Mono compiles its methods here".into());
        }
        let code = unsafe { mono::method_code(self.0) };
        if code.is_null() {
            return Err(format!("Mono has no code for {}", self.name()));
        }
        Ok(code as usize)
    }

    /// Has every call of a Mono method come to `ours` for good, which takes what it takes and gives back what it does: a
    /// struct of over 8 bytes by its address, and a bool as a whole `usize`. Gives back where the game's own can still be
    /// called. Mono inlines a method of under 20 bytes of IL, which this wouldn't reach. On the main thread.
    pub fn hook(self, ours: usize) -> Result<usize, String> {
        unsafe { redirect(self.code()?, ours) }.map_err(|why| format!("{} can't be hooked: {why}", self.name()))
    }

    /// The class of the method's parameter `index` (like the `List<BallSpot>` a method fills).
    pub fn param_class(self, index: u32) -> Class {
        unsafe { Class(rt!(class_from_type(rt!(method_params(self.0))[index as usize]))) }
    }

    /// Calls it. `args` holds an object pointer for a reference type, a pointer to the value for a
    /// value type, and a pointer to the storage for out and ref. A value type comes back boxed.
    /// The game's exception comes back as its text.
    pub fn call(self, obj: Obj, args: &mut [*mut c_void]) -> Result<Obj, String> {
        unsafe {
            let mut exception: Obj = std::ptr::null_mut();
            let result = rt!(invoke(self.0, obj, args.as_mut_ptr(), &mut exception));
            if exception.is_null() {
                return Ok(result);
            }
            let class = Class(rt!(method_class(self.0))).name();
            let name = text(rt!(method_name(self.0)));
            Err(format!("{class}.{name}: {}", rt!(exception_text(exception)).trim()))
        }
    }
}

/// Puts a jump to `ours` over the start of a compiled method, and gives back where the method can still be called.
unsafe fn redirect(code: usize, ours: usize) -> Result<usize, &'static str> {
    let start = std::slice::from_raw_parts(code as *const u8, 32);
    let under = under_jump(start).ok_or("it starts as no Mono method did before")?;
    // What our jump goes over, in a place of its own, and a jump on to the rest: MEM_COMMIT with MEM_RESERVE, and
    // PAGE_EXECUTE_READWRITE, as Mono has its own
    let theirs = VirtualAlloc(std::ptr::null_mut(), under + JUMP, 0x3000, 0x40) as *mut u8;
    if theirs.is_null() || VirtualProtect(code as *mut c_void, JUMP, 0x40, &mut 0) == 0 {
        return Err("Windows doesn't let it be changed");
    }
    theirs.copy_from(code as *const u8, under);
    (theirs.add(under) as *mut [u8; JUMP]).write(jump(code + under));
    (code as *mut [u8; JUMP]).write(jump(ours));
    Ok(theirs as usize)
}

const JUMP: usize = 12;

/// mov rax, to; jmp rax. No method is given anything in that register.
fn jump(to: usize) -> [u8; JUMP] {
    let mut jump = [0x48, 0xB8, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xE0];
    jump[2..10].copy_from_slice(&to.to_le_bytes());
    jump
}

/// How many bytes the instructions take that a jump over a method's start would cut. As Mono compiles one, they make its
/// frame and keep registers in it, which works from anywhere. None when there's any other.
fn under_jump(code: &[u8]) -> Option<usize> {
    let mut at = 0;
    while at < JUMP {
        at += match code.get(at..)? {
            // push rbp; mov rbp, rsp
            [0x55, ..] => 1,
            [0x48, 0x8B, 0xEC, ..] => 3,
            // sub rsp, by one byte or four
            [0x48, 0x83, 0xEC, ..] => 4,
            [0x48, 0x81, 0xEC, ..] => 7,
            // mov [rbp + one byte or four], a register
            [0x48 | 0x4C, 0x89, to, ..] if to & 0xC7 == 0x45 => 4,
            [0x48 | 0x4C, 0x89, to, ..] if to & 0xC7 == 0x85 => 7,
            _ => return None,
        };
    }
    Some(at)
}

impl Field {
    pub fn get<T: Copy>(self, obj: Obj) -> T {
        let mut value = std::mem::MaybeUninit::<T>::zeroed();
        unsafe {
            rt!(field_get(obj, self.0, value.as_mut_ptr() as *mut c_void));
            value.assume_init()
        }
    }

    /// Sets it on `obj`: a value, or an `Obj` for a field of a reference type.
    pub fn set<T: Copy + 'static>(self, obj: Obj, mut value: T) {
        unsafe { rt!(field_set(obj, self.0, by_reference(&mut value))) }
    }

    /// Where `inner`, a field of the struct this field holds, is in `obj`. Good within the frame.
    pub fn inside<T>(self, obj: Obj, inner: Field) -> *mut T {
        let (outer, inner) = unsafe { (rt!(field_offset(self.0)), rt!(field_offset(inner.0))) };
        (obj as *mut u8).wrapping_add(inside(outer, inner)) as *mut T
    }

    /// Points a static field of a reference type at an object.
    pub fn set_static(self, value: Obj) {
        unsafe { rt!(field_static_set(self.0, value)) }
    }

    /// A static field's value, a constant's too.
    pub fn get_static<T: Copy>(self) -> T {
        let mut value = std::mem::MaybeUninit::<T>::zeroed();
        unsafe {
            rt!(field_static_get(self.0, value.as_mut_ptr() as *mut c_void));
            value.assume_init()
        }
    }
}

// Both runtimes count a struct's fields from the header it has when boxed, which it hasn't inside an object
const HEADER: usize = 16;

fn inside(outer: usize, inner: usize) -> usize {
    outer + inner - HEADER
}

// How both runtimes take a field's new value: an object as it is, anything else by its address. An
// object's address would leave the field pointing at our stack, and crash the game when it reads it.
fn by_reference<T: Copy + 'static>(value: &mut T) -> *mut c_void {
    let address = value as *mut T as *mut c_void;
    if TypeId::of::<T>() == TypeId::of::<Obj>() {
        unsafe { *(address as *const Obj) }
    } else {
        address
    }
}

/// A pointer to a value-type argument for `Method::call`.
pub fn arg<T>(value: &mut T) -> *mut c_void {
    value as *mut T as *mut c_void
}

/// A boxed value type's value.
pub fn unbox<T: Copy>(boxed: Obj) -> Result<T, String> {
    if boxed.is_null() {
        return Err("The game returned nothing".into());
    }
    unsafe { Ok((rt!(unbox(boxed)) as *const T).read_unaligned()) }
}

pub fn unbox_bool(boxed: Obj) -> Result<bool, String> {
    Ok(unbox::<u8>(boxed)? != 0)
}

pub fn string(s: &str) -> Obj {
    let s = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe { rt!(string_new(&s)) }
}

pub fn read_string(s: Obj) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        let chars = std::slice::from_raw_parts(rt!(string_chars(s)), rt!(string_length(s)) as usize);
        Some(String::from_utf16_lossy(chars))
    }
}

/// Where a managed array's elements start, good while the array is alive.
pub fn array_items<T>(array: Obj) -> *mut T {
    // Il2CppArray and MonoArray alike: object header (16), bounds (8), length (8), then the elements
    (array as *mut u8).wrapping_add(32) as *mut T
}

/// An element of a managed array of references, read while the array is alive.
pub fn array_get(array: Obj, index: usize) -> Obj {
    unsafe { *array_items::<Obj>(array).add(index) }
}

pub fn array_len(array: Obj) -> usize {
    if array.is_null() {
        0
    } else {
        unsafe { rt!(array_len(array)) }
    }
}

/// The objects in a List<T> of a reference type, good within the frame while the list is alive.
pub fn list_items(list: Obj) -> Result<Vec<Obj>, String> {
    if list.is_null() {
        return Ok(Vec::new());
    }
    let class = Class::of(list);
    let items: Obj = class.field("_items")?.get(list);
    let size: i32 = class.field("_size")?.get(list);
    Ok((0..size as usize).map(|i| array_get(items, i)).collect())
}

/// A managed object kept across frames: the collector won't take it while the handle lives.
/// The handles are pointers on both runtimes: a u32 cut them in half and crashed each game.
pub struct Pin(usize);

impl Pin {
    pub fn new(obj: Obj) -> Pin {
        Pin(unsafe { rt!(gchandle_new(obj)) })
    }

    pub fn get(&self) -> Obj {
        unsafe { rt!(gchandle_target(self.0)) }
    }

    pub fn free(self) {
        unsafe { rt!(gchandle_free(self.0)) }
    }
}

/// A class, looked up once.
#[macro_export]
macro_rules! class {
    ($ns:literal, $name:literal) => {{
        static CLASS: std::sync::OnceLock<Result<$crate::runtime::Class, String>> = std::sync::OnceLock::new();
        CLASS.get_or_init(|| $crate::runtime::find_class($ns, $name)).clone()
    }};
}

/// A method, looked up once: `method!("Ns", "Class", "Name", count)` or with parameter types.
#[macro_export]
macro_rules! method {
    ($ns:literal, $class:literal, $name:literal, $count:literal $(, $param:literal)*) => {{
        static METHOD: std::sync::OnceLock<Result<$crate::runtime::Method, String>> = std::sync::OnceLock::new();
        METHOD
            .get_or_init(|| $crate::runtime::find_class($ns, $class)?.method($name, $count, &[$($param),*]))
            .clone()
    }};
}

/// A field, looked up once.
#[macro_export]
macro_rules! field {
    ($ns:literal, $class:literal, $name:literal) => {{
        static FIELD: std::sync::OnceLock<Result<$crate::runtime::Field, String>> = std::sync::OnceLock::new();
        FIELD.get_or_init(|| $crate::runtime::find_class($ns, $class)?.field($name)).clone()
    }};
}

pub use crate::{class, field, method};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_takes_an_object_itself_and_a_value_by_its_address() {
        let mut number = 1.5f32;
        let address = &mut number as *mut f32 as *mut c_void;
        assert_eq!(by_reference(&mut number), address);
        let mut object: Obj = address;
        assert_eq!(by_reference(&mut object), address);
    }

    #[test]
    fn a_method_comes_to_ours_and_its_own_still_works() {
        static THEIRS: OnceLock<usize> = OnceLock::new();
        type Call = unsafe extern "C" fn(i32) -> i32;
        unsafe extern "C" fn ours(number: i32) -> i32 {
            std::mem::transmute::<usize, Call>(THEIRS.get().copied().unwrap_or_default())(number) * 10
        }
        // As Mono starts a method (push rbp; mov rbp, rsp; sub rsp, 0x30; mov [rbp-8], rdi), then number + 1
        let code =
            b"\x55\x48\x8B\xEC\x48\x83\xEC\x30\x48\x89\x7D\xF8\x8D\x41\x01\x48\x8B\x7D\xF8\x48\x8D\x65\x00\x5D\xC3";
        unsafe {
            let at = VirtualAlloc(std::ptr::null_mut(), 64, 0x3000, 0x40) as *mut u8;
            at.copy_from(code.as_ptr(), code.len());
            let method: Call = std::mem::transmute(at);
            assert_eq!(method(4), 5);
            let theirs = redirect(at as usize, ours as *const () as usize).unwrap();
            _ = THEIRS.set(theirs);
            assert_eq!(method(4), 50);
            assert_eq!(std::mem::transmute::<usize, Call>(theirs)(4), 5);
            // Now it starts with our jump, which can't be moved
            assert!(redirect(at as usize, theirs).is_err());
        }
    }

    #[test]
    fn a_jump_never_cuts_an_instruction() {
        // GoldDiggerHUD.DrawOverdriveShortcut's: a bigger frame, and three registers
        let code =
            [0x55, 0x48, 0x8B, 0xEC, 0x48, 0x81, 0xEC, 0x70, 2, 0, 0, 0x48, 0x89, 0x7D, 0xE8, 0x4C, 0x89, 0x75, 0xF0];
        assert_eq!(under_jump(&code), Some(15));
        // cmp ecx, 1 isn't part of making a frame
        assert_eq!(under_jump(&[0x55, 0x48, 0x8B, 0xEC, 0x48, 0x83, 0xEC, 0x20, 0x83, 0xF9, 1, 0x75, 9, 0x90]), None);
    }

    #[test]
    fn a_structs_own_field_is_found_without_its_boxed_header() {
        // The struct at 0x40 of the object: its first field is right there, its third 8 bytes on
        assert_eq!(inside(0x40, HEADER), 0x40);
        assert_eq!(inside(0x40, HEADER + 8), 0x48);
    }
}
