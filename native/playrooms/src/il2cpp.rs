//! The IL2CPP runtime's C API, exported by GameAssembly.dll, and helpers over it. Main thread only:
//! the garbage collector stops the game when a thread it doesn't know touches managed memory.
//!
//! The collector is Boehm: it doesn't move objects and scans the main thread's stack, not Rust's
//! heap. So managed pointers live in locals within the frame that got them, and anything kept
//! across frames is held through a GC handle (`Pin`).

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

pub type Obj = *mut c_void;
type Ptr = *const c_void;

macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
        pub struct Api {
            $(pub $name: unsafe extern "C" fn($($arg),*) -> $ret,)*
        }

        impl Api {
            unsafe fn load(module: *mut c_void) -> Result<Api, String> {
                Ok(Api {
                    $($name: {
                        let name = concat!("il2cpp_", stringify!($name), "\0");
                        let f = crate::GetProcAddress(module, name.as_ptr() as *const c_char);
                        if f.is_null() {
                            return Err(format!("GameAssembly.dll has no {}", name.trim_end_matches('\0')));
                        }
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) -> $ret>(f)
                    },)*
                })
            }
        }
    };
}

api! {
    domain_get: fn() -> Ptr;
    domain_get_assemblies: fn(Ptr, *mut usize) -> *const Ptr;
    assembly_get_image: fn(Ptr) -> Ptr;
    class_from_name: fn(Ptr, *const c_char, *const c_char) -> Ptr;
    class_get_methods: fn(Ptr, *mut *mut c_void) -> Ptr;
    class_get_field_from_name: fn(Ptr, *const c_char) -> Ptr;
    class_get_type: fn(Ptr) -> Ptr;
    class_get_name: fn(Ptr) -> *const c_char;
    class_from_type: fn(Ptr) -> Ptr;
    method_get_name: fn(Ptr) -> *const c_char;
    method_get_class: fn(Ptr) -> Ptr;
    method_get_param_count: fn(Ptr) -> u32;
    method_get_param: fn(Ptr, u32) -> Ptr;
    method_is_generic: fn(Ptr) -> bool;
    type_get_name: fn(Ptr) -> *mut c_char;
    type_get_object: fn(Ptr) -> Obj;
    free: fn(*mut c_void) -> ();
    runtime_invoke: fn(Ptr, Obj, *mut *mut c_void, *mut Obj) -> Obj;
    object_new: fn(Ptr) -> Obj;
    object_unbox: fn(Obj) -> *mut c_void;
    object_get_class: fn(Obj) -> Ptr;
    string_new: fn(*const c_char) -> Obj;
    string_chars: fn(Obj) -> *const u16;
    string_length: fn(Obj) -> i32;
    field_get_value: fn(Obj, Ptr, *mut c_void) -> ();
    field_set_value: fn(Obj, Ptr, *mut c_void) -> ();
    // A handle is a pointer into the runtime's handle table: a u32 cut it in half
    gchandle_new: fn(Obj, bool) -> usize;
    gchandle_get_target: fn(usize) -> Obj;
    gchandle_free: fn(usize) -> ();
    format_exception: fn(Obj, *mut c_char, i32) -> ();
    array_length: fn(Obj) -> u32;
}

static API: OnceLock<Api> = OnceLock::new();

pub unsafe fn init(game_assembly: *mut c_void) -> Result<(), String> {
    let api = Api::load(game_assembly)?;
    let _ = API.set(api);
    Ok(())
}

fn api() -> &'static Api {
    API.get().expect("il2cpp API used before init")
}

// Pointers to the runtime's metadata, which never moves or goes away
#[derive(Clone, Copy)]
pub struct Class(Ptr);
#[derive(Clone, Copy)]
pub struct Method(Ptr);
#[derive(Clone, Copy)]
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
    let (ns, n) = (cstr(namespace), cstr(name));
    unsafe {
        let a = api();
        let mut count = 0;
        let assemblies = (a.domain_get_assemblies)((a.domain_get)(), &mut count);
        for i in 0..count {
            let class = (a.class_from_name)((a.assembly_get_image)(*assemblies.add(i)), ns.as_ptr(), n.as_ptr());
            if !class.is_null() {
                return Ok(Class(class));
            }
        }
    }
    Err(format!("The game has no {namespace}.{name}"))
}

impl Class {
    pub fn of(obj: Obj) -> Class {
        Class(unsafe { (api().object_get_class)(obj) })
    }

    pub fn name(self) -> String {
        unsafe { text((api().class_get_name)(self.0)) }
    }

    /// A method of this class itself, by name and parameter count. `params`, when not empty, picks
    /// an overload by the ends of its parameters' type names (`"Vector3"`, `"RaycastHit&"`).
    pub fn method(self, name: &str, count: u32, params: &[&str]) -> Result<Method, String> {
        unsafe {
            let a = api();
            let mut iter: *mut c_void = std::ptr::null_mut();
            loop {
                let m = (a.class_get_methods)(self.0, &mut iter);
                if m.is_null() {
                    break;
                }
                if text((a.method_get_name)(m)) != name
                    || (a.method_get_param_count)(m) != count
                    || (a.method_is_generic)(m)
                {
                    continue;
                }
                let fits = params.iter().enumerate().all(|(i, want)| {
                    let raw = (a.type_get_name)((a.method_get_param)(m, i as u32));
                    let got = text(raw);
                    (a.free)(raw as *mut c_void);
                    got == *want || got.ends_with(&format!(".{want}"))
                });
                if fits {
                    return Ok(Method(m));
                }
            }
        }
        Err(format!("The game has no {}.{name} with {count} parameters", self.name()))
    }

    pub fn field(self, name: &str) -> Result<Field, String> {
        let f = unsafe { (api().class_get_field_from_name)(self.0, cstr(name).as_ptr()) };
        if f.is_null() {
            Err(format!("The game has no {}.{name}", self.name()))
        } else {
            Ok(Field(f))
        }
    }

    /// The class's System.Type, for Unity's lookups.
    pub fn type_object(self) -> Obj {
        unsafe { (api().type_get_object)((api().class_get_type)(self.0)) }
    }

    /// A new object, its constructor not run yet.
    pub fn new_object(self) -> Obj {
        unsafe { (api().object_new)(self.0) }
    }
}

impl Method {
    /// Where the MethodInfo keeps the method's code pointer: its first field.
    pub fn code_slot(self) -> *mut usize {
        self.0 as *mut usize
    }

    /// The class of the method's parameter `index` (like the `List<BallSpot>` a method fills).
    pub fn param_class(self, index: u32) -> Class {
        unsafe { Class((api().class_from_type)((api().method_get_param)(self.0, index))) }
    }

    /// Calls it. `args` holds an object pointer for a reference type, a pointer to the value for a
    /// value type, and a pointer to the storage for out and ref. A value type comes back boxed.
    /// The game's exception comes back as its text.
    pub fn call(self, obj: Obj, args: &mut [*mut c_void]) -> Result<Obj, String> {
        unsafe {
            let a = api();
            let mut exception: Obj = std::ptr::null_mut();
            let result = (a.runtime_invoke)(self.0, obj, args.as_mut_ptr(), &mut exception);
            if exception.is_null() {
                return Ok(result);
            }
            let mut buffer = [0u8; 1024];
            (a.format_exception)(exception, buffer.as_mut_ptr() as *mut c_char, buffer.len() as i32);
            let class = Class((a.method_get_class)(self.0)).name();
            let name = text((a.method_get_name)(self.0));
            Err(format!("{class}.{name}: {}", text(buffer.as_ptr() as *const c_char).trim()))
        }
    }
}

impl Field {
    pub fn get<T: Copy>(self, obj: Obj) -> T {
        let mut value = std::mem::MaybeUninit::<T>::zeroed();
        unsafe {
            (api().field_get_value)(obj, self.0, value.as_mut_ptr() as *mut c_void);
            value.assume_init()
        }
    }

    pub fn set<T: Copy>(self, obj: Obj, mut value: T) {
        unsafe { (api().field_set_value)(obj, self.0, &mut value as *mut T as *mut c_void) }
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
    unsafe { Ok(((api().object_unbox)(boxed) as *const T).read_unaligned()) }
}

pub fn unbox_bool(boxed: Obj) -> Result<bool, String> {
    Ok(unbox::<u8>(boxed)? != 0)
}

pub fn string(s: &str) -> Obj {
    let s = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe { (api().string_new)(s.as_ptr()) }
}

pub fn read_string(s: Obj) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        let chars = std::slice::from_raw_parts((api().string_chars)(s), (api().string_length)(s) as usize);
        Some(String::from_utf16_lossy(chars))
    }
}

/// The elements of a managed array of references, read while the array is alive.
pub fn array_get(array: Obj, index: usize) -> Obj {
    // Il2CppArray: object header (16), bounds (8), length (8), then the elements
    unsafe { *((array as *const u8).add(32) as *const Obj).add(index) }
}

pub fn array_len(array: Obj) -> usize {
    if array.is_null() {
        0
    } else {
        unsafe { (api().array_length)(array) as usize }
    }
}

/// A managed object kept across frames: the collector won't take it while the handle lives.
pub struct Pin(usize);

impl Pin {
    pub fn new(obj: Obj) -> Pin {
        Pin(unsafe { (api().gchandle_new)(obj, false) })
    }

    pub fn get(&self) -> Obj {
        unsafe { (api().gchandle_get_target)(self.0) }
    }

    pub fn free(self) {
        unsafe { (api().gchandle_free)(self.0) }
    }
}

/// A class, looked up once.
macro_rules! class {
    ($ns:literal, $name:literal) => {{
        static CLASS: std::sync::OnceLock<Result<$crate::il2cpp::Class, String>> = std::sync::OnceLock::new();
        CLASS.get_or_init(|| $crate::il2cpp::find_class($ns, $name)).clone()
    }};
}

/// A method, looked up once: `method!("Ns", "Class", "Name", count)` or with parameter types.
macro_rules! method {
    ($ns:literal, $class:literal, $name:literal, $count:literal $(, $param:literal)*) => {{
        static METHOD: std::sync::OnceLock<Result<$crate::il2cpp::Method, String>> = std::sync::OnceLock::new();
        METHOD
            .get_or_init(|| $crate::il2cpp::find_class($ns, $class)?.method($name, $count, &[$($param),*]))
            .clone()
    }};
}

/// A field, looked up once.
macro_rules! field {
    ($ns:literal, $class:literal, $name:literal) => {{
        static FIELD: std::sync::OnceLock<Result<$crate::il2cpp::Field, String>> = std::sync::OnceLock::new();
        FIELD.get_or_init(|| $crate::il2cpp::find_class($ns, $class)?.field($name)).clone()
    }};
}

pub(crate) use {class, field, method};
