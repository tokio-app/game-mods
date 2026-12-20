# AGENTS.md

## Project

Mods that connect games without a way in of their own to Tokio, the Electron app at `../tokio` (`tokio-app/tokio`). Tokio's Games page runs a game's actions when LIVE events fire; the game's mod connects to Tokio and runs them in the game.

Playrooms' mod is one native DLL, written in Rust (`native/playrooms`): players drop `version.dll` next to the game's exe and nothing else. It started as a BepInEx 6 plugin in C# (`shared/` plus `games/playrooms/*.cs`), which stays in the repository as the behavioural reference until the native DLL is checked in the game, then goes.

- **Connecting:** the mod is a client of Tokio. It connects by itself when the game starts, and retries every 5 s while Tokio isn't there. Tokio listens only while the game is on in its Games page.
- `PROTOCOL.md` is the contract with Tokio (`tokio.mod.v1`). Change it, and Tokio's mod socket and docs, together.
- Repository `tokio-app/game-mods`. Players download each mod's zip from its GitHub releases. MIT.

Stack, native: Rust stable, target `x86_64-pc-windows-msvc` (rustc finds the VS Build Tools' linker itself). No crates: the Win32 functions are declared by hand, the socket is Windows' WinHTTP WebSocket API, the game is reached through IL2CPP's C API, and the little JSON the protocol needs is parsed in `protocol.rs`. The C runtime is linked in (`.cargo/config.toml`), so the DLL needs only Windows' own DLLs.

Stack, C# (until removed): C# (latest), .NET SDK 10 to build, `net6.0` target (BepInEx runs mods on its own .NET 6). BepInEx 6 bleeding-edge build 794 (Unity IL2CPP win-x64), Il2CppInterop. The socket is the BCL's `ClientWebSocket` and JSON is `System.Text.Json`. BepInEx, Il2CppInterop and the game's interop assemblies are references to the installed game's files, never packages or copies.

## Commands

Set `DOTNET_CLI_TELEMETRY_OPTOUT=1` and `DOTNET_NOLOGO=1` for every `dotnet` command.

```sh
cd native/playrooms
cargo test                                     # protocol, queue, catalog and math tests (no game needed)
cargo build --release                          # target/release/version.dll
cargo clippy --release && cargo fmt            # rustfmt.toml: 120 columns
```

The native build needs no game files, so CI builds the release DLL.

The C# build, until it's removed:

```sh
dotnet test tests                              # the shared code's tests (net6.0; rolls forward where 6 isn't installed)
dotnet build games/playrooms -c Release        # games/playrooms/bin/Release/TokioPlayrooms.dll
dotnet build games/playrooms -p:GameDir="D:\Games\Playrooms"   # the game somewhere else
dotnet run --project tools/dump-types -- <assembly.dll> [type filter] > dumps/<name>.txt
```

A game's build needs the game installed with BepInEx, started once so `BepInEx\interop` exists. `GameDir` defaults to the game's Steam folder. The output folder must hold only the mod's DLL, pdb and `deps.json`: every reference is `Private="false"`.

CI (`.github/workflows/ci.yml`) runs `cargo test` and `cargo build --release` on Windows and keeps the DLL as an artifact, and `dotnet test tests`. It can't build the C# mod: it needs the game's files.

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
shared/            compiled into every C# mod (linked source), no Unity or BepInEx types:
  Protocol.cs        constants, codes, Request, Reply and its JSON, parsing a request
  TokioConnection.cs the socket: connect, retry, read, hand requests over, send replies
  MainThreadQueue.cs hands work to the game's main thread
games/<game>/      a mod: its csproj, Plugin.cs (BasePlugin), its MonoBehaviour, the actions, README.md
tests/             xunit over shared/ only, with a fake Tokio on a loopback socket
tools/dump-types/  lists an assembly's types and members, to find the game's
dumps/             the dumper's output (gitignored)
```

## Architecture

Native (`native/playrooms`; how it loads and hooks the game is in `games/playrooms/README.md`):

- **Threads:** the socket's thread parses each message (`protocol::parse`) and queues the request (`JOBS`) with its socket's outbox. The per-frame tick on the main thread takes the whole queue, runs each request and puts its reply in the outbox; one sender thread per socket sends them one at a time. WinHTTP allows one receive and one send at once. Only the main thread calls IL2CPP.
- The tick runs only during a shift (it's DayTimeService's Update). A thread answers a request that waited 1 s with no tick: `busy` within 60 s of the last tick (the next shift is loading), else `not_in_game`. The tick answers `failed` for one that waited over 9 s.
- Before each action the tick asks the game's own busy check (`TwitchEffects.IsBusy`: loading, the day's banner and change, death, a checkpoint) and answers `busy`, which Tokio sends again. Answer `busy` only for what clears by itself soon; `not_now` is final.
- Managed objects stay in locals within the frame; across frames they're held as GC handles (`il2cpp::Pin`). A raw pointer kept across frames is only compared, to tell a new shift's service from the last.
- Each lookup (`class!`, `method!`, `field!`) runs once and keeps its result, a missing one too: an action whose game call is gone answers `failed` with the name, the rest keep working. A game exception comes back as `failed` with its text.
- A panic is caught at each entry from the game (setup, the tick, each request) and on the socket's thread; it never unwinds into the game.

C# (until removed):

- **Threads:** `TokioConnection` reads on the thread pool and hands each request to the game's handler, which only queues it (`MainThreadQueue.Run`). The game's MonoBehaviour drains the queue in `Update`, the only place that touches the game. Each item completes a `TaskCompletionSource` (continuations off the main thread), and the reply goes out through a send lock: the socket takes one send at a time. Nothing blocks a thread.
- The socket's threads must not touch a game or Unity type, even a static on one: that's why the queue and the log live on `Plugin`, not on the MonoBehaviour.
- Work that waited over 9 s for the main thread is skipped with `failed`: Tokio gave up on it at 10 s, and it must not run late.
- A game's catalog (`Actions.Catalog`) maps each action id to whether it takes an amount. `Requests.Parse` checks the id, the action and the amount against it, so the actions only see valid requests. Keep it in step with Tokio's `MOD_ACTIONS[<game>]`.
- `not_in_game` when a service the action needs isn't there; a throw becomes `failed` with the exception's type and message.
- Work spread over frames (Playrooms' ball rain) is dropped when the round it was for ends, and on its first throw, so it never fails every frame.

## Adding a game

The native approach carries over to another Unity IL2CPP game that imports `version.dll` (or another DLL Windows doesn't load from the system folder): the loader, `il2cpp.rs`, `connection.rs`, `protocol.rs` and `queue.rs` are game-free, and the per-frame hook needs a MonoBehaviour's Update that runs where the actions should. The steps below are the C# way.

1. Check the game: Unity IL2CPP x64, BepInEx 6 build 794 loads in it. Install BepInEx, start the game once.
2. Find what to call with the dumper (below), and try the calls in the game before building actions on them.
3. Copy `games/playrooms` to `games/<game>`: rename the csproj, set `AssemblyName` (`Tokio<Game>`), `GameDir`, the GUID (`com.ialfaro.tokio.<game>`), name ("Tokio for <Game>"), the game id in `Plugin.cs`, and write its catalog and actions.
4. Add the game to the README's table, with its `README.md` (actions, game calls, what was checked live).
5. Tokio's side (in `../tokio`): the game in `MOD_GAMES` and its `MOD_ACTIONS`.

## Finding the game's types

BepInEx's first start generates `BepInEx\interop\*.dll`: wrappers for the game's code (`Assembly-CSharp.dll` mostly, and the game's own packages). The dumper reads their metadata:

```sh
dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" > dumps/types.txt       # every type
dotnet run --project tools/dump-types -- "<GameDir>\BepInEx\interop\Assembly-CSharp.dll" ScreenFade > dumps/fade.txt  # members of matching types
```

- The wrappers make the game's private members public, so call them directly; Il2Cpp reflection isn't needed. The native name (`NativeMethodInfoPtr_Kill_Private_Static_Void_0`) still says what they were.
- Methods have no bodies: what one does is a guess from its name and signature until tried in the game.
- Unity services: Playrooms finds them with `ServiceCore.Instance.GetService<T>()`, falling back on `FindObjectOfType<ServiceCore>()`.

## Never commit

- `target/` (Cargo's build output).
- BepInEx (its zip or files), Unity's or a game's DLLs, the interop assemblies.
- The dumper's output or any other reverse-engineering notes (`dumps/`, type lists, strings): they're derived from the game's code.
- Build output (`bin/`, `obj/`) and release zips.

## Testing

- **Unit tests** (`tests/`): parsing, replies, the queue, and the connection against a fake Tokio (`TcpListener` + `WebSocket.CreateFromStream`): the handshake's headers, a request split over frames, retries, the 4000 close.
- **Native unit tests** (`cargo test` in `native/playrooms`): parsing and replies (what `tests/ProtocolTests.cs` covers), the queue, the catalog, the clock's limits and the vector math.
- **Against Tokio, native:** run Tokio with `yarn dev` (in `../tokio`), turn the game on in **Games**, copy `target/release/version.dll` next to `Playrooms.exe` (with the BepInEx plugin out of `BepInEx\plugins`) and start the game. `TokioPlayrooms.log` next to the exe shows "Connected to Tokio"; actions run once a shift is on.
- **Against Tokio, C#:** the same with the mod's DLL in the game's `BepInEx\plugins`. BepInEx's console and `BepInEx\LogOutput.log` show "Connected to Tokio". Use **Test** on an action. Ask the user first: it needs the game, and only they deploy to it and launch it.
- What was checked in the game is in each game's `README.md`. An action stays out of Tokio's catalog until it's checked.

## Releasing

Only when the user asks, one game at a time. The user does the pushing and the GitHub release.

1. Change `version` in `native/playrooms/Cargo.toml` (the User-Agent takes it), and commit it as `chore(release): <game> <version>`.
2. Build it: `cargo build --release` in `native/playrooms`, or take the `version.dll` artifact of CI's run on that commit.
3. Tag it `<game>-v<version>` (`playrooms-v0.1.0`) and hand the user the commands. The release holds the bare `version.dll`, which players put next to the game's exe:

   ```sh
   git push origin main playrooms-v<version>
   gh release create playrooms-v<version> native/playrooms/target/release/version.dll --title "Tokio for Playrooms <version>" --notes "<notes>"
   ```

## Conventions

- 4 spaces, LF line endings (`.gitattributes`). Rust: `cargo fmt` (120 columns) and no clippy warnings. C#: nullable on. Comments only for the why.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`), subject under 100 characters, body wrapped at 72 columns. Never add Co-Authored-By or "Generated with" lines.
- Don't push or publish; the user does.
- Keep `PROTOCOL.md`, each game's `README.md` and Tokio's docs (`../tokio-web`, the Games page docs) in step with the code.

## Licensing

- The mods are MIT. `THIRD_PARTY_NOTICES.md` lists what the mods hold or link against and what the tests use; keep it current. The native DLL holds this project's code, Rust's standard library (MIT or Apache-2.0) and Microsoft's C runtime, nothing else.
- BepInEx (LGPL-2.1) and Il2CppInterop (LGPL-3.0) are installed by players and linked at runtime, never bundled.
- Ask before adding any dependency, and never a copyleft one to the mods or `shared/`.
- Don't copy code from other mods or from the games.
- No game has a mod policy we know of. Ask the user before releasing a mod for a new game; they may want to ask its developer first.
