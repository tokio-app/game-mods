//! Mono's embedding API, exported by mono-2.0-bdwgc.dll: the runtime of Unity games built with Mono.
//! IL2CPP's API was modeled on it, so most calls map one to one; the differences are below.

use super::{text, Obj, Ptr};
use std::ffi::{c_char, c_void, CStr};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

api! {
    "mono_", "mono-2.0-bdwgc.dll",
    domain_get: fn() -> Ptr;
    assembly_foreach: fn(unsafe extern "C" fn(Ptr, *mut c_void), *mut c_void) -> ();
    assembly_get_image: fn(Ptr) -> Ptr;
    class_from_name: fn(Ptr, *const c_char, *const c_char) -> Ptr;
    class_get_methods: fn(Ptr, *mut *mut c_void) -> Ptr;
    class_get_field_from_name: fn(Ptr, *const c_char) -> Ptr;
    class_get_parent: fn(Ptr) -> Ptr;
    class_get_type: fn(Ptr) -> Ptr;
    class_get_name: fn(Ptr) -> *const c_char;
    class_from_mono_type: fn(Ptr) -> Ptr;
    class_vtable: fn(Ptr, Ptr) -> Ptr;
    method_get_name: fn(Ptr) -> *const c_char;
    method_get_class: fn(Ptr) -> Ptr;
    method_signature: fn(Ptr) -> Ptr;
    method_full_name: fn(Ptr, i32) -> *mut c_char;
    compile_method: fn(Ptr) -> *mut u8;
    signature_get_params: fn(Ptr, *mut *mut c_void) -> Ptr;
    type_get_name: fn(Ptr) -> *mut c_char;
    type_get_object: fn(Ptr, Ptr) -> Obj;
    free: fn(*mut c_void) -> ();
    runtime_invoke: fn(Ptr, Obj, *mut *mut c_void, *mut Obj) -> Obj;
    object_new: fn(Ptr, Ptr) -> Obj;
    object_unbox: fn(Obj) -> *mut c_void;
    object_get_class: fn(Obj) -> Ptr;
    object_to_string: fn(Obj, *mut Obj) -> Obj;
    string_new: fn(Ptr, *const c_char) -> Obj;
    string_chars: fn(Obj) -> *const u16;
    string_length: fn(Obj) -> i32;
    field_get_value: fn(Obj, Ptr, *mut c_void) -> ();
    field_set_value: fn(Obj, Ptr, *mut c_void) -> ();
    field_get_parent: fn(Ptr) -> Ptr;
    field_get_offset: fn(Ptr) -> u32;
    field_static_get_value: fn(Ptr, Ptr, *mut c_void) -> ();
    field_static_set_value: fn(Ptr, Ptr, *mut c_void) -> ();
    gchandle_new_v2: fn(Obj, i32) -> usize;
    gchandle_get_target_v2: fn(usize) -> Obj;
    gchandle_free_v2: fn(usize) -> ();
    array_length: fn(Obj) -> usize;
}

static API: OnceLock<Api> = OnceLock::new();

pub unsafe fn init(mono: *mut c_void) -> Result<(), String> {
    let api = Api::load(mono)?;
    let _ = API.set(api);
    Ok(())
}

fn api() -> &'static Api {
    API.get().expect("Mono used before init")
}

// Strings, objects and System.Type objects belong to a domain: the main thread's
unsafe fn domain() -> Ptr {
    (api().domain_get)()
}

unsafe extern "C" fn collect(assembly: Ptr, list: *mut c_void) {
    (*(list as *mut Vec<Ptr>)).push(assembly);
}

pub unsafe fn find_class(namespace: &CStr, name: &CStr) -> Ptr {
    let a = api();
    // Looked up after the walk, which holds Mono's assemblies lock
    let mut assemblies: Vec<Ptr> = Vec::new();
    (a.assembly_foreach)(collect, &mut assemblies as *mut Vec<Ptr> as *mut c_void);
    for assembly in assemblies {
        let class = (a.class_from_name)((a.assembly_get_image)(assembly), namespace.as_ptr(), name.as_ptr());
        if !class.is_null() {
            return class;
        }
    }
    null()
}

/// A Mono game has all of Unity's C#, so nothing needs this.
pub unsafe fn engine_call(_: &CStr) -> Ptr {
    null()
}

pub unsafe fn object_class(obj: Obj) -> Ptr {
    (api().object_get_class)(obj)
}

pub unsafe fn class_name(class: Ptr) -> *const c_char {
    (api().class_get_name)(class)
}

pub unsafe fn methods(class: Ptr, iter: &mut *mut c_void) -> Ptr {
    (api().class_get_methods)(class, iter)
}

pub unsafe fn method_name(method: Ptr) -> *const c_char {
    (api().method_get_name)(method)
}

pub unsafe fn method_class(method: Ptr) -> Ptr {
    (api().method_get_class)(method)
}

// Mono exports no is-generic check, but its full name of a generic method names the parameters:
// "UnityEngine.Object:FindAnyObjectByType<T>"
pub unsafe fn method_is_generic(method: Ptr) -> bool {
    let a = api();
    let raw = (a.method_full_name)(method, 0);
    let full = text(raw);
    (a.free)(raw as *mut c_void);
    full.contains(&format!(":{}<", text((a.method_get_name)(method))))
}

/// Where the method's machine code is, made now if it never ran.
pub unsafe fn method_code(method: Ptr) -> *mut u8 {
    (api().compile_method)(method)
}

pub unsafe fn method_params(method: Ptr) -> Vec<Ptr> {
    let a = api();
    let signature = (a.method_signature)(method);
    let mut params = Vec::new();
    if signature.is_null() {
        return params;
    }
    let mut iter: *mut c_void = null_mut();
    loop {
        let ty = (a.signature_get_params)(signature, &mut iter);
        if ty.is_null() {
            return params;
        }
        params.push(ty);
    }
}

pub unsafe fn type_name(ty: Ptr) -> String {
    let raw = (api().type_get_name)(ty);
    let name = text(raw);
    (api().free)(raw as *mut c_void);
    name
}

pub unsafe fn class_from_type(ty: Ptr) -> Ptr {
    (api().class_from_mono_type)(ty)
}

// Walks up the parents itself, in case this Mono's lookup doesn't, as IL2CPP's does
pub unsafe fn field(class: Ptr, name: &CStr) -> Ptr {
    let a = api();
    let mut class = class;
    while !class.is_null() {
        let field = (a.class_get_field_from_name)(class, name.as_ptr());
        if !field.is_null() {
            return field;
        }
        class = (a.class_get_parent)(class);
    }
    null()
}

pub unsafe fn type_object(class: Ptr) -> Obj {
    (api().type_get_object)(domain(), (api().class_get_type)(class))
}

pub unsafe fn new_object(class: Ptr) -> Obj {
    (api().object_new)(domain(), class)
}

pub unsafe fn invoke(method: Ptr, obj: Obj, args: *mut *mut c_void, exception: *mut Obj) -> Obj {
    (api().runtime_invoke)(method, obj, args, exception)
}

// The exception's ToString, its first line: the type and the message, without the stack
pub unsafe fn exception_text(exception: Obj) -> String {
    let a = api();
    let mut thrown: Obj = null_mut();
    let s = (a.object_to_string)(exception, &mut thrown);
    if s.is_null() || !thrown.is_null() {
        return text((a.class_get_name)((a.object_get_class)(exception)));
    }
    let chars = std::slice::from_raw_parts((a.string_chars)(s), (a.string_length)(s) as usize);
    String::from_utf16_lossy(chars).lines().next().unwrap_or_default().to_string()
}

pub unsafe fn field_get(obj: Obj, field: Ptr, out: *mut c_void) {
    (api().field_get_value)(obj, field, out)
}

pub unsafe fn field_set(obj: Obj, field: Ptr, value: *mut c_void) {
    (api().field_set_value)(obj, field, value)
}

pub unsafe fn field_offset(field: Ptr) -> usize {
    (api().field_get_offset)(field) as usize
}

// Static fields live in the class's vtable for the domain; constants are read from the metadata
pub unsafe fn field_static_get(field: Ptr, out: *mut c_void) {
    let a = api();
    let vtable = (a.class_vtable)(domain(), (a.field_get_parent)(field));
    if !vtable.is_null() {
        (a.field_static_get_value)(vtable, field, out)
    }
}

pub unsafe fn field_static_set(field: Ptr, value: Obj) {
    let a = api();
    let vtable = (a.class_vtable)(domain(), (a.field_get_parent)(field));
    if !vtable.is_null() {
        (a.field_static_set_value)(vtable, field, value)
    }
}

pub unsafe fn unbox(obj: Obj) -> *mut c_void {
    (api().object_unbox)(obj)
}

pub unsafe fn string_new(s: &CStr) -> Obj {
    (api().string_new)(domain(), s.as_ptr())
}

pub unsafe fn string_chars(s: Obj) -> *const u16 {
    (api().string_chars)(s)
}

pub unsafe fn string_length(s: Obj) -> i32 {
    (api().string_length)(s)
}

pub unsafe fn array_len(array: Obj) -> usize {
    (api().array_length)(array)
}

// Unity's Mono hands out pointers; the functions without _v2 keep 32 bits of them and crash
pub unsafe fn gchandle_new(obj: Obj) -> usize {
    (api().gchandle_new_v2)(obj, 0)
}

pub unsafe fn gchandle_target(handle: usize) -> Obj {
    (api().gchandle_get_target_v2)(handle)
}

pub unsafe fn gchandle_free(handle: usize) {
    (api().gchandle_free_v2)(handle)
}
