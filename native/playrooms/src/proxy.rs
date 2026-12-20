//! Windows' own version.dll functions, passed on: the game imports some of them, and so may
//! anything else in its process that asks for version.dll by name.

use std::ffi::c_void;
use std::sync::OnceLock;

extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

fn real(name: &[u8]) -> *mut c_void {
    static SYSTEM: OnceLock<usize> = OnceLock::new();
    let module = *SYSTEM.get_or_init(|| unsafe {
        let mut dir = [0u16; 260];
        let n = GetSystemDirectoryW(dir.as_mut_ptr(), 260) as usize;
        let mut path: Vec<u16> = dir[..n].to_vec();
        path.extend("\\version.dll".encode_utf16());
        path.push(0);
        LoadLibraryW(path.as_ptr()) as usize
    });
    unsafe { crate::GetProcAddress(module as *mut c_void, name.as_ptr() as *const std::ffi::c_char) }
}

// Each export calls Windows' own with the same arguments. Up to four go in registers on x64, so
// a pass-through of four pointers fits every function of version.dll with that many; the two
// with more take theirs by name.
macro_rules! pass {
    ($($name:ident),*) => {$(
        #[no_mangle]
        pub unsafe extern "system" fn $name(a: usize, b: usize, c: usize, d: usize) -> usize {
            let f: unsafe extern "system" fn(usize, usize, usize, usize) -> usize =
                std::mem::transmute(real(concat!(stringify!($name), "\0").as_bytes()));
            f(a, b, c, d)
        }
    )*};
}

pass!(
    GetFileVersionInfoA,
    GetFileVersionInfoByHandle,
    GetFileVersionInfoExA,
    GetFileVersionInfoExW,
    GetFileVersionInfoSizeA,
    GetFileVersionInfoSizeExA,
    GetFileVersionInfoSizeExW,
    GetFileVersionInfoSizeW,
    GetFileVersionInfoW,
    VerLanguageNameA,
    VerLanguageNameW,
    VerQueryValueA,
    VerQueryValueW
);

// VerFindFile takes 8 arguments
#[no_mangle]
pub unsafe extern "system" fn VerFindFileA(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
) -> usize {
    let real_fn: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        std::mem::transmute(real(b"VerFindFileA\0"));
    real_fn(a, b, c, d, e, f, g, h)
}
#[no_mangle]
pub unsafe extern "system" fn VerFindFileW(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
) -> usize {
    let real_fn: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        std::mem::transmute(real(b"VerFindFileW\0"));
    real_fn(a, b, c, d, e, f, g, h)
}
// VerInstallFile takes 8 too
#[no_mangle]
pub unsafe extern "system" fn VerInstallFileA(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
) -> usize {
    let real_fn: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        std::mem::transmute(real(b"VerInstallFileA\0"));
    real_fn(a, b, c, d, e, f, g, h)
}
#[no_mangle]
pub unsafe extern "system" fn VerInstallFileW(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
) -> usize {
    let real_fn: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        std::mem::transmute(real(b"VerInstallFileW\0"));
    real_fn(a, b, c, d, e, f, g, h)
}
