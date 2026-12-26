//! Windows' own version.dll functions, passed on: the game imports some of them, and so may
//! anything else in its process that asks for version.dll by name.

use std::ffi::c_void;
use std::sync::OnceLock;

extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

/// The system's version.dll function of that name (NUL-terminated).
pub fn real(name: &[u8]) -> *mut c_void {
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

/// Windows' 17 version.dll functions, exported from the game crate's own DLL. Each calls Windows'
/// own with the same arguments. Up to four go in registers on x64, so a pass-through of four
/// pointers fits every function with that many; GetFileVersionInfoEx takes 5, and VerFindFile and
/// VerInstallFile 8: with fewer, a pass-through of eight only copies what's on the caller's stack.
#[macro_export]
macro_rules! version_dll_exports {
    () => {
        $crate::version_dll_exports!(@4
            GetFileVersionInfoA,
            GetFileVersionInfoByHandle,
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
        $crate::version_dll_exports!(@8
            GetFileVersionInfoExA,
            GetFileVersionInfoExW,
            VerFindFileA,
            VerFindFileW,
            VerInstallFileA,
            VerInstallFileW
        );
    };
    (@4 $($name:ident),*) => {$(
        /// # Safety
        /// Windows' own, called with its arguments.
        #[no_mangle]
        pub unsafe extern "system" fn $name(a: usize, b: usize, c: usize, d: usize) -> usize {
            let real: unsafe extern "system" fn(usize, usize, usize, usize) -> usize =
                ::std::mem::transmute($crate::proxy::real(concat!(stringify!($name), "\0").as_bytes()));
            real(a, b, c, d)
        }
    )*};
    (@8 $($name:ident),*) => {$(
        /// # Safety
        /// Windows' own, called with its arguments.
        #[no_mangle]
        #[allow(clippy::too_many_arguments)]
        pub unsafe extern "system" fn $name(
            a: usize,
            b: usize,
            c: usize,
            d: usize,
            e: usize,
            f: usize,
            g: usize,
            h: usize,
        ) -> usize {
            let real: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
                ::std::mem::transmute($crate::proxy::real(concat!(stringify!($name), "\0").as_bytes()));
            real(a, b, c, d, e, f, g, h)
        }
    )*};
}
