//! Our own piece of a Unity game's screen, for the games without messages or lines of their own to borrow: what just
//! happened at the top, the newest first, and what still runs at the right, each with a ring that empties. Over the
//! messages, bigger, the counter of a game that has one (`COUNTER`). It's Unity's own UI over the game, in the game's font
//! and colors (`Look`). It lives under one of the game's objects and goes with it.

use crate::notice::{self, Left, Line, COUNTER};
use crate::protocol::Request;
use crate::runtime::{arg, class, engine_call, field, method, string, unbox, unbox_bool, Class, Obj, Pin};
use crate::unity::{self, Vec3};
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

/// Red, green, blue and how solid it is, from 0 to 1, as Unity's.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color([f32; 4]);

impl Color {
    /// From 0xRRGGBB.
    pub const fn rgb(hex: u32) -> Color {
        Color::rgba(hex, 1.0)
    }

    pub const fn rgba(hex: u32, solid: f32) -> Color {
        let (r, g, b) = ((hex >> 16) & 0xFF, (hex >> 8) & 0xFF, hex & 0xFF);
        Color([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, solid])
    }

    /// The way from this one to another, from 0 to 1.
    fn to(self, other: Color, way: f32) -> Color {
        Color(std::array::from_fn(|i| self.0[i] + (other.0[i] - self.0[i]) * way))
    }
}

/// How it looks in a game. The sizes are for a screen 1080 high, and grow and shrink with it.
pub struct Look {
    /// The game's own font, TextMeshPro's or Unity's. Null while it isn't there yet.
    pub font: fn() -> Result<Obj, String>,
    pub letters: f32,
    pub ink: Color,
    /// The numbers' color, as 0xRRGGBB.
    pub numbers: u32,
    pub paper: Color,
    /// The line around the paper and how thick it is, and how round the corners are.
    pub edge: Color,
    pub line: f32,
    pub corner: f32,
    pub ring: Color,
    /// The part of the ring that's gone.
    pub track: Color,
    /// How far from the top the messages start, right under the counter, and how far over the middle the lines are.
    pub top: f32,
    pub up: f32,
}

// The papers' height, the room between two, and from their sides to the text
const TALL: f32 = 50.0;
const APART: f32 = 9.0;
const SIDE: f32 = 22.0;
// The ring, and its room to the text and to the paper's right end
const RING: f32 = 36.0;
const BESIDE: f32 = 14.0;
const IN: f32 = 7.0;
// From the lines to the screen's right end
const MARGIN: f32 = 40.0;
// How much bigger the counter is
const BIG: f32 = 1.4;
// The most messages at once and the most lines
const MESSAGES: usize = 6;
const LINES: usize = 14;
// How long a message takes to come, stays, and takes to go
const COMES: Duration = Duration::from_millis(250);
const STAYS: Duration = Duration::from_secs(5);
const GOES: Duration = Duration::from_millis(250);
// One that came behind a menu shows when it closes, up to so long after: past it, it may be another game
const MISSED: Duration = Duration::from_secs(60);

struct Canvas {
    // Its GameObject, and the game's object it's under, compared only
    object: Pin,
    under: usize,
    shown: bool,
    font: Pin,
    paper: Pin,
    ring: Pin,
}

struct Message {
    text: String,
    paper: Pin,
    // Its CanvasGroup
    solid: Pin,
    came: Instant,
    goes: Instant,
    // How far from the top, its size and how solid it is, as last drawn
    drawn: Option<(f32, f32, f32)>,
}

struct Row {
    action: &'static str,
    paper: Pin,
    label: Pin,
    ring: Pin,
    // None until it's first written
    amount: Option<String>,
    // How wide its words are, and how many characters its number had then
    wide: f32,
    long: usize,
    // Its place among how many, as last drawn
    drawn: Option<(usize, usize)>,
}

struct Counter {
    amount: String,
    paper: Pin,
    label: Pin,
    // As a row's
    wide: f32,
    long: usize,
    // The look's, as last drawn: a game moves it out of the way of something of its own
    top: f32,
}

#[derive(Default)]
struct Hud {
    canvas: Option<Canvas>,
    counter: Option<Counter>,
    // What happened since it was last drawn, and when
    said: Vec<(Instant, Request)>,
    messages: Vec<Message>,
    rows: Vec<Row>,
}

thread_local! {
    static HUD: RefCell<Hud> = RefCell::default();
}

/// Shows what just happened: "Ana (Rose): Blackout 10 s".
pub fn say(request: &Request) {
    HUD.with_borrow_mut(|hud| hud.said.push((Instant::now(), request.clone())));
}

/// Draws the messages and what runs, on every frame. `under` finds the game's component it lives under, only when
/// there's something to draw: none hides it, as for a menu.
pub fn tick(
    look: &Look,
    running: &[(&'static str, Left)],
    under: impl FnOnce() -> Result<Option<Obj>, String>,
) -> Result<(), String> {
    draw(look, notice::lines(running), under)
}

/// The same with some of the lines, for a game that has a place of its own for the others.
pub fn draw(look: &Look, lines: Vec<Line>, under: impl FnOnce() -> Result<Option<Obj>, String>) -> Result<(), String> {
    let drawn =
        |hud: &Hud| !hud.said.is_empty() || !hud.messages.is_empty() || !hud.rows.is_empty() || hud.counter.is_some();
    if lines.is_empty() && !HUD.with_borrow(drawn) {
        return Ok(());
    }
    let under = under()?;
    HUD.with_borrow_mut(|hud| match under {
        Some(under) => hud.draw(look, under, lines),
        None => hud.hide(),
    })
}

/// The font of one of the game's own texts (a TMP_Text), null while there's none.
pub fn font_of(text: Obj) -> Result<Obj, String> {
    if !unity::alive(text) {
        return Ok(null_mut());
    }
    method!("TMPro", "TMP_Text", "get_font", 0)?.call(text, &mut [])
}

/// What just happened, with what a font has of the viewer's name and gift.
pub fn what(font: Obj, request: &Request) -> Result<String, String> {
    let drawn = |text: &Option<String>| text.as_deref().map_or(Ok(None), |text| drawable(font, text));
    Ok(notice::what(&Request { who: drawn(&request.who)?, cause: drawn(&request.cause)?, ..request.clone() }))
}

/// What a font has of a text: the rest, emoji above all, would show as empty squares. None when nothing's left.
fn drawable(font: Obj, text: &str) -> Result<Option<String>, String> {
    let mut drawn = String::new();
    for c in text.chars() {
        // They take a C# char, which holds no emoji
        let Ok(mut unit) = u16::try_from(u32::from(c)) else { continue };
        // Windows has the letters that one of Unity's own fonts hasn't
        let has = c == ' '
            || !textmesh(font)
            || unbox_bool(
                method!("TMPro", "TMP_FontAsset", "HasCharacter", 3)?
                    .call(font, &mut [arg(&mut unit), arg(&mut true), arg(&mut true)])?,
            )?;
        if has {
            drawn.push(c);
        }
    }
    let drawn = drawn.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok((!drawn.is_empty()).then_some(drawn))
}

/// Whether a font, or a text, is TextMeshPro's and not Unity's own.
fn textmesh(piece: Obj) -> bool {
    matches!(Class::of(piece).name().as_str(), "TMP_FontAsset" | "TextMeshProUGUI")
}

impl Hud {
    fn hide(&mut self) -> Result<(), String> {
        self.said.drain(..self.said.len().saturating_sub(MESSAGES));
        match &mut self.canvas {
            Some(canvas) if canvas.shown && unity::alive(canvas.object.get()) => {
                canvas.shown = false;
                unity::set_active(canvas.object.get(), false)
            }
            _ => Ok(()),
        }
    }

    fn draw(&mut self, look: &Look, under: Obj, lines: Vec<Line>) -> Result<(), String> {
        let there = |canvas: &Canvas| canvas.under == under as usize && unity::alive(canvas.object.get());
        if !self.canvas.as_ref().is_some_and(there) {
            self.forget()?;
            // None while the game's font isn't there yet
            self.canvas = Canvas::new(look, under)?;
        }
        let Some(canvas) = &mut self.canvas else { return Ok(()) };
        if !canvas.shown {
            canvas.shown = true;
            unity::set_active(canvas.object.get(), true)?;
        }
        for (came, request) in std::mem::take(&mut self.said) {
            if came.elapsed() > MISSED {
                continue;
            }
            let (text, now) = (what(canvas.font.get(), &request)?, Instant::now());
            match self.messages.first_mut() {
                // A gift's streak says the same each time
                Some(last) if last.text == text => last.goes = now + STAYS,
                _ => self.messages.insert(0, Message::new(look, canvas, text, now)?),
            }
        }
        let (counter, mut lines): (Vec<_>, Vec<_>) = lines.into_iter().partition(|line| line.action == COUNTER);
        lines.truncate(LINES);
        draw_counter(look, canvas, &mut self.counter, counter.first())?;
        draw_messages(look, &mut self.messages)?;
        draw_rows(look, canvas, &mut self.rows, &lines)
    }

    /// Lets go of a canvas that's gone, or that was under something else.
    fn forget(&mut self) -> Result<(), String> {
        for message in self.messages.drain(..) {
            [message.solid, message.paper].into_iter().for_each(Pin::free);
        }
        for row in self.rows.drain(..) {
            [row.label, row.ring, row.paper].into_iter().for_each(Pin::free);
        }
        if let Some(counter) = self.counter.take() {
            [counter.label, counter.paper].into_iter().for_each(Pin::free);
        }
        let Some(canvas) = self.canvas.take() else { return Ok(()) };
        let object = canvas.object.get();
        [canvas.font, canvas.paper, canvas.ring, canvas.object].into_iter().for_each(Pin::free);
        destroy(object)
    }
}

fn destroy(object: Obj) -> Result<(), String> {
    if unity::alive(object) {
        method!("UnityEngine", "Object", "Destroy", 1)?.call(null_mut(), &mut [object])?;
    }
    Ok(())
}

// The pictures' pixels for each of the canvas' own, and how many of those Unity takes for one unit
const SHARP: f32 = 2.0;
const UNIT: f32 = 100.0;

impl Canvas {
    fn new(look: &Look, under: Obj) -> Result<Option<Canvas>, String> {
        let font = (look.font)()?;
        if !unity::alive(font) {
            return Ok(None);
        }
        let canvas = make(unity::transform(under)?, class!("UnityEngine", "Canvas")?)?;
        over_the_screen(canvas)?;
        // What TextMeshPro's letters are drawn with: TexCoord1, Normal and Tangent
        method!("UnityEngine", "Canvas", "set_additionalShaderChannels", 1)?.call(canvas, &mut [arg(&mut 25i32)])?;
        let object = unity::game_object(canvas)?;
        let scaler = add(object, class!("UnityEngine.UI", "CanvasScaler")?)?;
        // ScaleWithScreenSize, by the screen's height
        let (mut by_screen, mut screen, mut by_height) = (1i32, [1920f32, 1080.0], 1f32);
        method!("UnityEngine.UI", "CanvasScaler", "set_uiScaleMode", 1)?.call(scaler, &mut [arg(&mut by_screen)])?;
        method!("UnityEngine.UI", "CanvasScaler", "set_referenceResolution", 1)?
            .call(scaler, &mut [arg(&mut screen)])?;
        method!("UnityEngine.UI", "CanvasScaler", "set_matchWidthOrHeight", 1)?
            .call(scaler, &mut [arg(&mut by_height)])?;

        let (round, line) = (look.corner * SHARP, look.line * SHARP);
        let edge = if line > 0.0 { look.edge } else { look.paper };
        let paper = picture(round, round, |out| look.paper.to(edge, share(out - (round - line))))?;
        let round = RING / 2.0 * SHARP;
        let ring = picture(round, 0.0, |out| Color::rgba(0xFFFFFF, share(out - round * 0.6)))?;
        Ok(Some(Canvas {
            object: Pin::new(object),
            under: under as usize,
            shown: true,
            font: Pin::new(font),
            paper: Pin::new(paper),
            ring: Pin::new(ring),
        }))
    }
}

/// Has a new canvas drawn over the whole screen (ScreenSpaceOverlay), and not as a thing in the world.
fn over_the_screen(canvas: Obj) -> Result<(), String> {
    const OVERLAY: i32 = 0;
    match method!("UnityEngine", "Canvas", "set_renderMode", 1) {
        Ok(set) => set.call(canvas, &mut [arg(&mut { OVERLAY })]).map(|_| ()),
        // Shred a Billion's build left it out. The engine's own takes its own object
        Err(missing) => {
            let set = engine_call("UnityEngine.Canvas::set_renderMode_Injected").ok_or(missing)?;
            let engines = field!("UnityEngine", "Object", "m_CachedPtr")?.get::<*mut c_void>(canvas);
            unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, i32)>(set)(engines, OVERLAY) };
            Ok(())
        }
    }
}

/// How much of a pixel is past a line its middle is so far past.
fn share(past: f32) -> f32 {
    (past + 0.5).clamp(0.0, 1.0)
}

/// How far a pixel is from the middle of a round picture so many across, whose two pixels in the middle only stretch.
fn out(across: i32, x: i32, y: i32) -> f32 {
    let away = |at: i32| ((at as f32 - (across - 1) as f32 / 2.0).abs() - 1.0).max(0.0);
    away(x).hypot(away(y))
}

/// A round picture (a Sprite), each pixel colored by how far it is from the middle. So much of its sides stays as it
/// is when the rest is stretched.
fn picture(round: f32, sides: f32, color: impl Fn(f32) -> Color) -> Result<Obj, String> {
    let mut across = round.ceil() as i32 * 2 + 2;
    let texture = class!("UnityEngine", "Texture2D")?.new_object();
    let (mut rgba32, mut smaller_ones) = (4i32, false);
    method!("UnityEngine", "Texture2D", ".ctor", 4, "Int32", "Int32", "TextureFormat", "Boolean")?
        .call(texture, &mut [arg(&mut { across }), arg(&mut across), arg(&mut rgba32), arg(&mut smaller_ones)])?;
    let set = method!("UnityEngine", "Texture2D", "SetPixel", 3, "Int32", "Int32", "Color")?;
    for (mut x, mut y) in (0..across).flat_map(|y| (0..across).map(move |x| (x, y))) {
        let out = out(across, x, y);
        let mut color = color(out);
        color.0[3] *= share(round - out);
        set.call(texture, &mut [arg(&mut x), arg(&mut y), arg(&mut color)])?;
    }
    method!("UnityEngine", "Texture2D", "Apply", 0)?.call(texture, &mut [])?;
    let (mut all, mut middle) = ([0.0, 0.0, across as f32, across as f32], [0.5f32, 0.5]);
    let (mut unit, mut extrude, mut full_rect) = (UNIT * SHARP, 0u32, 0i32);
    method!("UnityEngine", "Sprite", "Create", 7)?.call(
        null_mut(),
        &mut [
            texture,
            arg(&mut all),
            arg(&mut middle),
            arg(&mut unit),
            arg(&mut extrude),
            arg(&mut full_rect),
            arg(&mut [sides.ceil(); 4]),
        ],
    )
}

fn add(object: Obj, class: Class) -> Result<Obj, String> {
    let made = method!("UnityEngine", "GameObject", "AddComponent", 1, "System.Type")?
        .call(object, &mut [class.type_object()])?;
    if unity::alive(made) {
        Ok(made)
    } else {
        Err(format!("The game made no {}", class.name()))
    }
}

/// A new object under another, with a component: the component.
fn make(under: Obj, class: Class) -> Result<Obj, String> {
    let object = class!("UnityEngine", "GameObject")?.new_object();
    method!("UnityEngine", "GameObject", ".ctor", 1, "String")?.call(object, &mut [string("Tokio")])?;
    let made = add(object, class)?;
    method!("UnityEngine", "Transform", "SetParent", 2, "Transform", "Boolean")?
        .call(unity::transform(made)?, &mut [under, arg(&mut false)])?;
    Ok(made)
}

const LEFT: [f32; 2] = [0.0, 0.5];
const RIGHT: [f32; 2] = [1.0, 0.5];
const TOP: [f32; 2] = [0.5, 1.0];

/// Puts something so far from a side of what it's under, by the same side of its own.
fn put(piece: Obj, mut side: [f32; 2], mut at: [f32; 2], mut size: [f32; 2]) -> Result<(), String> {
    let rect = unity::transform(piece)?;
    method!("UnityEngine", "RectTransform", "set_anchorMin", 1)?.call(rect, &mut [arg(&mut side)])?;
    method!("UnityEngine", "RectTransform", "set_anchorMax", 1)?.call(rect, &mut [arg(&mut side)])?;
    method!("UnityEngine", "RectTransform", "set_pivot", 1)?.call(rect, &mut [arg(&mut side)])?;
    method!("UnityEngine", "RectTransform", "set_anchoredPosition", 1)?.call(rect, &mut [arg(&mut at)])?;
    method!("UnityEngine", "RectTransform", "set_sizeDelta", 1)?.call(rect, &mut [arg(&mut size)])?;
    Ok(())
}

// Image.Type
const SIMPLE: i32 = 0;
const SLICED: i32 = 1;
const FILLED: i32 = 3;

fn image(under: Obj, picture: &Pin, mut kind: i32, mut color: Color) -> Result<Obj, String> {
    let image = make(under, class!("UnityEngine.UI", "Image")?)?;
    method!("UnityEngine.UI", "Image", "set_sprite", 1)?.call(image, &mut [picture.get()])?;
    method!("UnityEngine.UI", "Image", "set_type", 1)?.call(image, &mut [arg(&mut kind)])?;
    method!("UnityEngine.UI", "Graphic", "set_color", 1)?.call(image, &mut [arg(&mut color)])?;
    Ok(image)
}

fn paper(canvas: &Canvas) -> Result<Obj, String> {
    let on = method!("UnityEngine", "GameObject", "get_transform", 0)?.call(canvas.object.get(), &mut [])?;
    image(on, &canvas.paper, SLICED, Color::rgb(0xFFFFFF))
}

/// A text in the game's font, on a paper, so many times as big as the others. `tags` when it's ours to color.
fn label(look: &Look, canvas: &Canvas, paper: Obj, big: f32, mut tags: bool) -> Result<Obj, String> {
    let (on, font, mut ink) = (unity::transform(paper)?, canvas.font.get(), look.ink);
    if textmesh(font) {
        let label = make(on, class!("TMPro", "TextMeshProUGUI")?)?;
        // CaplineLeft, by the capitals' height whatever it says, and NoWrap
        let (mut size, mut side, mut wrap) = (look.letters * big, 8193i32, 0i32);
        method!("TMPro", "TMP_Text", "set_font", 1)?.call(label, &mut [font])?;
        method!("TMPro", "TMP_Text", "set_fontSize", 1)?.call(label, &mut [arg(&mut size)])?;
        method!("TMPro", "TMP_Text", "set_alignment", 1)?.call(label, &mut [arg(&mut side)])?;
        method!("TMPro", "TMP_Text", "set_textWrappingMode", 1)?.call(label, &mut [arg(&mut wrap)])?;
        method!("TMPro", "TMP_Text", "set_richText", 1)?.call(label, &mut [arg(&mut tags)])?;
        method!("TMPro", "TMP_Text", "set_color", 1)?.call(label, &mut [arg(&mut ink)])?;
        return Ok(label);
    }
    let label = make(on, class!("UnityEngine.UI", "Text")?)?;
    // MiddleLeft, and Overflow both ways
    let (mut size, mut side, mut over) = ((look.letters * big) as i32, 3i32, 1i32);
    method!("UnityEngine.UI", "Text", "set_font", 1)?.call(label, &mut [font])?;
    method!("UnityEngine.UI", "Text", "set_fontSize", 1)?.call(label, &mut [arg(&mut size)])?;
    method!("UnityEngine.UI", "Text", "set_alignment", 1)?.call(label, &mut [arg(&mut side)])?;
    method!("UnityEngine.UI", "Text", "set_horizontalOverflow", 1)?.call(label, &mut [arg(&mut { over })])?;
    method!("UnityEngine.UI", "Text", "set_verticalOverflow", 1)?.call(label, &mut [arg(&mut over)])?;
    method!("UnityEngine.UI", "Text", "set_supportRichText", 1)?.call(label, &mut [arg(&mut tags)])?;
    method!("UnityEngine.UI", "Graphic", "set_color", 1)?.call(label, &mut [arg(&mut ink)])?;
    Ok(label)
}

/// Has a label say something else: how wide that is.
fn write(label: Obj, text: &str) -> Result<f32, String> {
    let (set, wide) = if textmesh(label) {
        (method!("TMPro", "TMP_Text", "set_text", 1)?, method!("TMPro", "TMP_Text", "get_preferredWidth", 0)?)
    } else {
        (method!("UnityEngine.UI", "Text", "set_text", 1)?, method!("UnityEngine.UI", "Text", "get_preferredWidth", 0)?)
    };
    set.call(label, &mut [string(text)])?;
    unbox(wide.call(label, &mut [])?)
}

impl Message {
    fn new(look: &Look, canvas: &Canvas, text: String, now: Instant) -> Result<Message, String> {
        let paper = paper(canvas)?;
        let label = label(look, canvas, paper, 1.0, false)?;
        let wide = write(label, &text)?;
        put(label, LEFT, [SIDE, 0.0], [wide, TALL])?;
        put(paper, TOP, [0.0, 0.0], [wide + 2.0 * SIDE, TALL])?;
        let solid = add(unity::game_object(paper)?, class!("UnityEngine", "CanvasGroup")?)?;
        let (paper, solid) = (Pin::new(paper), Pin::new(solid));
        Ok(Message { text, paper, solid, came: now, goes: now + STAYS, drawn: None })
    }
}

/// How big a message is so long after it came: small at first, then for a moment a little too big.
fn grown(since: Duration) -> f32 {
    let left = 1.0 - (since.as_secs_f32() / COMES.as_secs_f32()).min(1.0);
    1.0 - 0.3 * left * left * (2.7 * left - 1.7)
}

/// "1,873 Balls". Without a line it goes.
fn draw_counter(
    look: &Look,
    canvas: &Canvas,
    counter: &mut Option<Counter>,
    line: Option<&Line>,
) -> Result<(), String> {
    let Some(line) = line else {
        let Some(gone) = counter.take() else { return Ok(()) };
        let object = unity::game_object(gone.paper.get());
        [gone.label, gone.paper].into_iter().for_each(Pin::free);
        return destroy(object?);
    };
    if counter.is_none() {
        let paper = paper(canvas)?;
        let label = label(look, canvas, paper, BIG, true)?;
        let (paper, label) = (Pin::new(paper), Pin::new(label));
        *counter = Some(Counter { amount: String::new(), paper, label, wide: 0.0, long: 0, top: look.top });
    }
    let Some(shown) = counter.as_mut().filter(|shown| shown.amount != line.amount || shown.top != look.top) else {
        return Ok(());
    };
    shown.amount = line.amount.clone();
    let text = format!("<color=#{:06X}FF>{}</color> {}", look.numbers, line.amount, line.name);
    let (wide, long) = (write(shown.label.get(), text.trim_end())?, line.amount.len());
    if wide > shown.wide || long < shown.long || shown.top != look.top {
        (shown.wide, shown.long, shown.top) = (wide, long, look.top);
        let tall = TALL * BIG;
        put(shown.paper.get(), TOP, [0.0, tall + APART - look.top], [wide + 2.0 * SIDE, tall])?;
        put(shown.label.get(), LEFT, [SIDE, 0.0], [wide, tall])?;
    }
    Ok(())
}

fn draw_messages(look: &Look, messages: &mut Vec<Message>) -> Result<(), String> {
    let now = Instant::now();
    for old in messages.iter_mut().skip(MESSAGES) {
        old.goes = old.goes.min(now);
    }
    for i in (0..messages.len()).rev() {
        if now >= messages[i].goes + GOES {
            let gone = messages.remove(i);
            let object = unity::game_object(gone.paper.get());
            [gone.solid, gone.paper].into_iter().for_each(Pin::free);
            destroy(object?)?;
        }
    }
    for (i, message) in messages.iter_mut().enumerate() {
        let going = now.saturating_duration_since(message.goes).as_secs_f32() / GOES.as_secs_f32();
        let (size, solid) = (grown(now.duration_since(message.came)), 1.0 - going);
        let place = look.top + i as f32 * (TALL + APART);
        let was = message.drawn.replace((place, size, solid));
        let rect = unity::transform(message.paper.get())?;
        if was.is_none_or(|was| was.0 != place) {
            let mut at = [0.0, -place];
            method!("UnityEngine", "RectTransform", "set_anchoredPosition", 1)?.call(rect, &mut [arg(&mut at)])?;
        }
        if was.is_none_or(|was| was.1 != size) {
            let mut scale = Vec3::new(size, size, 1.0);
            method!("UnityEngine", "Transform", "set_localScale", 1)?.call(rect, &mut [arg(&mut scale)])?;
        }
        if was.is_none_or(|was| was.2 != solid) {
            method!("UnityEngine", "CanvasGroup", "set_alpha", 1)?
                .call(message.solid.get(), &mut [arg(&mut { solid })])?;
        }
    }
    Ok(())
}

impl Row {
    fn new(look: &Look, canvas: &Canvas, action: &'static str) -> Result<Row, String> {
        let paper = paper(canvas)?;
        let label = label(look, canvas, paper, 1.0, true)?;
        let on = unity::transform(paper)?;
        let track = image(on, &canvas.ring, SIMPLE, look.track)?;
        let ring = image(on, &canvas.ring, FILLED, look.ring)?;
        for piece in [track, ring] {
            put(piece, RIGHT, [-IN, 0.0], [RING, RING])?;
        }
        // Radial360, from the top
        let (mut around, mut top, mut clockwise) = (4i32, 2i32, true);
        method!("UnityEngine.UI", "Image", "set_fillMethod", 1)?.call(ring, &mut [arg(&mut around)])?;
        method!("UnityEngine.UI", "Image", "set_fillOrigin", 1)?.call(ring, &mut [arg(&mut top)])?;
        method!("UnityEngine.UI", "Image", "set_fillClockwise", 1)?.call(ring, &mut [arg(&mut clockwise)])?;
        let (paper, label, ring) = (Pin::new(paper), Pin::new(label), Pin::new(ring));
        Ok(Row { action, paper, label, ring, amount: None, wide: 0.0, long: 0, drawn: None })
    }
}

fn draw_rows(look: &Look, canvas: &Canvas, rows: &mut Vec<Row>, lines: &[Line]) -> Result<(), String> {
    for i in (0..rows.len()).rev() {
        if lines.iter().all(|line| line.action != rows[i].action) {
            let gone = rows.remove(i);
            let object = unity::game_object(gone.paper.get());
            [gone.label, gone.ring, gone.paper].into_iter().for_each(Pin::free);
            destroy(object?)?;
        }
    }
    for (i, line) in lines.iter().enumerate() {
        let at = match rows.iter().position(|row| row.action == line.action) {
            Some(at) => at,
            None => {
                rows.push(Row::new(look, canvas, line.action)?);
                rows.len() - 1
            }
        };
        let row = &mut rows[at];
        let mut moved = row.drawn.replace((i, lines.len())) != Some((i, lines.len()));
        if row.amount.as_ref() != Some(&line.amount) {
            row.amount = Some(line.amount.clone());
            let numbers = match line.amount.as_str() {
                "" => String::new(),
                amount => format!("  <color=#{:06X}FF>{amount}</color>", look.numbers),
            };
            let wide = write(row.label.get(), &format!("{}{numbers}", line.name))?;
            // Some digits are wider than others: narrower only with one less, or its left end would jump about
            let long = line.amount.len();
            if wide > row.wide || long < row.long {
                (row.wide, row.long, moved) = (wide, long, true);
            }
        }
        if moved {
            let up = look.up + ((lines.len() - 1) as f32 / 2.0 - i as f32) * (TALL + APART);
            put(row.paper.get(), RIGHT, [-MARGIN, up], [SIDE + row.wide + BESIDE + RING + IN, TALL])?;
            put(row.label.get(), LEFT, [SIDE, 0.0], [row.wide, TALL])?;
        }
        method!("UnityEngine.UI", "Image", "set_fillAmount", 1)?
            .call(row.ring.get(), &mut [arg(&mut { line.full })])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_unitys_four_numbers() {
        assert_eq!(std::mem::size_of::<Color>(), 16);
        assert_eq!(Color::rgb(0xFF0080), Color([1.0, 0.0, 128.0 / 255.0, 1.0]));
        assert_eq!(Color::rgba(0, 0.0).to(Color::rgb(0xFFFFFF), 0.5), Color([0.5; 4]));
    }

    #[test]
    fn a_papers_line_is_as_thick_as_asked() {
        // 50 pixels round with a line of 6, along the middle of a side: half of one that's cut would be neither
        let line = |y| share(out(102, 50, y) - (50.0 - 6.0));
        assert_eq!([line(0), line(5), line(6), line(50)], [1.0, 1.0, 0.0, 0.0]);
        let covered = |x, y| share(50.0 - out(102, x, y));
        assert_eq!([covered(50, 0), covered(51, 101), covered(0, 0), covered(101, 101)], [1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_message_grows_from_small_past_its_size_and_back_to_it() {
        let at = |millis| grown(Duration::from_millis(millis));
        assert!((at(0) - 0.7).abs() < 1e-6);
        assert!((0..250).any(|millis| at(millis) > 1.0));
        assert_eq!((at(250), at(9_000)), (1.0, 1.0));
    }
}
