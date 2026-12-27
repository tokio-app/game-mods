//! The game's own numbers that effects change on what the player holds or drives. The game only reads them from the
//! thing itself, so each goes back as it was when the thing is put away, or the effect ends.

use super::timed::On;
use super::{boat, hands, Me};
use tokio_mod_core::runtime::{array_get, array_len, field, list_items, unbox, Class, Field, Obj, Pin};
use tokio_mod_core::unity;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Number {
    Whole(i32),
    Part(f32),
    Two([f32; 2]),
}

#[derive(Clone, Copy)]
enum Change {
    Times(f32),
    To(f32),
}

use Change::*;
use Number::*;

impl Number {
    fn with(self, change: Change) -> Number {
        let ours = |own: f32| match change {
            Times(k) => own * k,
            To(value) => value,
        };
        match self {
            Whole(own) => Whole(ours(own as f32).round() as i32),
            Part(own) => Part(ours(own)),
            Two(own) => Two(own.map(ours)),
        }
    }

    /// The same kind of number, as it's now.
    fn read(self, on: Obj, field: Field) -> Number {
        match self {
            Whole(_) => Whole(field.get(on)),
            Part(_) => Part(field.get(on)),
            Two(_) => Two(field.get(on)),
        }
    }

    fn write(self, on: Obj, field: Field) {
        match self {
            Whole(value) => field.set(on, value),
            Part(value) => field.set(on, value),
            Two(value) => field.set(on, value),
        }
    }
}

const WHOLE: Number = Whole(0);
const PART: Number = Part(0.0);
const TWO: Number = Two([0.0; 2]);

/// A number to change: whose, which one, its kind, and how.
type Wanted = (Obj, Field, Number, Change);

struct Changed {
    on: Pin,
    field: Field,
    own: Number,
}

#[derive(Default)]
pub struct Tuned(Vec<Changed>);

impl Tuned {
    pub fn idle(&self) -> bool {
        self.0.is_empty()
    }

    pub fn tick(&mut self, me: &Me, on: &On) -> Result<(), String> {
        let wanted = wanted(me, on);
        // What went wrong comes after the rest is back as it was
        self.keep(wanted.as_deref().unwrap_or_default());
        wanted.map(drop)
    }

    fn keep(&mut self, wanted: &[Wanted]) {
        for i in (0..self.0.len()).rev() {
            let (on, field) = (self.0[i].on.get(), self.0[i].field);
            if !wanted.iter().any(|one| one.0 == on && one.1 == field) {
                let changed = self.0.remove(i);
                changed.own.write(on, field);
                changed.on.free();
            }
        }
        for (on, field, kind, change) in wanted.iter().copied() {
            let known = self.0.iter().find(|one| one.on.get() == on && one.field == field).map(|one| one.own);
            let own = known.unwrap_or_else(|| {
                let own = kind.read(on, field);
                self.0.push(Changed { on: Pin::new(on), field, own });
                own
            });
            own.with(change).write(on, field);
        }
    }

    /// Everything as it was.
    pub fn end(&mut self) {
        self.keep(&[]);
    }
}

// Turns of the reel, hits and shots, against the game's own
const FAST_REEL: f32 = 3.0;
const SLOW_REEL: f32 = 0.3;
const STRONG: f32 = 3.0;
// Degrees a shot goes off by at most, and the metres per second it throws the player back
const WILD: f32 = 14.0;
const KICK: f32 = 9.0;
// In a hundred
const ALL: f32 = 100.0;

fn wanted(me: &Me, on: &On) -> Result<Vec<Wanted>, String> {
    let mut wanted = Vec::new();
    if on.is("shiny_fish") {
        let inventory = me.part(field!("", "Player", "_inventory"))?;
        let at = shared(field!("", "PlayerInventory", "_syncedWishboneIndex")?.get(inventory))?;
        let luck = nth(field!("", "PlayerInventory", "_wishboneUpgrades")?.get(inventory), at)?;
        wanted.push((luck, field!("", "WishboneUpgrade", "_shinyCreatureChance")?, WHOLE, To(ALL)));
    }
    if on.is("motor_off") {
        if let Some(boat) = boat::there()? {
            let motor: Obj = field!("", "Boat", "_curMotor")?.get(boat);
            if unity::alive(motor) {
                wanted.push((motor, field!("", "BoatMotor", "<Force>k__BackingField")?, PART, To(0.0)));
            }
        }
    }
    let item = hands::held(me)?;
    if on.is("strong_hits") && item.is_null() {
        let fists = me.part(field!("", "Player", "_playerPunching"))?;
        wanted.push((fists, field!("", "PlayerPunching", "_damage")?, WHOLE, Times(STRONG)));
    }
    if item.is_null() {
        return Ok(wanted);
    }
    let rod: Obj = field!("", "Item", "_fishingRod")?.get(item);
    if unity::alive(rod) {
        let reel = [("fast_reel", FAST_REEL), ("slow_reel", SLOW_REEL)].into_iter().filter(|(id, _)| on.is(id));
        if let Some(factor) = reel.map(|(_, factor)| factor).reduce(|a, b| a * b) {
            wanted.push((rod, field!("", "FishingRod", "_holdReelSpeed")?, PART, Times(factor)));
        }
    }
    let blade: Obj = field!("", "Item", "_melee")?.get(item);
    if on.is("strong_hits") && unity::alive(blade) {
        let at = shared(field!("", "Melee", "_syncedSharpnessIndex")?.get(blade))?;
        let edge = nth(field!("", "Melee", "_sharpnessUpgrades")?.get(blade), at)?;
        wanted.push((edge, field!("", "SharpnessUpgrade", "_damage")?, WHOLE, Times(STRONG)));
    }
    let gun: Obj = field!("", "Item", "_weapon")?.get(item);
    if unity::alive(gun) {
        let extras: Obj = field!("", "Weapon", "_attachments")?.get(gun);
        if on.is("strong_hits") {
            let at = shared(field!("", "Attachments", "_syncedBulletIndex")?.get(extras))?;
            let bullet = nth(field!("", "Attachments", "_bulletUpgrades")?.get(extras), at)?;
            wanted.push((bullet, field!("", "BulletUpgrade", "_damage")?, WHOLE, Times(STRONG)));
        }
        let spread = field!("", "Weapon", "_spread")?;
        if on.is("bad_aim") {
            wanted.push((gun, spread, PART, To(WILD)));
        } else if on.is("steady_aim") {
            wanted.push((gun, spread, PART, To(0.0)));
        }
        if on.is("strong_recoil") {
            wanted.push((gun, field!("", "Weapon", "_recoilKnockback")?, WHOLE, To(KICK)));
        }
        if on.is("steady_aim") {
            let at = shared(field!("", "Attachments", "_syncedBarrelAttachment")?.get(extras))?;
            let barrels = list_items(field!("", "Attachments", "_barrelAttachments")?.get(extras))?;
            let barrel = *barrels.get(usize::from(at)).ok_or("The weapon has no barrel")?;
            wanted.push((barrel, field!("", "BarrelAttachment", "_screenRecoilAmount")?, TWO, Times(0.0)));
        }
    }
    Ok(wanted)
}

/// Which of its upgrades a thing has, a number it shares with everybody (a SyncVar).
fn shared(number: Obj) -> Result<u8, String> {
    unbox(Class::of(number).method("get_Value", 0, &[])?.call(number, &mut [])?)
}

fn nth(array: Obj, at: u8) -> Result<Obj, String> {
    if usize::from(at) < array_len(array) {
        Ok(array_get(array, usize::from(at)))
    } else {
        Err(format!("The game has no upgrade number {at}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stays_of_its_kind() {
        assert_eq!(Whole(25).with(Times(3.0)), Whole(75));
        assert_eq!(Whole(0).with(To(9.0)), Whole(9));
        assert_eq!(Part(8.0).with(Times(0.5)), Part(4.0));
        assert_eq!(Two([2.0, 3.0]).with(Times(0.0)), Two([0.0, 0.0]));
    }
}
