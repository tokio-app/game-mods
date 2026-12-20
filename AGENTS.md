# AGENTS.md

## Project

Mods that connect games without a way in of their own to Tokio, the Electron app at `../tokio` (`tokio-app/tokio`). Tokio's Games page runs a game's actions when LIVE events fire; the game's mod connects to Tokio and runs them in the game.

Two kinds of mod live here:

- **Minecraft: Java Edition**, a Fabric mod in Java, in `minecraft/`. It has its own `AGENTS.md`, `README.md` and `PROTOCOL.md` (Tokio's Java protocol, `tokio.java.v1`); read them before working there. It moved here from `tokio-app/minecraft-mod`, which keeps its releases up to 0.2.3.
- **The Unity games** (Playrooms), each one native DLL written in Rust, in `native/`: players drop `version.dll` next to the game's exe and nothing else. Playrooms' replaced a BepInEx 6 plugin in C#, which is in the git history. The rest of this file is mostly about them.

- **Connecting:** a Unity game's mod is a client of Tokio. It connects by itself when the game starts, and retries every 5 s while Tokio isn't there. Tokio listens only while the game is on in its Games page.
- `PROTOCOL.md` is the Unity games' contract with Tokio (`tokio.mod.v1`). Change it, and Tokio's mod socket and docs, together.
- Repository `tokio-app/game-mods`. MIT. Each game's mod has its own releases, tagged `<game>-v<version>`: Minecraft's jar, or a Unity game's zip holding `version.dll`. Every release also carries `mods.json`, the catalog Tokio installs and updates the mods from (`scripts/catalog.sh`, "Releasing" below).

Stack, native: Rust stable, target `x86_64-pc-windows-msvc` (rustc finds the VS Build Tools' linker itself). No crates: the Win32 functions are declared by hand, the socket is Windows' WinHTTP WebSocket API, the game is reached through IL2CPP's C API, and the little JSON the protocol needs is parsed in `protocol.rs`. The C runtime is linked in (`.cargo/config.toml`), so the DLL needs only Windows' own DLLs.

The type dumper (`tools/dump-types`) is C#: .NET SDK 10, no packages.

## Commands

```sh
cd native/playrooms
cargo test                                     # protocol, queue, catalog and math tests (no game needed)
cargo build --release                          # target/release/version.dll
cargo clippy --release && cargo fmt            # rustfmt.toml: 120 columns
```

The native build needs no game files. CI runs per folder: `.github/workflows/native.yml` runs `cargo fmt --check`, clippy, the tests and the release build on Windows and keeps the DLLs as artifacts, and `minecraft.yml` runs the Minecraft mod's `./gradlew build` (unit and server game tests) on Java 25. Its local build is in `minecraft/AGENTS.md`.

The type dumper ("Finding the game's types" below), with `DOTNET_CLI_TELEMETRY_OPTOUT=1` and `DOTNET_NOLOGO=1` set as for every `dotnet` command:

```sh
dotnet run --project tools/dump-types -- <assembly.dll> [type filter] > dumps/<name>.txt
```

## Agent models

- **Planning:** Opus 5.5 at high effort. Be 90–95% confident in the plan before implementing or handing off; otherwise keep reading code or ask the user.
- **Implementation subagents:** Opus 5.5 at high effort.

## Layout

```
native/playrooms/  the Playrooms mod as version.dll ([lib] name = "version"):
  src/lib.rs         DllMain, the GetProcAddress and il2cpp_init hooks, the DayTimeService.Update hook,
                     the request queue's two ends and the ini
  src/proxy.rs       Windows' 17 version.dll functions, passed to the system's
  src/protocol.rs    tokio.mod.v1: parsing a request, writing a reply (pure, unit-tested)
  src/queue.rs       the queue from the socket's thread to the main thread
  src/connection.rs  the WinHTTP WebSocket client: connect, retry, receive, a sender thread per socket
  src/il2cpp.rs      IL2CPP's C API, class/method/field lookups, calls, GC handles
  src/log.rs         TokioPlayrooms.log
  src/game/          the actions: mod.rs (catalog, dispatch, per-frame work), unity.rs (Unity calls,
                     vector math), balls, clock, creature, foods, jumpscare, effects, robots
  README.md          what each action does and calls, how the DLL loads, what was checked in the game
minecraft/         the Fabric mod: a Gradle project with its own AGENTS.md, README.md, PROTOCOL.md and notices
scripts/           release-notes.sh <game> [tag] (a release's notes), catalog.sh (mods.json)
.github/workflows/ native.yml and minecraft.yml (CI per folder), release.yml (every game's releases)
.claude/skills/    release: publishing one game's mod
tools/dump-types/  lists an assembly's types and members, to find the game's
dumps/             the dumper's output (gitignored)
```

## Architecture

How `native/playrooms` loads and hooks the game is in its `README.md`.

- **Threads:** the socket's thread parses each message (`protocol::parse`) and queues the request (`JOBS`) with its socket's outbox. The per-frame tick on the main thread takes the whole queue, runs each request and puts its reply in the outbox; one sender thread per socket sends them one at a time. WinHTTP allows one receive and one send at once. Only the main thread calls IL2CPP.
- The tick runs only during a shift (it's DayTimeService's Update). A thread answers a request that waited 1 s with no tick: `busy` within 60 s of the last tick (the next shift is loading), else `not_in_game`. The tick answers `failed` for one that waited over 9 s.
- Before each action the tick asks the game's own busy check (`TwitchEffects.IsBusy`: loading, the day's banner and change, death, a checkpoint) and answers `busy`, which Tokio sends again. Answer `busy` only for what clears by itself soon; `not_now` is final.
- Managed objects stay in locals within the frame; across frames they're held as GC handles (`il2cpp::Pin`). A raw pointer kept across frames is only compared, to tell a new shift's service from the last.
- Each lookup (`class!`, `method!`, `field!`) runs once and keeps its result, a missing one too: an action whose game call is gone answers `failed` with the name, the rest keep working. A game exception comes back as `failed` with its text.
- A panic is caught at each entry from the game (setup, the tick, each request) and on the socket's thread; it never unwinds into the game.
- The catalog (`game::catalog`) maps each action id to whether it takes an amount. `protocol::parse` checks the id, the action and the amount against it, so the actions only see valid requests. Keep it in step with Tokio's `MOD_ACTIONS[<game>]`.
- Work spread over frames (the ball rains) is dropped when the shift it was for ends, and on its first throw, so it never fails every frame.

## Adding a game

The native approach carries over to another Unity IL2CPP game that imports `version.dll` (or another DLL Windows doesn't load from the system folder): the loader, `il2cpp.rs`, `connection.rs`, `protocol.rs` and `queue.rs` are game-free, and the per-frame hook needs a MonoBehaviour's Update that runs where the actions should.

1. Check the game: Unity IL2CPP x64, and a DLL like `version.dll` that it imports from its own folder.
2. Find what to call with the dumper (below), and try the calls in the game before building actions on them.
3. Move the game-free modules into a shared crate (a Cargo workspace under `native/`), then add `native/<game>` with its own `game/`, catalog, game id, User-Agent and ini and log names.
4. Add the game to the README's table, with its `README.md` (actions, game calls, what was checked live).
5. Tokio's side (in `../tokio`): the game in `MOD_GAMES` and its `MOD_ACTIONS`.

## Finding the game's types

The mods don't use BepInEx, but it's the quickest way to read a game: its first start generates `BepInEx\interop\*.dll`, wrappers for the game's code (`Assembly-CSharp.dll` mostly, and the game's own packages). Install it in the game on your PC only, and the dumper reads their metadata:

```sh
dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" > dumps/types.txt       # every type
dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" ScreenFade > dumps/fade.txt  # members of matching types
```

- The wrappers list private members too; the native name (`NativeMethodInfoPtr_Kill_Private_Static_Void_0`) says what each was. IL2CPP's C API reaches private members by name all the same.
- Methods have no bodies: what one does is a guess from its name and signature until tried in the game.
- Unity services: the mod finds Playrooms' with `Object.FindAnyObjectByType`.

## Never commit

- `target/` (Cargo's build output).
- BepInEx (its zip or files), Unity's or a game's DLLs, the interop assemblies.
- The dumper's output or any other reverse-engineering notes (`dumps/`, type lists, strings): they're derived from the game's code.
- Build output (`bin/`, `obj/`) and release zips.

## Testing

- **Unit tests** (`cargo test` in `native/playrooms`): parsing and replies, the queue, the catalog, the reply with no tick, the clock's limits and the vector math.
- **Against Tokio:** run Tokio with `yarn dev` (in `../tokio`), turn the game on in **Games**, copy `target/release/version.dll` next to `Playrooms.exe` with the game closed (Windows keeps the DLL in use while it runs) and start the game. `TokioPlayrooms.log` next to the exe shows "Connected to Tokio"; actions run once a shift is on. Use **Test** on an action. Ask the user first: it needs the game, and only they launch it.
- What was checked in the game is in each game's `README.md`. An action stays out of Tokio's catalog until it's checked.

## Releasing

Use the `release` skill (`.claude/skills/release/SKILL.md`), only when the user asks, one game at a time. The user does the pushing.

1. Change the game's version (`minecraft/gradle.properties`, or `native/<game>/Cargo.toml`, whose DLL's marker and User-Agent take it), and commit it as `chore(release): <game> <version>`.
2. Tag it `<game>-v<version>` (`playrooms-v0.1.0`), lightweight, and hand the user the push commands.
3. The Release workflow (`.github/workflows/release.yml`) fails unless the tag matches the version. It builds and tests that mod, publishes the release with its file (`tokio-<version>.jar`, or `tokio-<game>-<version>.zip` holding the DLL renamed `version.dll`: the zip keeps two games' `version.dll` downloads apart), marks it latest, and uploads `mods.json`.

- The catalog: each game's newest published release with its file's URL, size and SHA-256, and for Minecraft the jar's own `depends.minecraft`. Every release carries all of it, so `releases/latest/download/mods.json` is always whole; Tokio's parser mirrors its format (`.claude/rules/mod-installs.md` in Tokio). Run the workflow by hand to rebuild it alone onto the latest release, after a release made some other way.
- The notes: `scripts/release-notes.sh <game> [tag]`: the commits under the game's folders since its previous tag, grouped like Tokio's, without merges and `chore(release)` commits. A rerun only replaces the files, so notes edited on GitHub are kept.
- GitHub's "latest release" is the whole repository's, so nothing links to it for one game: link the game's releases search (`releases?q=<game>`) or Tokio's docs.

## Conventions

- 4 spaces, LF line endings (`.gitattributes`); the Minecraft mod uses tabs (`minecraft/.editorconfig`). Rust: `cargo fmt` (120 columns) and no clippy warnings. The dumper's C#: nullable on. Comments only for the why.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`), subject under 100 characters, body wrapped at 72 columns. Never add Co-Authored-By or "Generated with" lines.
- Don't push or publish; the user does.
- Keep `PROTOCOL.md`, each game's `README.md` and Tokio's docs (`../tokio-web`, the Games page docs) in step with the code.

## Licensing

- The mods are MIT. `THIRD_PARTY_NOTICES.md` lists what the native DLLs hold; keep it current. They hold this project's code, Rust's standard library (MIT or Apache-2.0) and Microsoft's C runtime, nothing else. The Minecraft mod's notices and licensing rules are in `minecraft/`.
- Ask before adding any dependency, and never a copyleft one to the mods.
- Don't copy code from other mods or from the games.
- No game has a mod policy we know of. Ask the user before releasing a mod for a new game; they may want to ask its developer first.
