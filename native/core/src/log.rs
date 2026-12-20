//! The game's log, `<stem>.log` next to its exe (TokioPlayrooms.log), started over at each start of
//! the game.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    weekday: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}

extern "system" {
    fn GetModuleFileNameW(module: *mut std::ffi::c_void, name: *mut u16, size: u32) -> u32;
    fn GetLocalTime(time: *mut SystemTime);
}

/// A file next to the game's exe.
pub fn beside_exe(name: &str) -> PathBuf {
    let mut buffer = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buffer[..n])).with_file_name(name)
}

pub fn write(line: &str) {
    static FILE: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    let Some(file) = FILE.get_or_init(|| {
        let game = crate::game()?;
        File::create(beside_exe(&format!("{}.log", game.stem))).ok().map(Mutex::new)
    }) else {
        return;
    };
    let mut t = SystemTime::default();
    unsafe { GetLocalTime(&mut t) };
    let mut file = file.lock().unwrap_or_else(|e| e.into_inner());
    let _ = writeln!(file, "{:02}:{:02}:{:02}.{:03} {line}", t.hour, t.minute, t.second, t.millis);
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}

/// Logs a failure only when it differs from the last one in its slot, so one that repeats every
/// frame or every retry is written once.
pub struct Once(Mutex<String>);

impl Default for Once {
    fn default() -> Self {
        Self::new()
    }
}

impl Once {
    pub const fn new() -> Self {
        Once(Mutex::new(String::new()))
    }

    pub fn log(&self, line: &str) {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *last != line {
            write(line);
            *last = line.to_string();
        }
    }

    pub fn reset(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
