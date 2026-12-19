# AGENTS.md

## Project

Mods that connect games without a way in of their own to Tokio, the Electron app at `../tokio` (`tokio-app/tokio`). Tokio's Games page runs a game's actions when LIVE events fire; the game's mod connects to Tokio and runs them in the game. Each mod is a BepInEx 6 plugin for a Unity IL2CPP game, built from `shared/` plus its game's folder into one DLL.

- **Connecting:** the mod is a client of Tokio. It connects by itself when the game starts, and retries every 5 s while Tokio isn't there. Tokio listens only while the game is on in its Games page.
- `PROTOCOL.md` is the contract with Tokio (`tokio.mod.v1`). Change it, and Tokio's mod socket and docs, together.
- Repository `tokio-app/game-mods`. Players download each mod's zip from its GitHub releases. MIT.

Stack: C# (latest), .NET SDK 10 to build, `net6.0` target (BepInEx runs mods on its own .NET 6). BepInEx 6 bleeding-edge build 794 (Unity IL2CPP win-x64), Il2CppInterop. The socket is the BCL's `ClientWebSocket` and JSON is `System.Text.Json`: no package beyond the BCL in `shared/` or the mods. BepInEx, Il2CppInterop and the game's interop assemblies are references to the installed game's files, never packages or copies.

## Commands

Set `DOTNET_CLI_TELEMETRY_OPTOUT=1` and `DOTNET_NOLOGO=1` for every `dotnet` command.

```sh
dotnet test tests                              # the shared code's tests (net6.0; rolls forward where 6 isn't installed)
dotnet build games/playrooms -c Release        # games/playrooms/bin/Release/TokioPlayrooms.dll
dotnet build games/playrooms -p:GameDir="D:\Games\Playrooms"   # the game somewhere else
dotnet run --project tools/dump-types -- <assembly.dll> [type filter] > dumps/<name>.txt
```

A game's build needs the game installed with BepInEx, started once so `BepInEx\interop` exists. `GameDir` defaults to the game's Steam folder. The output folder must hold only the mod's DLL, pdb and `deps.json`: every reference is `Private="false"`.

CI (`.github/workflows/ci.yml`) runs only `dotnet test tests`. It can't build the mods: they need the games' files.

## Agent models

- **Planning:** Opus 5.5 at high effort. Be 90–95% confident in the plan before implementing or handing off; otherwise keep reading code or ask the user.
- **Implementation subagents:** Opus 5.5 at high effort.

## Layout

```
shared/            compiled into every mod (linked source), no Unity or BepInEx types:
  Protocol.cs        constants, codes, Request, Reply and its JSON, parsing a request
  TokioConnection.cs the socket: connect, retry, read, hand requests over, send replies
  MainThreadQueue.cs hands work to the game's main thread
games/<game>/      a mod: its csproj, Plugin.cs (BasePlugin), its MonoBehaviour, the actions, README.md
tests/             xunit over shared/ only, with a fake Tokio on a loopback socket
tools/dump-types/  lists an assembly's types and members, to find the game's
dumps/             the dumper's output (gitignored)
```

## Architecture

- **Threads:** `TokioConnection` reads on the thread pool and hands each request to the game's handler, which only queues it (`MainThreadQueue.Run`). The game's MonoBehaviour drains the queue in `Update`, the only place that touches the game. Each item completes a `TaskCompletionSource` (continuations off the main thread), and the reply goes out through a send lock: the socket takes one send at a time. Nothing blocks a thread.
- The socket's threads must not touch a game or Unity type, even a static on one: that's why the queue and the log live on `Plugin`, not on the MonoBehaviour.
- Work that waited over 9 s for the main thread is skipped with `failed`: Tokio gave up on it at 10 s, and it must not run late.
- A game's catalog (`Actions.Catalog`) maps each action id to whether it takes an amount. `Requests.Parse` checks the id, the action and the amount against it, so the actions only see valid requests. Keep it in step with Tokio's `MOD_ACTIONS[<game>]`.
- `not_in_game` when a service the action needs isn't there; a throw becomes `failed` with the exception's type and message.
- Work spread over frames (Playrooms' ball rain) is dropped when the round it was for ends, and on its first throw, so it never fails every frame.

## Adding a game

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

- BepInEx (its zip or files), Unity's or a game's DLLs, the interop assemblies.
- The dumper's output or any other reverse-engineering notes (`dumps/`, type lists, strings): they're derived from the game's code.
- Build output (`bin/`, `obj/`) and release zips.

## Testing

- **Unit tests** (`tests/`): parsing, replies, the queue, and the connection against a fake Tokio (`TcpListener` + `WebSocket.CreateFromStream`): the handshake's headers, a request split over frames, retries, the 4000 close.
- **Against Tokio:** run Tokio with `yarn dev` (in `../tokio`), turn the game on in **Games**, copy the mod's DLL into the game's `BepInEx\plugins` and start the game. BepInEx's console and `BepInEx\LogOutput.log` show "Connected to Tokio". Use **Test** on an action. Ask the user first: it needs the game, and only they deploy to it and launch it.
- What was checked in the game is in each game's `README.md`. An action stays out of Tokio's catalog until it's checked.

## Releasing

Only when the user asks, one game at a time. The user does the pushing and the GitHub release.

1. Change `<Version>` in the game's csproj and `Version` in its `Plugin.cs`, and commit it as `chore(release): <game> <version>`.
2. Build it: `dotnet build games/playrooms -c Release`.
3. Zip the DLL under `BepInEx/plugins/`, so players extract it into the game's folder (PowerShell):

   ```powershell
   New-Item -ItemType Directory -Force dist\BepInEx\plugins
   Copy-Item games\playrooms\bin\Release\TokioPlayrooms.dll dist\BepInEx\plugins\
   Compress-Archive -Path dist\BepInEx -DestinationPath dist\TokioPlayrooms-<version>.zip -Force
   ```

4. Tag it `<game>-v<version>` (`playrooms-v0.1.0`) and hand the user the commands:

   ```sh
   git push origin main playrooms-v<version>
   gh release create playrooms-v<version> dist/TokioPlayrooms-<version>.zip --title "Tokio for Playrooms <version>" --notes "<notes>"
   ```

## Conventions

- 4 spaces, LF line endings (`.gitattributes`). Nullable on. Comments only for the why.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`), subject under 100 characters, body wrapped at 72 columns. Never add Co-Authored-By or "Generated with" lines.
- Don't push or publish; the user does.
- Keep `PROTOCOL.md`, each game's `README.md` and Tokio's docs (`../tokio-web`, the Games page docs) in step with the code.

## Licensing

- The mods are MIT. A mod's DLL holds only this project's code. `THIRD_PARTY_NOTICES.md` lists what the mods link against and what the tests use; keep it current.
- BepInEx (LGPL-2.1) and Il2CppInterop (LGPL-3.0) are installed by players and linked at runtime, never bundled.
- Ask before adding any dependency, and never a copyleft one to the mods or `shared/`.
- Don't copy code from other mods or from the games.
- No game has a mod policy we know of. Ask the user before releasing a mod for a new game; they may want to ask its developer first.
