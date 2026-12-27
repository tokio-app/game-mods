# AGENTS.md

## Project

Tokio's game mods: they connect games without a way in of their own to Tokio, the Electron app at `../tokio` (`tokio-app/tokio`). Tokio's **Games** page runs a game's actions when LIVE events fire, and the game's mod runs them in the game.

- **Minecraft: Java Edition** (`minecraft/`): a client-only Fabric mod in Java, for single-player and LAN worlds the player hosts. The host types `/tokio connect [address]`, and the mod runs Tokio's commands in the integrated server. It speaks Tokio's Java protocol, `tokio.java.v1` on port 37892 (`minecraft/PROTOCOL.md`). It moved here from `tokio-app/minecraft-mod`, which keeps its releases up to 0.2.3.
- **The native mods** (`native/`): for Unity games, Playrooms, Shred a Billion and Quadrillion Carrots (IL2CPP), Ball Picker, PEAK, One Million Coins and How to Fish (Mono), and for one made with Godot, Drink the Ocean. Each is one native DLL written in Rust, and Drink the Ocean's carries a script in GDScript. Players drop it next to the game's exe as `version.dll`, and nothing else. It connects to Tokio by itself when the game starts and retries every 5 s; Tokio listens only while the game is on in its Games page. They speak `tokio.mod.v1` on port 37893 (`PROTOCOL.md`). Playrooms' replaced a BepInEx 6 plugin in C#, which is in the git history.
- **Releases:** each game's mod is released on its own, tagged `<game>-v<version>`. Every release also carries `mods.json`, the catalog Tokio fetches to install and update the mods itself.
- Repository `tokio-app/game-mods`, MIT.

Stack, native: Rust stable, target `x86_64-pc-windows-msvc` (rustc finds the VS Build Tools' linker itself). No crates: the Win32 functions are declared by hand, the socket is Windows' WinHTTP WebSocket API, the games are reached through IL2CPP's or Mono's C API or Godot's interface for extensions, and the little JSON the protocol needs is parsed by hand. The C runtime is linked in (`native/.cargo/config.toml`), so a DLL needs only Windows' own DLLs.

Stack, Minecraft: Java 25, Gradle (wrapper), Fabric Loom, Fabric Loader and Fabric API (versions in `minecraft/gradle.properties`). 26.x ships unobfuscated, so there are no mappings: the code uses Mojang's own names. The WebSocket client is the JDK's `java.net.http` and JSON is the game's Gson, so the mod has no dependency of its own.

Tools: the type dumper (`tools/dump-types`) is C# on .NET SDK 10, with no packages.

## Commands

```sh
# The native mods, in native/
cargo test --workspace                 # protocol, queue, catalog, clock, marker and math tests (no game needed)
cargo build --release                  # target/release/tokio_<game>.dll, released as version.dll
cargo clippy --workspace --release -- -D warnings && cargo fmt   # rustfmt.toml: 120 columns

# Minecraft, in minecraft/: Gradle's daemon needs JDK 25, which it can't find here by itself
export JAVA_HOME="/c/Program Files/Microsoft/jdk-25.0.4.101-hotspot"
./gradlew build                        # compile, unit tests, server game tests; the jar in build/libs/
./gradlew runClientGameTest            # client game tests, in a game window; build doesn't run them
./gradlew runClient                    # the dev client with the mod, as the offline player "Player"
./gradlew genSources                   # decompile Minecraft, to read its classes

# The repository, from its root
bash scripts/release-notes.sh <game> [tag]   # a release's notes
bash scripts/catalog.sh                      # mods.json from the published releases (needs gh)
dotnet run --project tools/dump-types -- <assembly.dll> [type filter] > dumps/<name>.txt
dotnet run --project tools/dump-types -- <assembly.dll> <type filter> --il [method filter]   # a Mono game's IL, calls and strings resolved
```

Set `DOTNET_CLI_TELEMETRY_OPTOUT=1` and `DOTNET_NOLOGO=1` for every `dotnet` command. The `verify` skill picks the checks a change needs.

## Agent models

- **Planning:** Opus 5.5 at high effort. Be 90–95% confident in the plan before implementing or handing off; otherwise keep reading code or ask the user.
- **Implementation subagents:** Opus 5.5 at high effort for the mods' code, native or Minecraft: a mistake there crashes or corrupts the game. Sonnet 5.5 at high effort for well-scoped changes that follow existing patterns elsewhere (docs, scripts, CI).

## Layout

```
minecraft/            the Fabric mod (a Gradle project): src/main (the mod), src/test (unit tests),
                      src/gametest (server and client game tests), README.md, PROTOCOL.md, its notices
native/               the Cargo workspace for the native mods
  core/               tokio-mod-core, everything game-free:
    src/lib.rs          the Game description, DllMain's work, setup, the ini, the main! and marker! macros
    src/loader.rs       the hook on UnityPlayer's GetProcAddress, the runtimes' init wrappers
    src/runtime/        one API over IL2CPP (il2cpp.rs) and Mono (mono.rs): classes, methods, fields, Pin
    src/jobs.rs         the request queue's two ends, the watchdog, frame()
    src/unity.rs        Unity calls and vector math, call_each_frame
    src/godot.rs        into a Godot game as one of its extensions, and a node with our script
    src/connection.rs   the WinHTTP WebSocket client; protocol.rs, queue.rs, log.rs, proxy.rs
  playrooms/          Playrooms' DLL: src/lib.rs (its main! and tick source), src/game/ (its actions), README.md
  ballpicker/         Ball Picker's DLL, the same shape
  peak/               PEAK's DLL, the same shape
  onemillioncoins/    One Million Coins' DLL, the same shape
  shredabillion/      Shred a Billion's DLL, the same shape
  quadrillioncarrots/ Quadrillion Carrots' DLL, the same shape
  howtofish/          How to Fish's DLL, the same shape
  drinktheocean/      Drink the Ocean's DLL: src/game.rs (its actions) and src/mod.gd (what they do)
PROTOCOL.md           tokio.mod.v1, the native mods' contract with Tokio
scripts/              release-notes.sh, catalog.sh
tools/dump-types/     lists an assembly's types and members, to find a game's
.github/workflows/    native.yml and minecraft.yml (CI per folder), release.yml (every game's releases)
.claude/              rules/ (topic notes) and skills/ (procedures), below
```

Each game's README holds what players and maintainers read about it: for a native mod, its actions, the game calls behind them, how to test it locally and what was checked in the game.

Generated, don't edit: `native/target/`, `minecraft/build/`, `minecraft/run/`, `minecraft/.gradle/`, `dumps/`.

## Topic rules

Notes for one area live in `.claude/rules/`. Claude Code loads each one when it reads or edits a file its `paths` match; read one directly when planning across areas.

**Other agents:** these rules don't load on their own. Before you read or edit files a rule's `paths` match, read that rule.

- `native.md`: the native mods' DLLs: loading (Unity and Godot), the runtime API, the main thread, GC handles, the request flow and its timings, the marker
- `protocol.md`: `tokio.mod.v1` and the socket, the contract with Tokio's mods socket
- `playrooms.md`: Playrooms' actions: the user's calls and the game's traps
- `ballpicker.md`: Ball Picker, a Mono game: what it offers and what's decided
- `peak.md`: PEAK, a Mono game played in lobbies: what's decided, whose game decides what, and its traps
- `onemillioncoins.md`: One Million Coins, a Mono game: how its coins must add up, its leaderboards, and its traps
- `shredabillion.md`: Shred a Billion, an IL2CPP game: its services, its money, its leaderboard and its traps
- `quadrillioncarrots.md`: Quadrillion Carrots, an obfuscated IL2CPP game: how its methods are found, its anti-cheat, its carrots, tools and save, and its traps
- `howtofish.md`: How to Fish, a Mono game for up to four: what the host's game decides, its things, creatures and bosses, and its traps
- `drinktheocean.md`: Drink the Ocean, a Godot game: what a script may never do in it, its shrinking bay, its kraken, its save, and its traps
- `minecraft.md`: the Minecraft mod: threads, the world, only the host, hazards, morphs and their attacks, the mobs Tokio spawns
- `minecraft-tests.md`: the Minecraft mod's unit, server and client game tests
- `releases.md`: tags, the release workflow, the zips and the catalog Tokio installs from, CI

A rule holds what its reader can't get quickly from the code: the user's calls, marked "(the user's call)"; gotchas, with the reason the obvious way breaks; contracts that other code, saved data or other repos depend on; and couplings between files. It leaves out what reading the code shows, history, and what AGENTS.md or another rule already says. When a change alters what a rule says, update the rule with it. A new area gets its own rule with `paths`.

## Skills

Procedures live in `.claude/skills/<name>/SKILL.md`. Claude Code offers each one as `/<name>` and loads it when a task matches its description.

**Other agents:** before doing one of these tasks, read its `SKILL.md`.

- `verify`: run the checks a change needs
- `live-check`: check a mod in the real game, and read a crash
- `add-game`: add a Unity or Godot game end to end, Tokio's side included
- `sync-docs`: update the docs and the other repos a change affects
- `release`: publish one game's mod, only when the user asks

When a procedure changes, update its skill with it.

## Architecture

### The native mods

The game loads the DLL as `version.dll` from its folder. In a Unity game the DLL points UnityPlayer's import of `GetProcAddress` at its own, so it can wrap the runtime's start (`il2cpp_init`, or `mono_jit_init_version`), then runs everything on the game's main thread: once a frame, `frame()` takes the requests the socket's thread queued, runs each with the game's `run` and queues its reply, then runs the game's `tick`. Only the main thread ever calls the game's runtime. In a Godot game it takes the place of one of the engine's extensions, which calls it once a frame, and its `run` calls a script it put into the game. The details are in `native.md`.

- A game crate is its `main!` (id, name, file stem, exe, catalog, `start`, `run`, `tick`, `stop`) and its actions. `start` hooks the game's per-frame tick source: Playrooms swaps `DayTimeService.Update`'s code pointer, which ticks only during a shift; Shred a Billion its Steam driver's and Quadrillion Carrots the event system's, which tick on every frame; Ball Picker, PEAK, One Million Coins and How to Fish have Unity call it before each render (`unity::call_each_frame`), so it ticks on every frame, menus included.
- An action ends `ok`, or with a code: `busy` when the game will take it soon (Tokio sends it again every second until it does), `not_now` when it can't here, `not_in_game`, `failed`. Answer `busy` only for what clears by itself.
- In a Unity game each action reaches the game through the runtime API, looking up each class, method and field by name the first time. A missing one answers `failed` with its name, and the rest keep working. A Godot game's script checks all it uses once, and with something missing every action answers `failed`: calling what isn't there would crash the game.
- Each DLL carries the marker `TokioMod/<game>/<version>`, which Tokio reads to tell its installed version from another mod's `version.dll`.

### The Minecraft mod

A client-only Fabric mod: its code runs in the integrated server of the world the player hosts. Tokio's commands run as the host, at their position, with gamemaster permission, so no cheats are needed, and what they make reaches the host alone (the user's call). The details are in `minecraft.md`.

### Finding a game's types

- **Mono games** (Ball Picker, PEAK, One Million Coins, How to Fish): the game's own assemblies, in `<Game>_Data/Managed`, are plain .NET. The dumper reads them as they are.
- **IL2CPP games** (Playrooms): install BepInEx in the game on your PC only, and start it once. Its first start generates `BepInEx\interop\*.dll`, wrappers for the game's code, which the dumper reads. The mods don't use BepInEx.
- Without BepInEx (Shred a Billion, Quadrillion Carrots): a test copy of the game's own mod lists its classes at the first tick through IL2CPP's C API (`il2cpp_image_get_class`, `il2cpp_class_get_methods`, `il2cpp_class_get_fields`), with constants and parameter names too.
- **Godot games** (Drink the Ocean): a test copy of its mod that runs pieces of GDScript in the running game. Godot tells about itself: `get_children()`, and `get_script_method_list()`, `get_script_property_list()` and `get_script_constant_map()` of a node's script.

```sh
dotnet run --project tools/dump-types -- "<GameDir>\BallPicker_Data\Managed\GolfYard.dll" > dumps/types.txt   # every type
dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" ScreenFade        # members of matching types
```

- IL2CPP's wrappers list private members too; the native name (`NativeMethodInfoPtr_Kill_Private_Static_Void_0`) says what each was. The C APIs reach private members by name all the same.
- The interop wrappers have no method bodies, so what an IL2CPP method does is a guess from its name and signature until tried in the game. Mono assemblies keep their IL.

### Never commit

- `native/target/` or the Gradle build folders.
- BepInEx (its zip or files), Unity's or a game's DLLs, the interop assemblies.
- The dumper's output or any other reverse-engineering notes (`dumps/`, type lists, strings, disassembly): they're derived from the games' code.

## Licensing

The mods are MIT. Treat license compliance as part of every change.

- A native mod's DLL holds this project's code, Rust's standard library (MIT or Apache-2.0) and Microsoft's C runtime, nothing else. `THIRD_PARTY_NOTICES.md` lists them; keep it current.
- The Minecraft mod's jar holds only its code, resources and `LICENSE`. Fabric Loader and Fabric API (Apache-2.0) are installed by players, not bundled. Its notices are `minecraft/THIRD_PARTY_NOTICES.md`.
- Ask before adding any dependency, and never a copyleft one (GPL, AGPL, LGPL, MPL) to a mod.
- Don't copy code from other mods or from the games. The mods contain none of the games' code: they call it at runtime.
- No game has a mod policy we know of. Ask the user before releasing a mod for a new game; they may want to ask its developer first.
- Keep "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft." and the TikTok notice in the Minecraft README, and don't put "Minecraft" in the mod's name. Keep "Not made, approved or supported by the games' developers." in the root README.

## CI and releases

- CI runs per folder: `native.yml` (fmt, clippy, the tests and the release build on Windows, the DLLs as artifacts) and `minecraft.yml` (`./gradlew build` on Java 25).
- To release, use the `release` skill, only when the user asks. A release reaches players, and Tokio's automatic updates, as soon as the workflow publishes it. The rest is in `releases.md`.

## Website

Tokio's website (`https://tokio.ialfaro.com`, repo `tokio-app/website`, locally `../tokio-web`) documents each game's install and actions on a page of its own under Games, in English and Spanish, and links each mod's newest file (`getModDownload`). Update it when a game's install, actions or settings change, or a game is added. The `sync-docs` skill says where.

## Other repos

Each has its own `AGENTS.md`, and the `sync-docs` skill says what a change needs there.

- Tokio, `tokio-app/tokio` (`../tokio`):
  - The native mods' side of `tokio.mod.v1` is its mods socket (`MODS_PORT`, `MOD_PROTOCOL`, `MOD_ACTIONS`), in its `.claude/rules/mods.md`.
  - The Minecraft mod's protocol is in its `.claude/rules/minecraft-connection.md`, and the commands it sends in `minecraft-commands.md`.
  - Installing and updating the mods from the catalog is in its `.claude/rules/mod-installs.md`.
- The website, `tokio-app/website` (`../tokio-web`).

## Conventions

- 4 spaces, LF line endings (`.gitattributes`); the Minecraft mod uses tabs (`minecraft/.editorconfig`), with CRLF for `.bat`. Rust: `cargo fmt` (120 columns) and no clippy warnings. GDScript: tabs, as Godot has it. The dumper's C#: nullable on. Comments only for the why, in English.
- Text a mod shows the player is short and plain: "Connected to Tokio." No prefixes like `[Tokio]`, no colors beyond the game's own for errors.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`), subject under 100 characters, body wrapped at 72 columns. Never add Co-Authored-By or "Generated with" lines.
- Don't push or publish; the user does. Hand them the commands.
- Keep `PROTOCOL.md`, `minecraft/PROTOCOL.md`, each game's README and Tokio's docs (`../tokio-web`, the game's page) in step with the code.
- Only the user starts the games: ask them before a check in the game, and to close a game before its DLL is replaced (Windows keeps it in use while the game runs).
