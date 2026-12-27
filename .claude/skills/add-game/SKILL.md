---
name: add-game
description: "Add a Unity or Godot game to Tokio end to end: check it can load the native DLL, find its types, add its crate on the shared core, its first actions checked in the game, then Tokio's side, the website and its first release. Use when the user wants a new game driven from Tokio."
---

# Add a Unity or Godot game

## 1. Check the game

- Its engine: `GameAssembly.dll` and `<Game>_Data/il2cpp_data` mean IL2CPP; `MonoBleedingEdge` and `<Game>_Data/Managed` mean Mono. Both work with the core's runtime API. No `UnityPlayer.dll`, and a `.pck` beside the exe or a very big exe, means Godot, whose mod is a script (`native/drinktheocean`).
- Its Unity version: `strings -n 8 UnityPlayer.dll | grep -m1 -E '^[0-9]{4}\.[0-9]+\.[0-9]+[a-z][0-9]+'`.
- That `UnityPlayer.dll` imports `VERSION.dll` (`strings -n 6 UnityPlayer.dll | grep -ix version.dll`); otherwise the loader needs another DLL Windows doesn't load from the system folder. In a Godot game, that one of its extensions' DLLs imports it, and that the game does without that extension: the mod takes its place.
- Its studio (`<Game>_Data/app.info`) and whether it has a mod policy. Ask the user before releasing a mod for it: they may want to ask its developer first.
- Whether it reports crashes to its developers (a Sentry or crash reporter assembly): a crash while testing reaches them.

## 2. Find what to call

Look for the session or service that reaches the game's state, a MonoBehaviour whose Update runs where actions should, and the game's own cheats or Twitch integration, which often hold the calls an action needs. Try each call in the game before building on it. Never commit what the dumper writes.

- **Mono:** the game's assemblies, in `<Game>_Data/Managed`, are plain .NET with their IL. The dumper reads them as they are:

  ```sh
  dotnet run --project tools/dump-types -- "<GameDir>\BallPicker_Data\Managed\GolfYard.dll" > dumps/types.txt   # every type
  dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" ScreenFade        # members of matching types
  ```

- **IL2CPP:** a test copy of the game's mod lists its classes at the first tick through the C API (`il2cpp_image_get_class`, `il2cpp_class_get_methods`, `il2cpp_class_get_fields`), with constants and parameter names too. Or install BepInEx in the game on your PC only: its first start writes wrappers to `BepInEx\interop\*.dll`, which the dumper reads, private members included (`NativeMethodInfoPtr_Kill_Private_Static_Void_0`). Neither has method bodies, so what a method does is a guess until tried in the game.
- **Godot:** a test copy of its mod runs pieces of GDScript in the running game: `get_children()`, and `get_script_method_list()`, `get_script_property_list()` and `get_script_constant_map()` of a node's script.

## 3. The crate

- Copy `native/ballpicker` (Mono), `native/playrooms` (IL2CPP) or `native/drinktheocean` (Godot) to `native/<game>`: package `tokio-<game>`, lib `tokio_<game>`, version 0.1.0; add it to the workspace's `members`.
- Its `main!`: in a Godot game first `godot:` with that extension's entry point (its `.gdextension` file or the DLL's exports name it), then the id (one lowercase word, stable for good: Tokio's URLs and the socket's path use it), the name, the stem `Tokio<Game>` (its ini, log and User-Agent), the exe, the catalog, `start` (its tick source), `run` and `tick`.
- Its tick source: a MonoBehaviour's Update swapped (IL2CPP, as Playrooms) or `unity::call_each_frame` (Mono, as Ball Picker). Godot calls the mod by itself. If it ticks on menus too, `run` answers `not_in_game` outside play itself.
- Its README, like the others': what it is, when it answers what, its actions, and "Checked in the game". Its first line is `# Tokio for <Game>`, the release's title. Add the game to the root README's table, `release.yml`'s tag patterns and the `release` skill.
- A rule `.claude/rules/<game>.md` with its `paths`, and a line for it in AGENTS.md's Topic rules.

## 4. Its first actions

Build them one by one with the `live-check` skill. An action joins the catalog, and Tokio's `MOD_ACTIONS`, only once it works in the game. `busy` only for what clears by itself soon.

## 5. Tokio's side (`../tokio`)

Follow its `.claude/rules/mods.md` ("A new game") and the Playrooms commits as the template: `MOD_GAMES`, `settings.games.<game>` and its default, `GamesService.status()`, `MOD_ACTIONS.<game>` (units, `max`, `holiday`), `MOD_DOCS_URLS` (its page on the website), the locale names in English and Spanish, its `GameArt` (Tokio's own drawing, not the game's logo), MCP's `<game>` and `<game>_overlay` sections, its `MOD_TARGETS` entry in `src/main/services/games/install.ts` (Steam app id and exe), and the tests that list the games. Its `AGENTS.md` decides who does what there.

## 6. The website and the release

- The website gets the game's own page in English and Spanish, like the other games' (its `.claude/rules/games-pages.md` lists what a new one takes).
- The first release only when the user asks (the `release` skill). Tokio's install and update find it in the catalog from then on.

## Done when

The game's mod loads and connects, each catalog action worked in the game, Tokio offers the game with those actions, and the docs say how to install it.
