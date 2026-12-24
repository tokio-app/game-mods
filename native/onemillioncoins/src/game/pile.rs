//! Coins out of the vault's pile and back into it. The game only takes them out, and rebuilds the
//! whole pile when it loads a save: putting some back goes through that.
//!
//! The pile is a grid of columns, each cut by the vault's floors into layers. The game refuses to load
//! a save whose pile and books don't add up to the million, so whoever moves coins here changes the
//! books in the same frame, whatever fails after.

use super::Scene;
use std::ffi::c_void;
use tokio_mod_core::runtime::{arg, array_items, array_len, field, method, unbox, Class, Method, Obj};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

// How far the player's look reaches, and how far above or below it a coin may be
const LOOK: f32 = 8.0;
// Short of what they look at, so the ground under a ceiling is this floor's and not the one over it
const SHORT: f32 = 0.3;
const LEVEL: f32 = 4.0;
const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
const DROP: f32 = 60.0;

/// Where the player looks, or a few metres ahead when nothing is there.
fn look(scene: &Scene) -> Result<Vec3, String> {
    let eye = unity::transform(scene.camera)?;
    let (from, ahead) = (unity::position(eye)?, unity::forward(eye)?);
    let hit = unity::raycast_solid(from, ahead, LOOK)?;
    Ok(hit.map_or(from.add(ahead.flat().scale(LOOK / 2.0)), |hit| hit.sub(ahead.scale(SHORT))))
}

/// The ground where the player looks.
pub fn landing(scene: &Scene) -> Result<Vec3, String> {
    let at = look(scene)?;
    Ok(unity::raycast_solid(at, DOWN, DROP)?.unwrap_or(at))
}

/// Where a coin of the pile was (GranularCoinPose).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pose {
    id: i32,
    pub position: Vec3,
    pub rotation: Quat,
}

/// Coins taken out of the pile: how many, where a few of them were, and what went wrong on the way.
/// They're out whatever went wrong, so they go into the books first.
pub struct Taken {
    pub coins: i32,
    pub from: Vec<Pose>,
    pub done: Result<(), String>,
}

/// Takes coins as the wall chutes do, nearest first to where the player looks: this floor's, then any.
pub fn take(scene: &Scene, coins: i32) -> Taken {
    let mut taken = Taken { coins: 0, from: Vec::new(), done: Ok(()) };
    taken.done = take_into(scene, coins, &mut taken.coins, &mut taken.from);
    taken
}

fn take_into(scene: &Scene, coins: i32, got: &mut i32, from: &mut Vec<Pose>) -> Result<(), String> {
    let at = look(scene)?;
    let pile = scene.pile()?;
    let feedback: Obj = field!("GoldDigger", "ToolController", "_granularFeedback")?.get(scene.tools);
    let extract = method!("GoldDigger", "CoinFieldManager", "ExtractWallCoins", 5)?;
    for (low, high) in [(at.y - LEVEL, at.y + LEVEL), (f32::NEG_INFINITY, f32::INFINITY)] {
        if *got < coins {
            let (mut at, mut low, mut high, mut most) = (at, low, high, coins - *got);
            *got += unbox::<i32>(
                extract.call(pile, &mut [arg(&mut at), arg(&mut low), arg(&mut high), arg(&mut most), feedback])?,
            )?;
            from.extend(list_structs::<Pose>(feedback)?);
        }
    }
    Ok(())
}

/// The items of a managed List of structs, copied.
fn list_structs<T: Copy>(list: Obj) -> Result<Vec<T>, String> {
    let class = Class::of(list);
    let items: Obj = class.field("_items")?.get(list);
    let size = (class.field("_size")?.get::<i32>(list) as usize).min(array_len(items));
    Ok(unsafe { std::slice::from_raw_parts(array_items::<T>(items), size) }.to_vec())
}

/// Unity's NativeArray: memory of its own, which the pile keeps for as long as the vault is there.
#[repr(C)]
#[derive(Clone, Copy)]
struct Native {
    items: *mut c_void,
    length: i32,
    allocator: i32,
}

impl Native {
    fn slice<T>(&self) -> &[T] {
        unsafe { std::slice::from_raw_parts(self.items as *const T, self.length as usize) }
    }
}

/// How the pile lays its columns out: rows a step apart, every other one half a step aside.
struct Grid {
    size: usize,
    pitch: f32,
    row: f32,
    width: f32,
    depth: f32,
    /// A coin's height.
    rise: f32,
}

impl Grid {
    fn middle(&self, column: usize) -> (f32, f32) {
        let (x, row) = (column % self.size, column / self.size);
        let aside = if row % 2 == 1 { 0.5 } else { 0.0 };
        let x = (x as f32 + 0.5 + aside) * self.pitch - self.width / 2.0;
        (x, (row as f32 + 0.5) * self.row - self.depth / 2.0)
    }

    /// The columns that touch one, six in the middle of the pile.
    fn beside(&self, column: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, row) = ((column % self.size) as i32, (column / self.size) as i32);
        // In the rows before and after, the two that its half step aside puts next to it
        let near = if row % 2 == 1 { x } else { x - 1 };
        [(x - 1, row), (x + 1, row), (near, row - 1), (near + 1, row - 1), (near, row + 1), (near + 1, row + 1)]
            .into_iter()
            .filter(|(x, row)| (0..self.size as i32).contains(x) && (0..self.size as i32).contains(row))
            .map(|(x, row)| x as usize + row as usize * self.size)
    }
}

/// The pile's layers, side by side: each one's column, floor, ceiling, coins now and coins at first.
struct Layers<'a> {
    columns: &'a [i32],
    bases: &'a [f32],
    ceilings: &'a [f32],
    coins: &'a [i32],
    first: &'a [i32],
}

// How many coins land on each other at a time: about a metre
const HEAP: i32 = 8;
// A return this small makes a heap to see, even where the pile is whole. A bigger one only fills what was
// dug out
pub const SMALL: i32 = 1_000;
// Coins don't land this near the player, and leave them so much room under their ceiling
const PLAYER_CLEAR: f32 = 1.5;
const HEADROOM: f32 = 2.2;
// Metres across for each one up on the pile's own slope, 32 degrees
const SLOPE: f32 = 1.6;
// Coins this far over the feet are more than a slope to walk up
const BURIED: f32 = 0.4;
// How high the player jumps, a little under the game's 1.65, and what they need over their feet: they're
// 1.8 tall
const JUMP: f32 = 1.5;
const HEIGHT: f32 = 1.9;
// The lowest way out. Under their height, since the pile only knows whole coins and no slopes: they walk
// through places that look lower than they are
const LOWEST: f32 = 1.6;
// How far up a ceiling matters to them
const OVERHEAD: f32 = 6.0;
// And standing this far over the coins, they aren't on them
const OFF: f32 = 1.0;

fn apart((x, z): (f32, f32), p: Vec3) -> f32 {
    ((x - p.x) * (x - p.x) + (z - p.z) * (z - p.z)).sqrt()
}

/// Finds the first thing over a layer's coins, up to a height: how high it is, or infinity.
type CeilingOver<'a> = &'a dyn Fn(usize, f32) -> Result<f32, String>;

/// What the coins coming back do to the player.
#[derive(Debug, PartialEq)]
pub enum Tide {
    /// Nothing, or no more than they can walk or jump over.
    Low,
    /// They rose this far over the player's feet.
    Over(f32),
    /// They trap the player: under a ceiling with no room left to stand, or with no way out.
    Shut,
}

impl Layers<'_> {
    fn top(&self, layer: usize, rise: f32) -> f32 {
        self.bases[layer] + self.coins[layer] as f32 * rise
    }

    /// How many more coins a layer takes, up to `over` more than it had at first. One that had none at
    /// first never gets any: it's over the roof or inside a wall, where nobody could dig them up again.
    fn room(&self, layer: usize, rise: f32, feet: f32, over: i32) -> i32 {
        if self.first[layer] == 0 {
            return 0;
        }
        let (base, mut ceiling) = (self.bases[layer], self.ceilings[layer]);
        if (base..ceiling).contains(&feet) {
            ceiling -= HEADROOM;
        }
        let height = (ceiling - base).max(0.0);
        let most = if height.is_finite() { (height / rise + 0.0001).floor() as i32 } else { i32::MAX };
        (most.min(self.first[layer] + over) - self.coins[layer]).max(0)
    }

    /// The layer a point is in: over its floor, under its ceiling, in the nearest column that has one.
    fn around(&self, grid: &Grid, at: Vec3) -> Option<usize> {
        let away = |layer: usize| apart(grid.middle(self.columns[layer] as usize), at);
        let holds = |layer: &usize| self.bases[*layer] - 0.1 <= at.y && at.y < self.ceilings[*layer];
        let nearest = (0..self.columns.len()).filter(holds).min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
        (away(nearest) <= grid.pitch).then_some(nearest)
    }

    /// Whether a player can get from a layer to the open: from column to column, never more than a jump
    /// up, and with room for them all the way. In the open, the coins can't get so high that there's no
    /// room to stand on them. The pile knows the galleries, and `ceiling_over` finds what else there is.
    fn way_out(
        &self,
        grid: &Grid,
        from: usize,
        feet: f32,
        overhead: f32,
        ceiling_over: CeilingOver,
    ) -> Result<bool, String> {
        // Where each column's layers start: they come column by column
        let mut starts = vec![self.columns.len(); grid.size * grid.size + 1];
        for (layer, &column) in self.columns.iter().enumerate().rev() {
            starts[column as usize] = layer;
        }
        let mut seen = vec![false; self.columns.len()];
        let mut next = vec![(from, feet.max(self.top(from, grid.rise)), self.ceilings[from].min(feet + overhead))];
        seen[from] = true;
        while let Some((layer, up, ceiling)) = next.pop() {
            if ceiling.is_infinite() {
                return Ok(true);
            }
            let beside = grid.beside(self.columns[layer] as usize);
            for other in beside.flat_map(|column| starts[column]..starts[column + 1]) {
                let (top, mut over) = (self.top(other, grid.rise), self.ceilings[other]);
                let fits = |over: f32| ceiling.min(over) - up.max(top) >= LOWEST;
                if seen[other] || top - up > JUMP || !fits(over) {
                    continue;
                }
                if over.is_infinite() {
                    let highest = self.bases[other] + (self.first[other] + HEAP) as f32 * grid.rise;
                    over = ceiling_over(other, highest.max(top) + HEIGHT)?;
                }
                if fits(over) {
                    seen[other] = true;
                    next.push((other, top, over));
                }
            }
        }
        Ok(false)
    }

    /// What the coins do to a player there, with so much room over their feet. Only a `big` return walls
    /// anyone in: a small heap can be walked over.
    fn tide(
        &self,
        grid: &Grid,
        feet: Vec3,
        overhead: f32,
        big: bool,
        ceiling_over: CeilingOver,
    ) -> Result<Tide, String> {
        let Some(layer) = self.around(grid, feet) else { return Ok(Tide::Low) };
        let over = self.top(layer, grid.rise) - feet.y;
        // Up on something the pile doesn't know: the platform by the machine, the stairs, the lift
        if over < -OFF {
            return Ok(Tide::Low);
        }
        let buried = over > BURIED;
        let no_room = buried && overhead - over < HEIGHT;
        if no_room || (big && !self.way_out(grid, layer, feet.y, overhead, ceiling_over)?) {
            Ok(Tide::Shut)
        } else if buried {
            Ok(Tide::Over(over))
        } else {
            Ok(Tide::Low)
        }
    }
}

/// Where the coins land: how many each layer gets. A heap around `at`, as steep as the pile lies by
/// itself, on that floor before any other, and never on the player. `clear`, each a point and how far
/// around it, is kept clear while there's room elsewhere.
fn heap(layers: &Layers, grid: &Grid, coins: i32, at: Vec3, feet: Vec3, clear: &[(Vec3, f32)]) -> Vec<i32> {
    let mut order: Vec<(bool, f32, usize, bool)> = Vec::new();
    for (layer, &column) in layers.columns.iter().enumerate() {
        let middle = grid.middle(column as usize);
        let theirs = (layers.bases[layer] - 0.1..layers.ceilings[layer]).contains(&feet.y);
        if layers.first[layer] > 0 && !(theirs && apart(middle, feet) < PLAYER_CLEAR) {
            let elsewhere = at.y < layers.bases[layer] - 0.5 || at.y > layers.ceilings[layer];
            let steep = SLOPE * (layers.top(layer, grid.rise) - at.y).max(0.0);
            let kept = clear.iter().any(|(p, around)| apart(middle, *p) < *around);
            order.push((elsewhere, apart(middle, at) + steep, layer, kept));
        }
    }
    order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut given = vec![0; layers.columns.len()];
    let mut left = coins;
    // Where they were dug out, then in the places kept clear too, then over what was there at first
    let small = (HEAP, false);
    let rounds = if coins <= SMALL { [small, (0, true), small] } else { [(0, false), (0, true), small] };
    for (over, everywhere) in rounds {
        loop {
            let before = left;
            for &(_, _, layer, kept) in &order {
                if everywhere || !kept {
                    let room = layers.room(layer, grid.rise, feet.y, over) - given[layer];
                    let more = HEAP.min(room).min(left).max(0);
                    given[layer] += more;
                    left -= more;
                }
            }
            if left == 0 || left == before {
                break;
            }
        }
    }
    given
}

/// The vault's pile in this frame (GranularCoinPile), and what it holds (GranularPileModel).
struct Pile {
    transform: Obj,
    model: Obj,
    grid: Grid,
    columns: Native,
    bases: Native,
    ceilings: Native,
    coins: Native,
    first: Obj,
}

impl Pile {
    fn of(scene: &Scene) -> Result<Pile, String> {
        let pile = method!("GoldDigger", "CoinFieldManager", "get_Granular", 0)?.call(scene.pile()?, &mut [])?;
        if !unity::alive(pile) {
            return Err("The vault has no pile".into());
        }
        let model = method!("GoldDigger", "GranularCoinPile", "get_Model", 0)?.call(pile, &mut [])?;
        let numbers = |get: Result<Method, String>| -> Result<Native, String> { unbox(get?.call(model, &mut [])?) };
        let size = |get: Result<Method, String>| -> Result<f32, String> { unbox(get?.call(model, &mut [])?) };
        let grid = Grid {
            size: field!("GoldDigger", "GranularPileModel", "Size")?.get::<i32>(model) as usize,
            pitch: field!("GoldDigger", "GranularPileModel", "Pitch")?.get(model),
            row: field!("GoldDigger", "GranularPileModel", "RowPitch")?.get(model),
            width: size(method!("GoldDigger", "GranularPileModel", "get_Width", 0))?,
            depth: size(method!("GoldDigger", "GranularPileModel", "get_Depth", 0))?,
            rise: size(method!("GoldDigger", "GranularPileModel", "get_PackedRise", 0))?,
        };
        let pile = Pile {
            transform: unity::transform(pile)?,
            model,
            grid,
            columns: numbers(method!("GoldDigger", "GranularPileModel", "get_LayerColumns", 0))?,
            bases: numbers(method!("GoldDigger", "GranularPileModel", "get_LayerBases", 0))?,
            ceilings: numbers(method!("GoldDigger", "GranularPileModel", "get_LayerCeilings", 0))?,
            coins: numbers(method!("GoldDigger", "GranularPileModel", "get_LayerCounts", 0))?,
            first: field!("GoldDigger", "GranularPileModel", "_initialLayers")?.get(model),
        };
        let all = [pile.columns.length, pile.bases.length, pile.ceilings.length, array_len(pile.first) as i32];
        if pile.grid.size == 0 || all.iter().any(|&length| length != pile.coins.length) {
            return Err(format!("The pile's layers don't match: {all:?} and {}", pile.coins.length));
        }
        Ok(pile)
    }

    fn layers(&self) -> Layers<'_> {
        Layers {
            columns: self.columns.slice(),
            bases: self.bases.slice(),
            ceilings: self.ceilings.slice(),
            coins: self.coins.slice(),
            first: unsafe { std::slice::from_raw_parts(array_items(self.first), array_len(self.first)) },
        }
    }

    /// A point of the vault in the pile's own space.
    fn inside(&self, mut point: Vec3) -> Result<Vec3, String> {
        let inside = method!("UnityEngine", "Transform", "InverseTransformPoint", 1)?;
        unbox(inside.call(self.transform, &mut [arg(&mut point)])?)
    }

    /// And one of the pile's in the vault.
    fn outside(&self, mut point: Vec3) -> Result<Vec3, String> {
        let outside = method!("UnityEngine", "Transform", "TransformPoint", 1)?;
        unbox(outside.call(self.transform, &mut [arg(&mut point)])?)
    }
}

/// How much room is over a point of the vault's ground, up to `far` metres.
fn overhead(point: Vec3, far: f32) -> Result<f32, String> {
    let ceiling = unity::raycast_solid(point.add(UP.scale(0.5)), UP, far - 0.5)?;
    Ok(ceiling.map_or(f32::INFINITY, |ceiling| ceiling.y - point.y))
}

/// What the coins that came back do to a player whose feet are there.
pub fn tide(scene: &Scene, feet: Vec3, big: bool) -> Result<Tide, String> {
    let pile = Pile::of(scene)?;
    let (grid, layers) = (&pile.grid, pile.layers());
    let ceiling_over = |layer: usize, up_to: f32| {
        let ((x, z), top) = (grid.middle(layers.columns[layer] as usize), layers.top(layer, grid.rise));
        Ok(top + overhead(pile.outside(Vec3::new(x, top, z))?, up_to - top)?)
    };
    layers.tide(grid, pile.inside(feet)?, overhead(feet, OVERHEAD)?, big, &ceiling_over)
}

/// Puts coins back into the pile, around `at`, and says how many found room. They're in it from here
/// on: the caller changes the books, then calls `settle`.
pub fn put_back(scene: &Scene, coins: i32, at: Vec3, feet: Vec3, clear: &[(Vec3, f32)]) -> Result<i32, String> {
    let pile = Pile::of(scene)?;
    let (model, grid, layers) = (pile.model, &pile.grid, pile.layers());
    let clear = clear.iter().map(|(p, around)| Ok((pile.inside(*p)?, *around))).collect::<Result<Vec<_>, String>>()?;
    let given = heap(&layers, grid, coins, pile.inside(at)?, pile.inside(feet)?, &clear);
    let placed: i32 = given.iter().sum();
    if placed == 0 {
        return Ok(0);
    }

    // Each column's coins, in an array of the game's own
    let counts = method!("GoldDigger", "GranularPileModel", "get_Counts", 0)?.call(model, &mut [])?;
    let mut columns_now: Native = unbox(counts)?;
    let stock = Class::of(counts).method("ToArray", 0, &[])?.call(arg(&mut columns_now), &mut [])?;
    if array_len(stock) != grid.size * grid.size {
        return Err(format!("The pile has {} columns, not {}", array_len(stock), grid.size * grid.size));
    }
    for (&column, more) in layers.columns.iter().zip(&given) {
        unsafe { *array_items::<i32>(stock).add(column as usize) += more };
    }
    let layered: Vec<i32> = layers.coins.iter().zip(&given).map(|(coins, more)| coins + more).collect();
    let remaining = method!("GoldDigger", "GranularPileModel", "get_Remaining", 0)?;
    let mut left = unbox::<i32>(remaining.call(model, &mut [])?)? + placed;
    let import = method!("GoldDigger", "GranularPileModel", "ImportCounts", 2)?;
    let imported = import.call(model, &mut [stock, arg(&mut left)]);
    // It checks the numbers before it touches the pile. Past that the coins are in, whatever it says
    if unbox::<i32>(remaining.call(model, &mut [])?)? != left {
        return Err(imported.err().unwrap_or_else(|| "The pile took no coins".into()));
    }
    // It deals each column's coins to its floors from the bottom up, into what the player dug out below.
    // Which coin is which doesn't matter: each floor gets the number it had
    unsafe { std::ptr::copy_nonoverlapping(layered.as_ptr(), pile.coins.items as *mut i32, layered.len()) };
    Ok(placed)
}

/// Has the pile slide, draw and be stood on as it is now.
pub fn settle(scene: &Scene) -> Result<(), String> {
    let model = Pile::of(scene)?.model;
    let revision: i32 = unbox(method!("GoldDigger", "GranularPileModel", "get_Revision", 0)?.call(model, &mut [])?)?;
    method!("GoldDigger", "GranularPileModel", "set_Revision", 1)?.call(model, &mut [arg(&mut (revision + 1))])?;
    method!("GoldDigger", "GranularPileModel", "ResetPoses", 0)?.call(model, &mut [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid { size: 20, pitch: 0.5, row: 0.43, width: 10.25, depth: 8.6, rise: 0.125 };

    /// 400 columns with three layers each: a floor full to its ceiling, the one the player is on, dug
    /// out in part, and the space over the roof.
    struct Vault {
        columns: Vec<i32>,
        bases: Vec<f32>,
        ceilings: Vec<f32>,
        coins: Vec<i32>,
        first: Vec<i32>,
    }

    impl Vault {
        fn new() -> Vault {
            let each = |a, b, c| (0..400).flat_map(|_| [a, b, c]).collect::<Vec<_>>();
            Vault {
                columns: (0..400).flat_map(|c| [c, c, c]).collect(),
                bases: [0.0, 5.0, 12.0].repeat(400),
                ceilings: [4.5, 11.0, f32::INFINITY].repeat(400),
                coins: each(36, 30, 0),
                first: each(36, 40, 0),
            }
        }

        fn layers(&self) -> Layers<'_> {
            Layers {
                columns: &self.columns,
                bases: &self.bases,
                ceilings: &self.ceilings,
                coins: &self.coins,
                first: &self.first,
            }
        }
    }

    // On the middle floor, whose coins are at 8.75 now, the player a few metres away
    const AT: Vec3 = Vec3::new(1.0, 8.75, -1.0);
    const FEET: Vec3 = Vec3::new(-3.0, 8.75, 2.0);

    fn land(vault: &Vault, coins: i32, feet: Vec3, clear: &[(Vec3, f32)]) -> Vec<i32> {
        heap(&vault.layers(), &GRID, coins, AT, feet, clear)
    }

    fn far(vault: &Vault, layer: usize, from: Vec3) -> f32 {
        apart(GRID.middle(vault.columns[layer] as usize), from)
    }

    /// The vault with a higher ceiling over the middle floor, so there's room to stand on all its coins.
    fn roomy() -> Vault {
        let mut vault = Vault::new();
        vault.ceilings.iter_mut().skip(1).step_by(3).for_each(|ceiling| *ceiling = 14.0);
        vault
    }

    #[test]
    fn every_coin_lands_where_it_can_be_dug_up_again() {
        let vault = roomy();
        for coins in [1, 8, 9, 500, 1_001, 3_000] {
            let given = land(&vault, coins, FEET, &[]);
            assert_eq!(given.iter().sum::<i32>(), coins);
            for (layer, &more) in given.iter().enumerate() {
                assert!(more == 0 || layer % 3 == 1, "layer {layer} is full or over the roof");
                assert!(more <= 10 + HEAP && (more == 0 || far(&vault, layer, FEET) >= PLAYER_CLEAR));
            }
        }
    }

    #[test]
    fn the_player_can_always_stand_on_their_floor() {
        // 30 of its 40 coins are there, as high as its ceiling at 11 lets the player stand
        assert_eq!(((11.0 - HEADROOM - 5.0) / GRID.rise) as i32, 30);
        assert_eq!(land(&Vault::new(), 5_000, FEET, &[]).iter().sum::<i32>(), 0);
        // With the player on the floor below, it fills up
        let below = Vec3::new(FEET.x, 2.0, FEET.z);
        let filled = land(&Vault::new(), 1_000_000, below, &[]);
        assert_eq!(filled.iter().skip(1).step_by(3).sum::<i32>(), 400 * (10 + HEAP));
    }

    #[test]
    fn coins_land_near_and_leave_the_clear_places_alone_while_they_can() {
        let vault = roomy();
        let machine = Vec3::new(1.5, 8.75, -1.0);
        let near = land(&vault, 80, FEET, &[(machine, 1.5)]);
        assert_eq!(near.iter().sum::<i32>(), 80);
        for (layer, _) in near.iter().enumerate().filter(|(_, more)| **more > 0) {
            assert!(far(&vault, layer, machine) >= 1.5 && far(&vault, layer, AT) < 2.5);
        }
        // All that was dug out there, but for what's next to the player: the clear place takes its own back
        let dug: i32 = (0..1_200).filter(|l| l % 3 == 1 && far(&vault, *l, FEET) >= PLAYER_CLEAR).count() as i32 * 10;
        let all = land(&vault, dug, FEET, &[(machine, 1.5)]);
        assert_eq!(all.iter().sum::<i32>(), dug);
        assert!(all.iter().all(|&more| more <= 10));
    }

    #[test]
    fn a_heap_grows_as_steep_as_the_pile_lies() {
        // An open vault dug down to 40 of its 160 coins a column, filled a wave at a time
        let columns: Vec<i32> = (0..400).collect();
        let (bases, ceilings, first) = (vec![0.0; 400], vec![f32::INFINITY; 400], vec![160; 400]);
        let mut coins = vec![40; 400];
        // Nobody down there
        let (at, feet) = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(50.0, 5.0, 0.0));
        for _ in 0..12 {
            let layers = Layers { columns: &columns, bases: &bases, ceilings: &ceilings, coins: &coins, first: &first };
            let given = heap(&layers, &GRID, 1_500, at, feet, &[]);
            assert_eq!(given.iter().sum::<i32>(), 1_500);
            coins.iter_mut().zip(given).for_each(|(coins, more)| *coins += more);
        }
        // No step between two columns much steeper than its slope: a wave adds a metre at most
        for (i, a) in coins.iter().enumerate() {
            for (j, b) in coins.iter().enumerate().skip(i + 1) {
                let ((ax, az), (bx, bz)) = (GRID.middle(i), GRID.middle(j));
                let across = ((ax - bx).powi(2) + (az - bz).powi(2)).sqrt();
                let up = (a - b).abs() as f32 * GRID.rise;
                assert!(up <= across / SLOPE + 1.5, "{up} m up within {across} m");
            }
        }
    }

    /// An open pile with a gallery along one side: its floor at 5, its ceiling at 10, and coins on the
    /// ground under it.
    fn gallery(open: i32, under: i32, on_it: i32) -> Vault {
        let side = |column: i32| column % 20 < 5;
        let mut vault = Vault { columns: vec![], bases: vec![], ceilings: vec![], coins: vec![], first: vec![] };
        let mut add = |column, base, ceiling, coins| {
            vault.columns.push(column);
            vault.bases.push(base);
            vault.ceilings.push(ceiling);
            vault.coins.push(coins);
            vault.first.push(400);
        };
        for column in 0..400 {
            if side(column) {
                add(column, 0.0, 4.5, under);
                add(column, 5.0, 10.0, on_it);
            } else {
                add(column, 0.0, f32::INFINITY, open);
            }
        }
        vault
    }

    #[test]
    fn a_columns_neighbours_are_the_six_nearest() {
        for column in [21, 22, 41, 42, 210, 377] {
            let (x, z) = GRID.middle(column);
            let near = |c: &usize| apart(GRID.middle(*c), Vec3::new(x, 0.0, z));
            let mut nearest: Vec<usize> = (0..400).filter(|c| *c != column).collect();
            nearest.sort_by(|a, b| near(a).total_cmp(&near(b)));
            let mut beside: Vec<usize> = GRID.beside(column).collect();
            beside.sort_unstable();
            nearest.truncate(6);
            nearest.sort_unstable();
            assert_eq!(beside, nearest, "{column}");
        }
        assert_eq!(GRID.beside(0).count(), 2);
    }

    // Nothing over the player's head for a while
    const HIGH: f32 = f32::INFINITY;

    #[test]
    fn coins_lift_the_player_or_trap_them() {
        let feet = Vec3::new(GRID.middle(22).0, 5.0, GRID.middle(22).1);
        let tide = |vault: &Vault, feet, overhead, big| {
            vault.layers().tide(&GRID, feet, overhead, big, &|_, _| Ok(HIGH)).unwrap()
        };
        // On the gallery's floor, the pile beside it as high, then a jump higher, then over their head
        assert_eq!(tide(&gallery(40, 0, 0), feet, 5.0, true), Tide::Low);
        assert_eq!(tide(&gallery(51, 0, 0), feet, 5.0, true), Tide::Low);
        assert_eq!(tide(&gallery(80, 0, 0), feet, 5.0, true), Tide::Shut);
        // A small return heaps up elsewhere: the pile was that high before
        assert_eq!(tide(&gallery(80, 0, 0), feet, 5.0, false), Tide::Low);
        // Coins over their feet lift them while there's room to stand
        assert_eq!(tide(&gallery(40, 0, 8), feet, 5.0, false), Tide::Over(1.0));
        assert_eq!(tide(&gallery(40, 0, 26), feet, 5.0, false), Tide::Shut);
        // In the open they only ever go up
        let out = Vec3::new(GRID.middle(30).0, 5.0, GRID.middle(30).1);
        assert_eq!(tide(&gallery(80, 0, 0), out, HIGH, true), Tide::Over(5.0));
    }

    #[test]
    fn the_roof_is_no_trap_even_over_a_full_pile() {
        let full = gallery(400, 0, 0);
        let (layers, feet) = (full.layers(), Vec3::new(GRID.middle(30).0, 50.0, GRID.middle(30).1));
        // Close enough to see over the player, but the coins never get within their height of it
        let roof = |_: usize, up_to: f32| Ok(if up_to >= 54.6 { 54.6 } else { HIGH });
        assert_eq!(layers.tide(&GRID, feet, 4.6, true, &roof).unwrap(), Tide::Low);
    }

    #[test]
    fn a_platform_traps_the_player_only_once_the_coins_shut_it() {
        // At 7.3 m over a part of the open pile, which doesn't know it. The player is under it
        let under = |column: i32| (8..14).contains(&(column % 20)) && column < 120;
        let feet = Vec3::new(GRID.middle(30).0, 5.0, GRID.middle(30).1);
        let tide = |around: i32, there: i32, big| {
            let mut vault = gallery(around, 0, 0);
            for (coins, &column) in vault.coins.iter_mut().zip(&vault.columns) {
                if under(column) {
                    *coins = there;
                }
            }
            let layers = vault.layers();
            let platform = |layer: usize, up_to: f32| {
                assert!(up_to > 7.3, "coins get up to the platform");
                Ok(if under(layers.columns[layer]) { 7.3 } else { HIGH })
            };
            layers.tide(&GRID, feet, 2.3, big, &platform).unwrap()
        };
        // They walk out while the coins beside it are as low, whatever came back somewhere else
        assert_eq!(tide(40, 40, true), Tide::Low);
        assert_eq!(tide(43, 40, true), Tide::Low);
        // A step they could jump onto, with no room for them between it and the platform
        assert_eq!(tide(51, 40, true), Tide::Shut);
        assert_eq!(tide(51, 40, false), Tide::Low);
        // Or the coins rose under it
        assert_eq!(tide(40, 48, false), Tide::Shut);
        // Up on the platform the coins are far below
        assert_eq!(tide(24, 24, true), Tide::Low);
    }

    #[test]
    fn a_way_out_needs_room_for_the_player_all_along() {
        // Under a ceiling at 10, just over their head, and level with the pile outside: they walk out
        let mut vault = gallery(64, 0, 25);
        let feet = Vec3::new(GRID.middle(22).0, 8.17, GRID.middle(22).1);
        let out = |vault: &Vault| {
            let layers = vault.layers();
            layers.way_out(&GRID, layers.around(&GRID, feet).unwrap(), feet.y, 1.83, &|_, _| Ok(HIGH)).unwrap()
        };
        assert!(out(&vault));
        // Half a metre more around them is no wall, but too close to the ceiling
        let around: Vec<usize> = GRID.beside(22).collect();
        for layer in 0..vault.columns.len() {
            if vault.bases[layer] == 5.0 && around.contains(&(vault.columns[layer] as usize)) {
                vault.coins[layer] = 28;
            }
        }
        assert!(!out(&vault));
    }

    #[test]
    fn the_games_structs_have_its_layout() {
        assert_eq!(size_of::<Pose>(), 32);
        assert_eq!(size_of::<Native>(), 16);
    }
}
