# Tokio for Ball Picker

`version.dll`, a native DLL for [BALL PICKER - Clean Up the Golf Yard](https://store.steampowered.com/app/5035380/) (Indie Souls Studio; Unity 6000.6, Mono, x64), built from this folder on the shared core (`native/core`). Game id `ballpicker`: it connects to `ws://<address>:37893/ballpicker` with the User-Agent `TokioBallPicker/<version>`. Its config is `TokioBallPicker.ini` and its log `TokioBallPicker.log`, both next to `BallPicker.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_ballpicker.dll` (the release ships it renamed). With the game closed, copy it next to `BallPicker.exe` as `version.dll`.

## How the native DLL runs

- **Loading:** `UnityPlayer.dll` imports `VERSION.dll`, so the game loads the one in its folder, as Playrooms does. The core passes Windows' 17 `version.dll` functions to the real one.
- **Starting:** the game runs on Mono (`MonoBleedingEdge\EmbedRuntime\mono-2.0-bdwgc.dll`), which Unity loads itself and reaches through `GetProcAddress`. The core points `UnityPlayer.dll`'s import of `GetProcAddress` at its own and hands Unity two wrappers:
  - `mono_jit_init_version`: calls Mono's, then loads Mono's embedding API (`mono_runtime_invoke`, `mono_class_from_name` and the rest) and notes the thread, Unity's main thread. Mono is up, but Unity hasn't loaded its assemblies yet.
  - `mono_runtime_invoke`: Unity calls into managed code only through it. On its first call on the main thread with `UnityEngine.Application` loaded, the core sets up: the log, the game's tick, the socket. After that it only passes calls on (Unity keeps the pointer).
- **The tick:** `start` subscribes a native function to `UnityEngine.Application.onBeforeRender`, which Unity raises on the main thread once a frame before it renders. The delegate comes from `Marshal.GetDelegateForFunctionPointer(tick, typeof(UnityAction))` and is held by a GC handle as well as by the event. Mono is only ever called from there and from the setup.
  - Chosen over a PlayerLoop system (whose `updateFunction` is a native pointer Unity calls each frame) because it's three managed calls: adding a system means copying `PlayerLoopSystem` structs with managed references into new arrays, which the collector must see.
  - The event runs every frame, the main menu and loading screens too, so the actions check for a game session themselves. A main thread that stalls (a load blocking it) leaves requests to the core's watchdog: `busy` within 60 s of the last frame, then `not_in_game`.
- **Managed objects:** Mono's collector is Boehm, like IL2CPP's: objects are used within the frame that got them, and kept across frames only through GC handles.

## Actions

Each one needs a game session: without a `GolfYard.Gameplay.GameSession` in the scene, or with its state at the main menu (`GameSession.get_State()` is `UiState.MainMenu`), it answers `not_in_game`. A session whose `Economy` isn't set up yet answers `busy`. Amounts are 1 to 100,000,000 dollars; the game caps the money itself (`Economy.MaxCents`).

| Action       | Amount  | What it does                                                 | Game call                                                                                                     |
| ------------ | ------- | ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| `money_give` | dollars | Gives that much money                                        | `GameSession.get_Economy()`, then `Economy.EarnCents(dollars × Economy.CentsPerDollar)`                       |
| `money_take` | dollars | Takes that much money, or all of it when the player has less | `Economy.get_Cents()`, then `Economy.TrySpendCents` with the smaller of the two; nothing to take answers `ok` |

## Checked in the game

Checked on 2026-12-20 against the game with a stand-in for Tokio:

- It loads on Mono: the log says `Tokio for Ball Picker 0.1.0.`, connects, and says `Ticking on the game's frames.` about 13 s after the game starts, from `Application.onBeforeRender`. No exceptions or thread errors in `Player.log`.
- In a session, `money_give` and `money_take` answered `ok`, 80 times in a row alternating $1 each way.
- At the main menu they answer `not_in_game`: there's no `GameSession` there at all, so the `UiState.MainMenu` reading after it hasn't been needed yet.
- Before the first tick, the watchdog answers `not_in_game` ("The game isn't running its frames").

Still to check: that the money on screen changes by the amounts (the replies only say the game took them), and `money_take` with more than the balance (it takes what's there; not tried on a real save, since it would empty it).
