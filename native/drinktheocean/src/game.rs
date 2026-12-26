//! What Tokio may ask for, and its way to the script that does it.

use std::cell::RefCell;
use tokio_mod_core::godot::{Arg, Node};
use tokio_mod_core::protocol::{Reply, Request, BUSY, FAILED, NOT_NOW, UNKNOWN_ACTION};
use tokio_mod_core::runtime::Obj;

const SCRIPT: &str = include_str!("mod.gd");

/// Every action, and whether it takes an amount: seconds, dollars or a percentage. In the order of Tokio's list.
const ACTIONS: &[(&str, bool)] = &[
    // The sea
    ("treasure", false),
    ("sea_down", true),
    ("sea_up", true),
    ("kraken", false),
    ("drink_or_lose", true),
    ("rescue", false),
    // Sips and the belly
    ("giant_sips", true),
    ("lucky_sips", true),
    ("bottomless", true),
    ("thin_straw", true),
    ("fill_belly", false),
    // The money
    ("give_money", true),
    ("steal_money", true),
    ("cash", true),
    ("robbery", true),
    ("toilet_jackpot", false),
    ("sale", true),
    // The helpers
    ("crab_lend", true),
    ("pelican_lend", true),
    ("camel_lend", true),
    ("robot_lend", true),
    ("pump_lend", true),
    ("whale_lend", true),
    ("vacuum_lend", true),
    ("tanker_lend", true),
    ("spout_lend", true),
    ("sun_lend", true),
    ("hole_lend", true),
    ("ufo_lend", true),
    ("multistraw_lend", true),
    ("sea_horn", true),
    // The player
    ("fast_walk", true),
    ("high_jump", true),
    ("low_gravity", true),
    ("slow_walk", true),
    ("reverse_controls", true),
    ("reverse_look", true),
    ("freeze", true),
    ("slippery", true),
    ("jumping", true),
    ("launch", false),
    ("push", false),
    ("spin", false),
    ("to_start", false),
    // What they see
    ("upside_down", true),
    ("tunnel_vision", true),
    ("dizzy", true),
    ("blackout", true),
    ("earthquake", true),
];

pub fn catalog() -> Vec<(&'static str, bool)> {
    ACTIONS.to_vec()
}

thread_local! {
    static NODE: RefCell<Option<Node>> = const { RefCell::new(None) };
}

pub fn start() -> Result<(), String> {
    NODE.set(Some(Node::add("Tokio", SCRIPT)?));
    Ok(())
}

pub fn run(request: &Request, _: Obj) -> Reply {
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    // What the screen says without Tokio's own words, which come with every action it lists
    let name = request.name.clone().unwrap_or_else(|| request.action.clone());
    let said = NODE.with_borrow_mut(|node| match node {
        Some(node) => node.call(
            "run",
            &[
                Arg::Text(&request.action),
                Arg::Number(request.amount.into()),
                Arg::Text(&text(&request.who)),
                Arg::Text(&text(&request.cause)),
                Arg::Text(&name),
                Arg::Text(request.text.as_deref().unwrap_or(&name)),
            ],
        ),
        None => Err("The script isn't in the game".into()),
    });
    said.map_or_else(|e| Reply::fail(FAILED, e), |said| reply(&said))
}

/// The script says "ok", or a code and a detail for the log. An error in it ends it with nothing said.
fn reply(said: &str) -> Reply {
    if said == "ok" {
        return Reply::Done;
    }
    let (code, detail) = said.split_once(": ").unwrap_or((FAILED, said));
    match [BUSY, NOT_NOW, UNKNOWN_ACTION, FAILED].into_iter().find(|known| *known == code) {
        Some(code) => Reply::fail(code, detail),
        None => Reply::fail(FAILED, if said.is_empty() { "The script stopped: see the game's own log" } else { said }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_catalog_has_each_action_once() {
        let ids: BTreeSet<_> = ACTIONS.iter().map(|(id, _)| *id).collect();
        // Tokio's MOD_ACTIONS.drinktheocean
        assert_eq!((ids.len(), ACTIONS.len()), (49, 49));
        assert_eq!(ACTIONS.iter().filter(|(_, amount)| *amount).count(), 40);
    }

    #[test]
    fn the_script_knows_every_action() {
        for (id, _) in ACTIONS {
            // A helper's action is its name in HELPERS, lent
            let known = format!("\"{}\"", id.strip_suffix("_lend").unwrap_or(id));
            assert!(SCRIPT.contains(&known), "mod.gd has no {known}");
        }
    }

    #[test]
    fn what_the_script_says_becomes_a_reply() {
        assert_eq!(reply("ok"), Reply::Done);
        assert_eq!(reply("busy: A menu is open."), Reply::fail(BUSY, "A menu is open."));
        assert_eq!(reply("not_now: The sea is full."), Reply::fail(NOT_NOW, "The sea is full."));
        assert_eq!(reply("failed: No kraken."), Reply::fail(FAILED, "No kraken."));
        assert_eq!(reply("odd: words"), Reply::fail(FAILED, "odd: words"));
        assert!(matches!(reply(""), Reply::Fail { code: FAILED, .. }));
    }

    /// The code without its comments and texts.
    fn code() -> String {
        let mut code = String::new();
        for (i, part) in SCRIPT.split("\"\"\"").enumerate() {
            // Every other part is a shader
            if i % 2 == 0 {
                code.extend(part.lines().map(|line| line.split('#').next().unwrap_or_default().to_string() + "\n"));
            }
        }
        code
    }

    /// What follows `<name>.` anywhere in the code.
    fn members_of(name: &str, code: &str) -> BTreeSet<String> {
        let start = format!("{name}.");
        let mut members = BTreeSet::new();
        for (at, _) in code.match_indices(&start) {
            // Not the end of a longer name, like beast.eye for eye
            if !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
                let rest = &code[at + start.len()..];
                members.insert(rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect());
            }
        }
        // The end of a sentence about the player
        members.remove("");
        members
    }

    /// Calling something of the game's that an update renamed would crash it, so the script checks a list of all it
    /// uses first.
    #[test]
    fn the_script_checks_for_all_it_uses_of_the_game() {
        let code = code();
        let needs = &code[code.find("const NEEDS").unwrap()..code.find("const INK").unwrap()];
        // Godot's own, which stay
        let godot = [
            "add_child",
            "free",
            "get_children",
            "get_node",
            "get_rid",
            "get_world_3d",
            "global_position",
            "has_method",
            "is_inside_tree",
            "is_on_ceiling",
            "is_on_floor",
            "is_on_wall",
            "layer",
            "move_and_slide",
            "queue_free",
            "set_process_unhandled_input",
            "velocity",
        ];
        for name in ["game", "steam", "ui", "world", "helpers", "player", "eye", "beast.eye", "watched.eye"] {
            let members = members_of(name, &code);
            assert!(!members.is_empty(), "nothing uses {name} any more");
            for member in members.iter().filter(|member| !godot.contains(&member.as_str())) {
                assert!(needs.contains(&format!("\"{member}\"")), "{name}.{member} isn't in NEEDS");
            }
        }
        // Nor does an update turn the mod off over something it doesn't use
        for need in needs.split('"').skip(1).step_by(2).filter(|need| !need.contains('/')) {
            assert!(code.contains(&format!(".{need}")), "nothing uses {need} any more");
        }
    }
}
