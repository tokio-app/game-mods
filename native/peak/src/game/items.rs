//! Items: handed to the scout, dropped by them, or left in their way. The names are the game's
//! prefabs in Resources/0_Items, where Unity looks them up whatever their case.

use super::{world::ahead, Me};
use std::ptr::null_mut;
use tokio_mod_core::protocol::{Done, Reply};
use tokio_mod_core::runtime::{arg, class, field, list_items, method, read_string, string, Class, Obj};
use tokio_mod_core::unity::{self, Quat, Vec3, UP};

/// Action id and the item it gives.
pub const GIFTS: &[(&str, &str)] = &[
    ("give_energy_drink", "energy drink"),
    ("give_lollipop", "lollipop"),
    ("give_first_aid", "firstaidkit"),
    ("give_cure_all", "cure-all"),
    ("give_rope", "ropespool"),
    ("give_rope_cannon", "ropeshooter"),
    ("give_magic_bean", "magicbean"),
    ("give_scout_cannon", "scoutcannonitem"),
    ("give_jetpack", "jetpack"),
    ("give_glider", "glider"),
    ("give_parachute", "parachute"),
    ("give_checkpoint", "flag_plantable_checkpoint"),
    ("give_bing_bong", "bingbong"),
    ("give_pandoras_box", "pandorasbox"),
    ("give_cursed_skull", "cursed skull"),
];

pub const FOODS: &[&str] = &[
    "airplane food",
    "granola bar",
    "trailmix",
    "scoutcookies",
    "glizzy",
    "marshmallow",
    "item_coconut_half",
    "item_honeycomb",
    "sports drink",
    "apple berry red",
    "kingberry yellow",
    "winterberry orange",
    "clusterberry red",
];

/// Half of them are poisonous, and they look the same.
pub const MUSHROOMS: &[&str] = &[
    "mushroom normie",
    "mushroom normie poison",
    "mushroom lace",
    "mushroom lace poison",
    "mushroom cluster",
    "mushroom cluster poison",
];

const LUGGAGE: &[&str] = &["luggagesmall", "luggagebig", "luggageepic", "luggageancient", "luggageclown"];

// Where the game's own luggage takes its items from (SpawnPool)
const POOLS: &[&str] = &[
    "LuggageBeach",
    "LuggageJungle",
    "LuggageTundra",
    "LuggageCaldera",
    "LuggageClimber",
    "LuggageAncient",
    "LuggageMesa",
    "LuggageRoots",
    "LuggageGloom",
    "LuggageCitadel",
];

// Photon gives a player 1,000 network objects, and each of these is one
const MAX_PLACED: i32 = 10;

/// Makes an item for the whole lobby. Its game object.
pub fn spawn(name: &str, mut at: Vec3) -> Result<Obj, String> {
    let mut rotation = Quat::IDENTITY;
    let made = method!("Photon.Pun", "PhotonNetwork", "InstantiateItem", 3)?
        .call(null_mut(), &mut [string(name), arg(&mut at), arg(&mut rotation)])?;
    if !unity::alive(made) {
        return Err(format!("The game made no item \"{name}\""));
    }
    Ok(made)
}

pub fn component(game_object: Obj, class: Result<Class, String>) -> Result<Obj, String> {
    let class = class?;
    let found = unity::get_component(game_object, class)?;
    if !unity::alive(found) {
        return Err(format!("The game's object has no {}", class.name()));
    }
    Ok(found)
}

/// Puts an item in the scout's hands, or at their feet when every slot is taken.
pub fn give(me: &Me, name: &str) -> Done {
    let item = component(spawn(name, me.center()?.add(UP.scale(0.5)))?, class!("", "Item"))?;
    method!("", "Item", "Interact", 1)?.call(item, &mut [me.character])?;
    Ok(())
}

/// Something the island's luggage could hold.
pub fn random_item(me: &Me) -> Done {
    let start = unity::range(0.0, POOLS.len() as f32) as usize;
    for i in 0..POOLS.len() {
        let mut pool: i32 = class!("", "SpawnPool")?.field(POOLS[(start + i) % POOLS.len()])?.get_static();
        let items = method!("", "LootData", "GetAllItemsInPool", 1)?.call(null_mut(), &mut [arg(&mut pool)])?;
        let items = list_items(items)?;
        if items.is_empty() {
            continue;
        }
        let name = method!("UnityEngine", "Object", "get_name", 0)?.call(unity::pick(&items), &mut [])?;
        return give(me, &read_string(name).unwrap_or_default());
    }
    Err(Reply::from("The game's luggage is empty".to_string()))
}

/// Drops everything, the backpack too.
pub fn drop_all(me: &Me) -> Done {
    let items = me.part(field!("", "Character/CharacterRefs", "items"))?;
    let mut backpack = true;
    method!("", "CharacterItems", "DropAllItems", 1)?.call(items, &mut [arg(&mut backpack)])?;
    Ok(())
}

/// A closed luggage in front of the scout.
pub fn luggage(me: &Me) -> Done {
    spawn(unity::pick(LUGGAGE), ahead(me, 2.0)?)?;
    Ok(())
}

fn scattered(me: &Me, metres: f32) -> Result<Vec3, String> {
    let (x, z) = unity::inside_unit_circle();
    Ok(ahead(me, metres)?.add(Vec3::new(x, 0.3, z)))
}

/// Peels to slip on, on the way ahead.
pub fn banana_peels(me: &Me, count: i32) -> Done {
    for i in 0..count.min(MAX_PLACED) {
        spawn("berrynana peel yellow", scattered(me, 1.5 + 0.5 * i as f32)?)?;
    }
    Ok(())
}

/// Lit sticks of dynamite around the scout.
pub fn dynamite(me: &Me, count: i32) -> Done {
    for _ in 0..count.min(MAX_PLACED) {
        let stick = component(spawn("dynamite", scattered(me, 1.5)?)?, class!("", "Dynamite"))?;
        method!("", "Dynamite", "LightFlare", 0)?.call(stick, &mut [])?;
    }
    Ok(())
}
