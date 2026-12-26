//! Tokio for Drink the Ocean as one native DLL. The game loads it as version.dll from its own folder.
//!
//! The game is made with Godot, so the shared core (`tokio-mod-core`) gets in as one of the engine's extensions: its
//! crash reporter's, Sentry, which imports version.dll. The game checks for it and does without, so with the mod in it
//! sends no crash reports, and its developer gets none about a game with a mod in it. The mod's part in the game is a
//! script, `mod.gd`, which `game` puts in and calls.

mod game;

tokio_mod_core::main! {
    godot: "sentry_gdextension_init",
    id: "drinktheocean",
    name: "Drink the Ocean",
    stem: "TokioDrinkTheOcean",
    exe: "DrinkTheOcean.exe",
    catalog: game::catalog,
    start: game::start,
    run: game::run,
    tick: |_| (),
    stop: || (),
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_marker_names_the_game_and_its_version() {
        assert_eq!(super::MARKER, format!("TokioMod/drinktheocean/{}\0", env!("CARGO_PKG_VERSION")));
        // What Tokio's reader takes: digits and dots, no pre-release suffix
        let version = super::MARKER.trim_end_matches('\0').rsplit('/').next().unwrap();
        assert!(!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'), "{version}");
    }
}
