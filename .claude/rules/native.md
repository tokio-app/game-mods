---
paths:
  - "native/core/**"
  - "native/*/src/lib.rs"
  - "native/Cargo.toml"
  - "native/.cargo/**"
---

# The native mods' DLLs

Everything here is about the Unity games, but for what says Godot: a Godot game shares the DLL, the socket and the request flow, not the runtime API.

## Loading

- **The DLL pins itself** (`stay_loaded`) before it hooks anything: Windows would unload it with whatever imported it, while the exe goes on calling the hooks and our threads run in it. Godot unloads its extensions as it closes, which crashed every time.
- UnityPlayer.dll imports `version.dll`, which isn't one of Windows' known DLLs, so the game loads the one in its own folder. `version_dll_exports!()` passes Windows' 17 functions on to the real one in the system folder, so each game crate must invoke it (through `main!`): the exports live in the game's own DLL. They have the numbers Windows' own have, for a program that asks by number, only while nothing else is exported: Rust exports every function it's told to name, so `main!` names `DllMain` in assembly.
- `DllMain` only patches UnityPlayer's `LoadLibrary` imports (`loader.rs`), and only in the game's exe (`Game.exe`): its crash handler loads the same folder's `version.dll`. Keep DllMain to that: it runs under Windows' loader lock, before UnityPlayer's own DllMain.
- UnityPlayer's import of `GetProcAddress` is taken at its first `LoadLibrary`, never in `DllMain`: BepInEx's loader (`winhttp.dll`) takes the same import in its own `DllMain` and finds it by the function's address, so with ours already there BepInEx never started. Ours calls what the import pointed at, BepInEx's hook included. Checked in PEAK with BepInEx 5; not yet in Playrooms, whose BepInEx 6 has the same loader.
- **IL2CPP:** the wrapper for `il2cpp_init` calls the real one and sets up right after, on the main thread, with the game's assemblies loaded.
- **Mono:** `mono_jit_init_version` only starts the runtime; Unity loads the assemblies later. So its wrapper loads the API and records the main thread, and setup waits for Unity's first `mono_runtime_invoke` on that thread once `UnityEngine.Application` resolves. Unity keeps the pointer it got, so that wrapper stays for good and only passes calls on after setup.
- **Mono's setup never uses `UnityEngine.Application`** (looking the class up is fine): BepInEx 5 starts the player's plugins in its static constructor, which would run right there, before the engine is ready. So `call_each_frame` registers with `BeforeRenderHelper`, all that `Application.onBeforeRender` does. Not a PlayerLoop system: adding one means copying structs with managed references into new arrays, which the collector must see.
- **Godot** (`godot.rs`): the engine is in the exe, and one of its extensions imports `version.dll` (in Drink the Ocean, Sentry's). `DllMain` points the exe's import of `GetProcAddress` at ours, and when Godot asks for that extension's entry point it gets `enter`. So the DLL takes that extension's place, with Godot's table of functions, and the extension never starts: take one the game checks for and does without, like a crash reporter. Setup runs at the first frame, and `frame` on every one, menus included (`register_main_loop_callbacks`, in Godot 4.5 and later).
- **A Godot game's mod is a script**: `start` has the game compile it and adds a node with it beside its scene (`Node::add`), and `run` calls it by name (`Node::call`). Its game's rule says what a script may never do in a release build.
- The C runtime is linked in (`+crt-static`): the game can't start at all when `version.dll` fails to load, and players may not have the VC++ runtime.
- Two cdylibs named `version` in one workspace overwrite each other's file, so each game's lib is `tokio_<game>` and the release renames it to `version.dll` (`releases.md`).

## The main thread

- Never call the runtime (IL2CPP or Mono) off the game's main thread. Both garbage collectors stop the game when a thread they don't know allocates ("Fatal error in GC: Collecting from unknown thread"). So the socket's threads never touch the runtime, nor a game or Unity type.
- Both collectors are Boehm: they don't move objects, and they scan the main thread's stack but not the DLL's heap. So managed pointers stay in locals within the frame that got them, and what's kept across frames is held through a GC handle (`Pin`). A raw pointer kept across frames is only compared, to tell a new shift's service from the last.
- `Pin` holds a `usize`. This IL2CPP's handles are pointers into its handle table, and a `u32` cut them in half: the first read after a jumpscare started crashed the game (`gchandle_get_target` masks the pointer to its 8 KB block). Mono's are pointers too: only its `mono_gchandle_*_v2` functions take them whole, and the ones without `_v2` crashed Ball Picker the same way.
- A panic is caught at each entry from the game (setup, `frame`, each request) and on the socket's thread; it never unwinds into the game.

## The runtime API

- `runtime::` is one API over both backends; game code and `unity.rs` don't know which runs. A function a backend lacks is added to both, behind the same signature.
- Lookups (`class!`, `method!`, `field!`) run once and keep their result, a missing one too: an action whose game call is gone answers `failed` with the name, and the rest keep working. So a lookup must never run before the game's assemblies are loaded, or its failure is kept for good.
- `Field::set` takes a value, or an `Obj` for a field of a reference type: both runtimes want that one itself, not its address (`by_reference`). An address there crashed PEAK as soon as the game read the field.
- `Field::inside` finds a field of a struct held in an object. Both runtimes count a struct's fields from the 16-byte header it has when boxed, which it hasn't there. Never read a game's whole struct into one of ours: the runtime copies all of it, over our stack if a game update made it bigger.
- **Never search the scene on every frame.** `FindAnyObjectByType` goes through every object there is: 4 ms in Playrooms, so 8 ms a frame while it rained. `unity::find_any` keeps what it found while it's there. `find_all` doesn't: only for an action.
- `connection::connected()` says whether Tokio is there now: a mod changes the game's own rules for a stream only then (PEAK's last minute).
- `Method::call` takes, per argument, the object for a reference type, a pointer to the value for a value type, and a pointer to the storage for `out` and `ref`. A value type comes back boxed. The game's exception comes back as its text (`failed`).
- Mono: `mono_string_new`, `mono_type_get_object` and `mono_object_new` take the domain; field lookups walk the parent classes by hand; "generic" is read from the method's full name.
- `Method::hook` has every call of a Mono method come to ours, and gives back where the game's own can still be called. It puts a jump over the start of the compiled code and moves what was there to a place of its own. It knows only the instructions Mono makes a method's frame with (`under_jump`), and fails on any other. Arguments come as in any Windows function, a struct over 8 bytes by its address. Mono inlines a method of under 20 bytes of IL, and those can't be hooked.
- Unity 6000.6 keeps a message's code (`Update`) from its first call: a hook on one put in later is never called, so they all go in at `start`.
- A game may ask a hooked method over a thousand times a frame (One Million Coins' `OwnsItem`): ours must answer without calling into the runtime.

## On the screen

- `notice.rs` keeps what Tokio calls each action and works out the lines for what still runs. `hud.rs` draws them with Unity's own UI, in the font and colors each game's `hud.rs` gives it (`Look`): what just happened at the top, what still runs at the right.
- Show only what the game doesn't show already, in few pieces that look like its own (the user's call). Ball Picker has no sign for the balls to collect because its counter already counts the viewers' ones.
- **A rain's line counts all that viewers sent** (the user's call), so the streamer knows how much is missing: what the mod still has (`Left::Count`), and what waits in Tokio (`waiting`). The mod says what it took with `notice::taken`. Tokio repeats a waiting step every second, so what it hasn't said for 3 s is forgotten.
- **The counter** (`COUNTER`) is one number for several actions, big at the top, with the word Tokio sends for it (`counts`): "1,497 Balls". Only what's missing, without the total (the user's call). Playrooms, Quadrillion Carrots and How to Fish have it, since none of them shows how many lie around.
- What comes while it's all hidden shows once it's back, if that's within a minute.
- A game with a list of its own for what still runs draws the lines there (Quadrillion Carrots), and hands `hud::draw` the rest.
- A line needs its action's id, as in the catalog, and `hud::tick` none of the game's objects to hide it all, as behind a menu.
- A viewer's name never reaches rich text whole (`plain`), and what a game's font can't draw is left out (`drawable`).
- An IL2CPP build leaves out what its game never calls, Unity's methods too (`Time.maximumDeltaTime`): check each new one in the game. Without `Canvas.set_renderMode`, a new canvas is a thing in the world, which nobody sees. The engine still has the function, so `over_the_screen` asks it by its name (`engine_call`).

## What viewers hand over

- `lent.rs` is every game's rule for tools (`_on`, `_off`, `_lend`, `_take`): handed over or taken away until the save is loaded again, or for some seconds, after which the player has what they had. More seconds of the same add up.
- It never reaches the save: what the player bought or earned stays as it is (the user's call). So a game's own books aren't written. The mod answers for them, or corrects the game right after it asked.

## Requests and timings (a contract with Tokio's timeouts)

- `jobs::frame` runs every queued request, then the game's `tick`. The tick source decides when actions can run at all: Playrooms' ticks only during a shift, Ball Picker's on every frame, so Ball Picker's `run` answers `not_in_game` itself outside a session.
- **What takes more than a frame needs a limit and a `stop`.** An action answers once it's queued, so from then on only the mod can end it: in Playrooms, a rain of 1.8 million balls fell for the rest of a LIVE. The game's `stop` drops all of it; a mod whose actions are done at once has an empty one (PEAK, Drink the Ocean).
- Tokio fails a step with no answer after 10 s, so work that waited over 9 s (`MAX_WAIT`) answers `failed` and never runs late.
- With no tick for 1 s (`NO_SHIFT_AFTER`), the watchdog answers a request itself: `busy` within 60 s of the last tick (`LOADING_FOR`: nothing ticks while the next shift loads), else `not_in_game`.
- Tokio sends a step answered `busy` again with no time limit, one queue per action, and nothing is dropped for a busy game (the user's call). So answer it only for what clears by itself soon (a scare playing, dying, loading, the game's own busy check).

## The marker (a contract with Tokio)

- `main!` embeds `TokioMod/<id>/<version>`, ended by a NUL (`marker!`), in a `#[used]` static, also passed through `black_box` in DllMain so LTO keeps it. Tokio reads an installed `version.dll` for it to know its version and to never take another mod's `version.dll` for its own; it reads the version up to the first byte that can't be in one, so the NUL keeps the linker's next bytes out of it (`../tokio`'s `.claude/rules/mod-installs.md`). The release workflow refuses a DLL without it. The version is the crate's, digits and dots only (a test checks it).
