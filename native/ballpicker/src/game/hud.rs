//! What viewers do, on the screen. The game draws its own with NoesisGUI, not with Unity's UI, so this is the core's, in
//! the game's colors and font.

use super::{balls, playing, timed, tools};
use std::cell::RefCell;
use std::ptr::null_mut;
use tokio_mod_core::hud::{self, Color, Look};
use tokio_mod_core::notice::Left;
use tokio_mod_core::runtime::{arg, array_items, array_len, class, field, method, string, Obj, Pin};
use tokio_mod_core::unity;

const LOOK: Look = Look {
    font,
    letters: 27.0,
    ink: Color::rgb(0x1F3A2B),
    numbers: 0xC2329F,
    paper: Color::rgb(0xFFF9EE),
    edge: Color::rgb(0x1F3A2B),
    line: 3.0,
    corner: 25.0,
    ring: Color::rgb(0xE14FC6),
    track: Color::rgb(0xD8D6C4),
    // Under the yard's sign, and over the card the game shows for the picker
    top: 150.0,
    up: 70.0,
};

pub fn tick() -> Result<(), String> {
    let now = f64::from(unity::time()?);
    let mut running = vec![("rain_balls", Left::Count(balls::left()))];
    running.extend(timed::running(now));
    running.extend(tools::running(now));
    hud::tick(&LOOK, &running, || Ok(playing().ok()))
}

const FONT: &str = "Fredoka-Bold";

/// The font of the game's own signs. NoesisGUI keeps it as its file's bytes, and TextMeshPro reads it from a file.
fn font() -> Result<Obj, String> {
    thread_local! {
        static MADE: RefCell<Option<Pin>> = const { RefCell::new(None) };
    }
    if let Some(font) = MADE.with_borrow(|made| made.as_ref().map(Pin::get)).filter(|font| unity::alive(*font)) {
        return Ok(font);
    }
    let theirs = unity::first_in(unity::find_all(class!("", "NoesisFont")?)?, |font| Ok(unity::name(font)? == FONT))?;
    let bytes: Obj = field!("", "NoesisFont", "content")?.get(theirs.ok_or(format!("The game has no {FONT}"))?);
    let bytes = unsafe { std::slice::from_raw_parts(array_items::<u8>(bytes), array_len(bytes)) };
    let file = std::env::temp_dir().join("TokioBallPicker.ttf");
    // Written once: TextMeshPro keeps reading from it
    if std::fs::read(&file).ok().as_deref() != Some(bytes) {
        std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    // As TextMeshPro makes one by itself: 90 points, 9 pixels around each letter, SDFAA
    let (mut face, mut points, mut around, mut smooth, mut size) = (0i32, 90i32, 9i32, 4165i32, 1024i32);
    let made = method!("TMPro", "TMP_FontAsset", "CreateFontAsset", 7, "String")?.call(
        null_mut(),
        &mut [
            string(&file.to_string_lossy()),
            arg(&mut face),
            arg(&mut points),
            arg(&mut around),
            arg(&mut smooth),
            arg(&mut { size }),
            arg(&mut size),
        ],
    )?;
    if !unity::alive(made) {
        return Err(format!("TextMeshPro can't read {}", file.display()));
    }
    MADE.set(Some(Pin::new(made)));
    Ok(made)
}
