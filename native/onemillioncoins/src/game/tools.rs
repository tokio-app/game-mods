//! The game's tools: which ones the player has, as viewers have it.
//!
//! What viewers hand over or take away lasts until the vault is loaded again, or for some seconds. The game saves which
//! tools the player earned, so that's never touched. One method of the game says whether a tool is theirs
//! (`GameProgressManager.OwnsItem`), and its keys, the wheel, its screen and the tools themselves go by it: from the first
//! of these actions on it's ours, which asks viewers first, then the game's own. The game's tool bar has room for four, so
//! the others are drawn after them, the way the game draws those.

use super::{coins, Scene};
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::OnceLock;
use tokio_mod_core::lent::{self, Said, WAYS};
use tokio_mod_core::log::Once;
use tokio_mod_core::notice::Left;
use tokio_mod_core::protocol::{not_now, Done, Reply};
use tokio_mod_core::runtime::{arg, field, method, string, unbox, unbox_bool, Obj};
use tokio_mod_core::unity;

pub const HANDS: i32 = 0;
const POCKET_BANK: i32 = 10;
const GRENADE: i32 = 29;
// How many of LENT the player can earn, which are the ones the game's tool bar has. The others are in its files only
const EARNED: usize = 3;

/// The tools viewers hand over and take away: the game's ToolId of each, and what its actions start with. The ones with
/// a key come first, in the order of the keys, then the rest in the wheel's.
const LENT: [(i32, &str); 16] = [
    (1, "shovel"),
    (2, "magnet"),
    (POCKET_BANK, "pocket_bank"),
    (3, "vacuum"),
    (4, "tiny_magnet"),
    (13, "winch"),
    (16, "singularity"),
    (24, "rake"),
    (26, "railgun"),
    (27, "drillvac"),
    (GRENADE, "grenade"),
    (30, "blunderbuss"),
    (32, "stormfork"),
    (33, "thumper"),
    (35, "prism"),
    (36, "transmitter"),
];

type Each = [Said; LENT.len()];

thread_local! {
    // In one vault (its GameProgressManager), compared only: loaded again, the player has what they earned
    static SAID: RefCell<(usize, Each)> = RefCell::default();
}

// What the game is told of each tool, by its ToolId. It may ask while we change what viewers said, so no RefCell here
const THEIRS: u8 = 0;
const HAS: u8 = 1;
const HASNT: u8 = 2;
static TOLD: [AtomicU8; 64] = [const { AtomicU8::new(THEIRS) }; 64];
// The vault it's told in: another one asks as it loads, before our tick sees it
static VAULT: AtomicUsize = AtomicUsize::new(0);
// The vault where the player has bare hands for now, or 0
static BARE: AtomicUsize = AtomicUsize::new(0);

// Where the game's own OwnsItem and DrawOverdriveShortcut are, once it calls ours
static OWNS: OnceLock<usize> = OnceLock::new();
static BAR: OnceLock<usize> = OnceLock::new();

/// Whether an item is the player's, as viewers have it. Tools are items with the same number.
fn owned(progress: Obj, item: i32) -> bool {
    let told = usize::try_from(item).ok().and_then(|item| TOLD.get(item)).map(|told| told.load(Ordering::Relaxed));
    match told {
        Some(told) if told != THEIRS && VAULT.load(Ordering::Relaxed) == progress as usize => told == HAS,
        _ => OWNS.get().is_some_and(|theirs| unsafe {
            let theirs: unsafe extern "C" fn(Obj, i32) -> u8 = std::mem::transmute(*theirs);
            theirs(progress, item) != 0
        }),
    }
}

/// In place of OwnsItem.
extern "C" fn owns(progress: Obj, item: i32) -> usize {
    let bare = BARE.load(Ordering::Relaxed) == progress as usize && LENT.iter().any(|(tool, _)| *tool == item);
    usize::from(!bare && owned(progress, item))
}

/// Has the game ask us from now on.
fn ask_us() -> Result<(), String> {
    static DONE: OnceLock<Result<(), String>> = OnceLock::new();
    let replace = || {
        let theirs = method!("GoldDigger", "GameProgressManager", "OwnsItem", 1, "ItemId")?;
        _ = OWNS.set(theirs.hook(owns as *const () as usize)?);
        let last = method!("GoldDigger", "GoldDiggerHUD", "DrawOverdriveShortcut", 3)?;
        _ = BAR.set(last.hook(bar as *const () as usize)?);
        Ok(())
    };
    DONE.get_or_init(replace).clone()
}

/// In place of DrawOverdriveShortcut, the last the game draws of its tool bar: that one, then the tools it has no room
/// for. `slots` is how many places are taken, and `y` how far down they are.
unsafe extern "C" fn bar(hud: Obj, dock: *mut [f32; 4], y: f32, slots: i32) {
    let bag = (*dock)[0];
    if let Some(theirs) = BAR.get() {
        let theirs: unsafe extern "C" fn(Obj, *mut [f32; 4], f32, i32) = std::mem::transmute(*theirs);
        theirs(hud, dock, y, slots);
    }
    static FAILED: Once = Once::new();
    match catch_unwind(AssertUnwindSafe(|| draw_others(hud, bag, y, slots as usize))) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => FAILED.log(&format!("The tool bar: {e}")),
        Err(_) => FAILED.log("The tool bar panicked."),
    }
}

// The game's places: how far from the left they start, how wide and high each is, and how far the last stays from the bag
const FROM: f32 = 24.0;
const WIDE: f32 = 52.0;
const HIGH: f32 = 36.0;
const APART: f32 = 12.0;
// From one row to the one over it, and the room the game's hint for a controller takes there
const ROW: f32 = 40.0;
const HINT: f32 = 32.0;

/// Where a place of the tool bar is: the first ones in the game's row, up to the bag, and the rest over it.
fn place(at: usize, bag: f32, y: f32, hint: bool) -> [f32; 4] {
    let across = (((bag - APART - FROM) / WIDE) as usize).max(1);
    let (row, column) = ((at / across) as f32, (at % across) as f32);
    let up = row * ROW + if hint && row > 0.0 { HINT } else { 0.0 };
    [FROM + column * WIDE, y - up, WIDE, HIGH]
}

/// Draws the tools the game's bar has no room for, as it draws its own.
fn draw_others(hud: Obj, bag: f32, y: f32, taken: usize) -> Result<(), String> {
    let progress: Obj = field!("GoldDigger", "GoldDiggerHUD", "_progress")?.get(hud);
    let others = &LENT[EARNED..];
    let has = |tool: &i32| owns(progress, *tool) != 0;
    if !unity::alive(progress) || !others.iter().any(|(tool, _)| has(tool)) {
        return Ok(());
    }
    // Unity asks for its screen several times a frame, and draws it once
    let event = method!("UnityEngine", "Event", "get_current", 0)?.call(null_mut(), &mut [])?;
    let kind: i32 = unbox(method!("UnityEngine", "Event", "get_type", 0)?.call(event, &mut [])?)?;
    const REPAINT: i32 = 7;
    if kind != REPAINT {
        return Ok(());
    }
    let hint = method!("GoldDigger", "GameInput", "get_UsesController", 0)?.call(null_mut(), &mut [])?;
    let hint = unbox_bool(hint)?;
    let overdrive = method!("GoldDigger", "GameProgressManager", "get_ChuteOverdriveUnlocked", 0)?;
    let taken = taken + usize::from(unbox_bool(overdrive.call(progress, &mut [])?)?);
    let hand: i32 = field!("GoldDigger", "GameProgressManager", "<EquippedTool>k__BackingField")?.get(progress);
    let theme = method!("GoldDigger", "VaultUI", "get_Theme", 0)?.call(null_mut(), &mut [])?;
    let plate = method!("GoldDigger", "VaultTheme", "HudPlate", 2)?;
    let icon = method!("GoldDigger", "GoldDiggerHUD", "DrawItemIcon", 2)?;
    let set_color = method!("UnityEngine", "GUI", "set_color", 1)?;
    let mut color: [f32; 4] = unbox(method!("UnityEngine", "GUI", "get_color", 0)?.call(null_mut(), &mut [])?)?;
    for (i, (tool, _)) in others.iter().filter(|(tool, _)| has(tool)).enumerate() {
        let (mut at, mut tool, mut held) = (place(taken + i, bag, y, hint), *tool, *tool == hand);
        plate.call(theme, &mut [arg(&mut at), arg(&mut held)])?;
        let mut faded = [color[0], color[1], color[2], color[3] * if held { 1.0 } else { 0.72 }];
        set_color.call(null_mut(), &mut [arg(&mut faded)])?;
        // The game's fifth and sixth keys are these two's
        let key = [(3, "5"), (4, "6")].into_iter().find(|(with, _)| *with == tool).filter(|_| !hint);
        let mut middle = [at[0] + if key.is_some() { 5.0 } else { 13.5 }, at[1] + 5.0, 25.0, 25.0];
        icon.call(hud, &mut [arg(&mut middle), arg(&mut tool)])?;
        if let Some((_, key)) = key {
            method!("GoldDigger", "GoldDiggerHUD", "DrawShortcutGlyph", 2)?
                .call(null_mut(), &mut [arg(&mut at), string(key)])?;
        }
        set_color.call(null_mut(), &mut [arg(&mut color)])?;
    }
    Ok(())
}

/// Every tool's four actions.
fn all() -> &'static [(String, bool)] {
    static IDS: OnceLock<Vec<(String, bool)>> = OnceLock::new();
    IDS.get_or_init(|| lent::actions(LENT.map(|(_, name)| name)))
}

/// Whether viewers can send one of `all`: a tool the player can't earn is only lent.
fn offered(at: usize) -> bool {
    let (_, on, timed) = WAYS[at % WAYS.len()];
    at / WAYS.len() < EARNED || (on && timed)
}

/// The actions that hand a tool over or take it away, and whether each takes an amount: its seconds.
pub fn actions() -> impl Iterator<Item = (&'static str, bool)> {
    all().iter().enumerate().filter(|(at, _)| offered(*at)).map(|(_, (id, timed))| (id.as_str(), *timed))
}

/// Which of `all` an action is.
fn find(id: &str) -> Option<usize> {
    all().iter().position(|(action, _)| action == id).filter(|at| offered(*at))
}

/// Whether an action hands a tool over, which helps.
pub fn gives(id: &str) -> bool {
    find(id).is_some_and(|at| WAYS[at % WAYS.len()].1)
}

fn said(scene: &Scene) -> Each {
    SAID.with_borrow_mut(|said| {
        if said.0 != scene.progress as usize {
            *said = (scene.progress as usize, Each::default());
        }
        said.1
    })
}

/// Runs one of `actions`. False when the id is none of them.
pub fn start(scene: &Scene, id: &str, seconds: i32) -> Result<bool, Reply> {
    let Some(at) = find(id) else { return Ok(false) };
    let ((tool, _), (_, on, timed)) = (LENT[at / WAYS.len()], WAYS[at % WAYS.len()]);
    ask_us()?;
    let mut each = said(scene);
    let one = &mut each[at / WAYS.len()];
    if !one.changes(owned(scene.progress, tool), on, timed) {
        return Err(not_now(if on { "The player has it already." } else { "The player doesn't have it." }));
    }
    one.say(on, timed.then_some((f64::from(unity::time()?), f64::from(seconds))));
    settle(scene, each)?;
    // Not a pocket bank that already stands somewhere
    if on && has(scene, tool)? {
        select(scene, tool)?;
    }
    Ok(true)
}

/// The tools lent or taken for now, by their action, and the seconds each has left.
pub fn running(now: f64) -> Vec<(&'static str, Left)> {
    SAID.with_borrow(|(_, each)| {
        let lent = each.iter().enumerate().filter_map(|(at, said)| {
            let (way, left) = said.left(now)?;
            Some((all()[at * WAYS.len() + way].0.as_str(), Left::Seconds(left)))
        });
        lent.collect()
    })
}

/// On every frame: ends what viewers said for now, and everything with the vault it was said in.
pub fn tick() -> Result<(), String> {
    if SAID.with_borrow(|(_, each)| each.iter().all(|said| said.has().is_none())) {
        return Ok(());
    }
    let Some(scene) = Scene::find()? else {
        SAID.take();
        TOLD.iter().for_each(|told| told.store(THEIRS, Ordering::Relaxed));
        return Ok(());
    };
    let (now, mut each) = (f64::from(unity::time()?), said(&scene));
    let over = each.iter_mut().fold(false, |over, said| said.over(now) | over);
    if over || each.iter().all(|said| said.has().is_none()) {
        settle(&scene, each)?;
    }
    Ok(())
}

/// Tells the game what viewers said, and has the player let go of a tool they no longer have.
fn settle(scene: &Scene, each: Each) -> Result<(), String> {
    SAID.with_borrow_mut(|said| said.1 = each);
    VAULT.store(scene.progress as usize, Ordering::Relaxed);
    for ((tool, _), said) in LENT.iter().zip(&each) {
        let told = said.has().map_or(THEIRS, |has| if has { HAS } else { HASNT });
        TOLD[*tool as usize].store(told, Ordering::Relaxed);
    }
    // What a tool left in the vault would go on without it
    if !owned(scene.progress, GRENADE) {
        coins::burst(scene)?;
    }
    let stands = method!("GoldDigger", "GameProgressManager", "get_StationDeployed", 0)?;
    if !owned(scene.progress, POCKET_BANK) && unbox_bool(stands.call(scene.progress, &mut [])?)? {
        method!("GoldDigger", "GameProgressManager", "PackPocketBank", 0)?.call(scene.progress, &mut [])?;
    }
    let hand = tool(scene)?;
    if hand != HANDS && !has(scene, hand)? {
        select(scene, HANDS)?;
    }
    Ok(())
}

/// Puts every tool but the hands away, in this vault, until it's called with none.
pub fn bare(scene: Option<&Scene>) {
    let vault = scene.filter(|_| ask_us().is_ok()).map_or(0, |scene| scene.progress as usize);
    BARE.store(vault, Ordering::Relaxed);
}

/// The one in the player's hands.
pub fn tool(scene: &Scene) -> Result<i32, String> {
    Ok(field!("GoldDigger", "GameProgressManager", "<EquippedTool>k__BackingField")?.get(scene.progress))
}

fn has(scene: &Scene, mut tool: i32) -> Result<bool, String> {
    let unlocked = method!("GoldDigger", "ToolController", "IsUnlocked", 1)?;
    unbox_bool(unlocked.call(scene.tools, &mut [arg(&mut tool)])?)
}

pub fn select(scene: &Scene, mut tool: i32) -> Result<(), String> {
    method!("GoldDigger", "ToolController", "Select", 1, "ToolId")?.call(scene.tools, &mut [arg(&mut tool)])?;
    Ok(())
}

/// The tools the player could take in hand instead of this one: `not_now` when there are none yet.
pub fn others(scene: &Scene) -> Result<Vec<i32>, Reply> {
    let hand = tool(scene)?;
    let mut others = Vec::new();
    for tool in LENT.iter().map(|(tool, _)| *tool).chain([HANDS]) {
        if tool != hand && has(scene, tool)? {
            others.push(tool);
        }
    }
    if others.is_empty() {
        return Err(not_now("The player has no other tool yet."));
    }
    Ok(others)
}

pub fn random_tool(scene: &Scene) -> Done {
    Ok(select(scene, unity::pick(&others(scene)?))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hands_a_tool_over_helps() {
        assert!(gives("shovel_on") && gives("railgun_lend"));
        assert!(!gives("shovel_off") && !gives("magnet_take") && !gives("coins"));
    }

    #[test]
    fn a_tool_the_player_cant_earn_is_only_lent() {
        assert_eq!(actions().count(), 3 * 4 + 13);
        assert!(actions().any(|action| action == ("pocket_bank_off", false)));
        assert!(actions().any(|action| action == ("railgun_lend", true)));
        assert_eq!((find("railgun_on"), find("railgun_take")), (None, None));
    }

    #[test]
    fn tools_that_dont_fit_beside_the_bag_go_over_the_others() {
        // The bag on a 16:10 screen, then on a 16:9 one
        assert_eq!(place(7, 494.0, 700.0, false), [388.0, 700.0, 52.0, 36.0]);
        assert_eq!(place(8, 494.0, 700.0, false), [24.0, 660.0, 52.0, 36.0]);
        assert_eq!(place(9, 565.0, 700.0, false), [492.0, 700.0, 52.0, 36.0]);
        assert_eq!(place(16, 565.0, 700.0, false), [336.0, 660.0, 52.0, 36.0]);
        // Over the game's hint for a controller
        assert_eq!(place(17, 494.0, 700.0, true), [76.0, 588.0, 52.0, 36.0]);
        assert_eq!(place(3, 494.0, 700.0, true)[1], 700.0);
    }
}
