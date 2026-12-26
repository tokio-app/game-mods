---
name: live-check
description: "Check a mod in the real game: put the built DLL or jar in place, have the user start the game, drive actions from Tokio (or a stand-in for its socket), read the mod's log and the game's, and work out a crash from its dump. Use after a change to what an action does, to the loader, the runtime API or the tick, or when a game crashed with a mod."
---

# Check a mod in the game

Only the user starts the games. Ask before each check, and say what they'll see and when to close the game.

## A native mod

1. Build it (`cargo build --release` in `native/`).
2. Ask the user to close the game: Windows keeps `version.dll` in use while it runs. Then copy `native/target/release/tokio_<game>.dll` into the game's folder as `version.dll` (Steam: `C:\Program Files (x86)\Steam\steamapps\common\<game folder>`), and compare the two files (`cmp`).
3. Start Tokio (`yarn dev` in `../tokio`, after asking the user to quit their own Tokio) and turn the game on in **Games**. Ask the user to start the game and get to where actions run (a shift in Playrooms, a session in Ball Picker).
4. Run each changed action from its row's **Test** on the Games page, or a stand-in for Tokio's socket: a small Node WebSocket server on port 37893 that accepts the subprotocol `tokio.mod.v1` at `/<game>`, sends `{ "id", "action", "amount"?, "who"?, "cause"? }` and logs each reply. A stand-in should resend a `busy` step every second, as Tokio does. Keep stand-ins in the session's scratchpad, not in the repo.
5. Ask the user what they saw for what replies can't show: the screen coming back after a jumpscare, a notice, the money changing. Replies only say the game took the action.
6. Read the logs:
   - The mod's: `Tokio<Game>.log` next to the game's exe, started over at each start of the game. It shows the version, "Connecting", "Connected" and failures; nothing about each action that worked.
   - The game's: `%USERPROFILE%\AppData\LocalLow\<company>\<product>\Player.log` (the company is in `<Game>_Data\app.info`), and `Player-prev.log` for the run before. A Godot game's: `%APPDATA%\Godot\app_userdata\<name>\logs\godot.log`, the older ones beside it. Look for exceptions and for "Collecting from unknown thread".
7. Try each action once right after a start of the game, while another save loads and late in the game too: what a game makes on first use, throws away or changes on the way has crashed it, or left an action with nothing to show.
8. Record what passed in the game's README, "Checked in the game", with the date.

## The Minecraft mod

Run Tokio with **Minecraft** on and the mod's dev client (`./gradlew runClient` in `minecraft/`, with `JAVA_HOME` set), open a world, type `/tokio connect`, and use **Test** on the Games page. Its game tests cover most of the rest (`minecraft-tests.md`).

## A crash

1. The game's crash folder is `%TEMP%\<company>\<product>\Crashes\Crash_<time>`, with `crash.dmp` and a copy of `Player.log`. The log's end has the stack: frames in `VERSION` are the mod, with their addresses and the modules' bases in the module list just after.
2. Read the dump's exception record (the minidump's stream 6: the code, the faulting address, and the thread's registers in its context). An access violation reading a small or truncated address points at a bad pointer passed to the runtime.
3. Map the mod's frames: build once with `-C link-arg=/MAP` (same code, so the offsets hold), then find each frame's offset from the DLL's base in the map. Inlined closures carry their parent's name.
4. Disassemble the runtime function it died in from the game's `GameAssembly.dll` (its exports name the API functions): that's how the 32-bit GC handle crash was found (`native.md`).
5. A Godot game has no crash folder: Windows may keep a dump in `%LOCALAPPDATA%\CrashDumps`. A test copy of the DLL with a vectored exception handler (`AddVectoredExceptionHandler`) can ask `Engine.capture_script_backtraces()` for the script's line as it crashes.
6. Fix the cause, rebuild, copy, and check again. Keep scripts used for this in the scratchpad.

## Done when

Each changed action did what it says in the game, the user confirmed what replies can't show, and the README's "Checked in the game" says so.
