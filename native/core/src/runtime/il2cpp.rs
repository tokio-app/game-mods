//! IL2CPP's C API, exported by GameAssembly.dll: the runtime of games built with IL2CPP.

use super::{text, Obj, Ptr};
use std::ffi::{c_char, c_void, CStr};
use std::ptr::null;
use std::sync::OnceLock;

api! {
    "il2cpp_", "GameAssembly.dll",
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
    field_get_offset: fn(Ptr) -> usize;
    field_static_get_value: fn(Ptr, *mut c_void) -> ();
    field_static_set_value: fn(Ptr, *mut c_void) -> ();
    // A handle is a pointer into the runtime's handle table: a u32 cut it in half
    gchandle_new: fn(Obj, bool) -> usize;
    gchandle_get_target: fn(usize) -> Obj;
    gchandle_free: fn(usize) -> ();
    format_exception: fn(Obj, *mut c_char, i32) -> ();
    array_length: fn(Obj) -> u32;
    resolve_icall: fn(*const c_char) -> Ptr;
}

static API: OnceLock<Api> = OnceLock::new();

pub unsafe fn init(game_assembly: *mut c_void) -> Result<(), String> {
    let api = Api::load(game_assembly)?;
    let _ = API.set(api);
    Ok(())
}

fn api() -> &'static Api {
    API.get().expect("IL2CPP used before init")
}

pub unsafe fn find_class(namespace: &CStr, name: &CStr) -> Ptr {
    let a = api();
    let mut count = 0;
    let assemblies = (a.domain_get_assemblies)((a.domain_get)(), &mut count);
    for i in 0..count {
        let class = (a.class_from_name)((a.assembly_get_image)(*assemblies.add(i)), namespace.as_ptr(), name.as_ptr());
        if !class.is_null() {
            return class;
        }
    }
    null()
}

pub unsafe fn engine_call(name: &CStr) -> Ptr {
    (api().resolve_icall)(name.as_ptr())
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

pub unsafe fn method_is_generic(method: Ptr) -> bool {
    (api().method_is_generic)(method)
}

pub unsafe fn method_params(method: Ptr) -> Vec<Ptr> {
    let a = api();
    (0..(a.method_get_param_count)(method)).map(|i| (a.method_get_param)(method, i)).collect()
}

pub unsafe fn type_name(ty: Ptr) -> String {
    let raw = (api().type_get_name)(ty);
    let name = text(raw);
    (api().free)(raw as *mut c_void);
    name
}

pub unsafe fn class_from_type(ty: Ptr) -> Ptr {
    (api().class_from_type)(ty)
}

pub unsafe fn field(class: Ptr, name: &CStr) -> Ptr {
    (api().class_get_field_from_name)(class, name.as_ptr())
}

pub unsafe fn type_object(class: Ptr) -> Obj {
    (api().type_get_object)((api().class_get_type)(class))
}

pub unsafe fn new_object(class: Ptr) -> Obj {
    (api().object_new)(class)
}

pub unsafe fn invoke(method: Ptr, obj: Obj, args: *mut *mut c_void, exception: *mut Obj) -> Obj {
    (api().runtime_invoke)(method, obj, args, exception)
}

pub unsafe fn exception_text(exception: Obj) -> String {
    let mut buffer = [0u8; 1024];
    (api().format_exception)(exception, buffer.as_mut_ptr() as *mut c_char, buffer.len() as i32);
    text(buffer.as_ptr() as *const c_char)
}

pub unsafe fn field_get(obj: Obj, field: Ptr, out: *mut c_void) {
    (api().field_get_value)(obj, field, out)
}

pub unsafe fn field_set(obj: Obj, field: Ptr, value: *mut c_void) {
    (api().field_set_value)(obj, field, value)
}

pub unsafe fn field_offset(field: Ptr) -> usize {
    (api().field_get_offset)(field)
}

pub unsafe fn field_static_get(field: Ptr, out: *mut c_void) {
    (api().field_static_get_value)(field, out)
}

pub unsafe fn field_static_set(field: Ptr, value: Obj) {
    (api().field_static_set_value)(field, value)
}

pub unsafe fn unbox(obj: Obj) -> *mut c_void {
    (api().object_unbox)(obj)
}

pub unsafe fn string_new(s: &CStr) -> Obj {
    (api().string_new)(s.as_ptr())
}

pub unsafe fn string_chars(s: Obj) -> *const u16 {
    (api().string_chars)(s)
}

pub unsafe fn string_length(s: Obj) -> i32 {
    (api().string_length)(s)
}

pub unsafe fn array_len(array: Obj) -> usize {
    (api().array_length)(array) as usize
}

pub unsafe fn gchandle_new(obj: Obj) -> usize {
    (api().gchandle_new)(obj, false)
}

pub unsafe fn gchandle_target(handle: usize) -> Obj {
    (api().gchandle_get_target)(handle)
}

pub unsafe fn gchandle_free(handle: usize) {
    (api().gchandle_free)(handle)
}
