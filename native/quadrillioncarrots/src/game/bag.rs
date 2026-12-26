//! The player's bag, which the game calls their inventory: how many carrots are in it, and of which fields.

use super::{its, taking, Scene};
use std::ptr::null_mut;
use tokio_mod_core::runtime::{arg, array_items, array_len, field, method, unbox, Obj};

/// The player's carrots, as the game counts them.
pub struct Bag {
    inventory: Obj,
    carrots: Obj,
}

impl Bag {
    pub fn of(scene: &Scene) -> Result<Bag, String> {
        let inventory = scene.inventory()?;
        let carrots: Obj = field!("QuadrillionCarrots", "Inventory", "Carrots")?.get(inventory);
        Ok(Bag { inventory, carrots })
    }

    pub fn count(&self) -> Result<i32, String> {
        unbox(its!(self.carrots, "get_Value", 0)?.call(self.carrots, &mut [])?)
    }

    pub fn size(&self) -> Result<i32, String> {
        unbox(its!(self.carrots, "get_Max", 0)?.call(self.carrots, &mut [])?)
    }

    pub fn resize(&self, mut size: i32) -> Result<(), String> {
        its!(self.carrots, "set_Max", 1)?.call(self.carrots, &mut [arg(&mut size)])?;
        Ok(())
    }

    /// Puts so many new ones in, as if they had grown in a field.
    pub fn add(&self, count: i32, field: i32) -> Result<(), String> {
        let mut now = self.count()? + count;
        its!(self.carrots, "set_Value", 1)?.call(self.carrots, &mut [arg(&mut now)])?;
        count_for(self.by_field()?, field, count);
        Ok(())
    }

    /// Takes so many out: how many there were, and an int[] with the id of the field each one grew in.
    pub fn take(&self, mut count: i32) -> Result<(i32, Obj), String> {
        let mut fields: Obj = null_mut();
        let taken: i32 = unbox(
            taking!(self.inventory, "Int32", "Int32[]&")?
                .call(self.inventory, &mut [arg(&mut count), arg(&mut fields)])?,
        )?;
        Ok((taken, fields))
    }

    /// How many of them grew in each field: an int[] by the field's id.
    fn by_field(&self) -> Result<Obj, String> {
        Ok(field!("QuadrillionCarrots", "Inventory", "<CarrotsByField>k__BackingField")?.get(self.inventory))
    }

    /// An int[] of our own to fill in, with a place for each field: a copy of the bag's.
    pub fn numbers(&self) -> Result<Obj, String> {
        method!("System", "Array", "Clone", 0)?.call(self.by_field()?, &mut [])
    }
}

/// Counts so many more for a field, in an int[] by the field's id.
pub fn count_for(by_field: Obj, field: i32, count: i32) {
    let place = usize::try_from(field).ok().and_then(|id| unsafe { ints(by_field) }.get_mut(id));
    place.into_iter().for_each(|of_field| *of_field += count);
}

/// An int[]'s numbers, good within the frame.
pub unsafe fn ints<'a>(array: Obj) -> &'a mut [i32] {
    std::slice::from_raw_parts_mut(array_items(array), array_len(array))
}
