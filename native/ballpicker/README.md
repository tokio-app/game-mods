# Tokio for Ball Picker

`version.dll`, a native DLL for [BALL PICKER - Clean Up the Golf Yard](https://store.steampowered.com/app/5035380/) (Indie Souls Studio; Unity 6000.6, Mono, x64), built from this folder on the shared core (`native/core`). Game id `ballpicker`: it connects to `ws://<address>:37893/ballpicker` with the User-Agent `TokioBallPicker/<version>`. Its config is `TokioBallPicker.ini` and its log `TokioBallPicker.log`, both next to `BallPicker.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_ballpicker.dll` (the release ships it renamed). With the game closed, copy it next to `BallPicker.exe` as `version.dll`.

## How the native DLL runs

- **Loading:** `UnityPlayer.dll` imports `VERSION.dll`, so the game loads the one in its folder, as Playrooms does. The core passes Windows' 17 `version.dll` functions to the real one.
- **Starting:** the game runs on Mono (`MonoBleedingEdge\EmbedRuntime\mono-2.0-bdwgc.dll`), which Unity loads itself and reaches through `GetProcAddress`. The core points `UnityPlayer.dll`'s import of `GetProcAddress` at its own and hands Unity two wrappers:
  - `mono_jit_init_version`: calls Mono's, then loads Mono's embedding API (`mono_runtime_invoke`, `mono_class_from_name` and the rest) and notes the thread, Unity's main thread. Mono is up, but Unity hasn't loaded its assemblies yet.
  - `mono_runtime_invoke`: Unity calls into managed code only through it. On its first call on the main thread with `UnityEngine.Application` loaded, the core sets up: the log, the game's tick, the socket. After that it only passes calls on (Unity keeps the pointer).
- **The tick:** `start` registers a native function with `UnityEngine.BeforeRenderHelper`, as `Application.onBeforeRender` does, and Unity calls it on the main thread once a frame before it renders. The delegate comes from `Marshal.GetDelegateForFunctionPointer(tick, typeof(UnityAction))` and is held by a GC handle as well as by the helper. Mono is only ever called from there and from the setup.
  - Chosen over a PlayerLoop system (whose `updateFunction` is a native pointer Unity calls each frame) because it's three managed calls: adding a system means copying `PlayerLoopSystem` structs with managed references into new arrays, which the collector must see.
  - The event runs every frame, the main menu and loading screens too, so the actions check for a game session themselves. A main thread that stalls (a load blocking it) leaves requests to the core's watchdog: `busy` within 60 s of the last frame, then `not_in_game`.
- **Managed objects:** Mono's collector is Boehm, like IL2CPP's: objects are used within the frame that got them, and kept across frames only through GC handles.

## Actions

Each one needs a game session: without a `GolfYard.Gameplay.GameSession` in the scene, or with its state at the main menu (`GameSession.get_State()` is `UiState.MainMenu`), it answers `not_in_game`. A session whose `Economy` isn't set up yet answers `busy`. All but money also answer `busy` while the game is paused (`Time.timeScale` 0) or plays its finale (`UiState.Finale`): both end by themselves, and Tokio sends the action again until then. Amounts are 1 to 100,000,000: dollars for money, seconds for the timed actions. The game caps the money itself (`Economy.MaxCents`).

| Action          | Amount  | What it does                                                                                                                                           | Game call                                                                                                                                                                      |
| --------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `money_give`    | dollars | Gives that much money                                                                                                                                  | `GameSession.get_Economy()`, then `Economy.EarnCents(dollars × Economy.CentsPerDollar)`                                                                                        |
| `money_take`    | dollars | Takes that much money, or all of it when the player has less                                                                                           | `Economy.get_Cents()`, then `Economy.TrySpendCents` with the smaller of the two; nothing to take answers `ok`                                                                  |
| `rain_balls`    | balls   | Drops that many real balls around the player, to be collected and paid as usual. `not_now` when the field has none left to drop                        | `BallSimSystem.ReadbackAllSync()`, then for each ball `GraphicsBuffer.SetData(balls, i, i, 1)` on `BallSimCore.get_Balls()`, and `ForceGateOpen(1)` (below)                    |
| `empty_bag`     |         | Empties the bag: its balls are lost, neither paid nor dropped back on the field. The bag on screen shows 0                                             | `GameSession.get_Bag()`, then `Bag.Clear()` (raises `Bag.Changed`, which the HUD follows)                                                                                      |
| `teleport`      |         | The game's Unstuck: out of the cart, the player back where the session started, the cart back to its start, with the game's "unstuck" notice           | `GameSession.Unstuck()`; a flying player, whom it leaves in place, also gets `PlayerController.WarpTo(_playerHomePos)` and `SetLookDirection(_playerHomeYaw, 0)`               |
| `cart_kick`     |         | Gets the player out of the cart, where the game's own exit puts them. `not_now` when they aren't in it or have no cart yet                             | `CartController.Exit()` on `GameSession.cart`, when `get_IsDriving()`                                                                                                          |
| `cart_recall`   |         | Sends the cart back to its start, with the game's notice and sound. `not_now` while the player is in it (the game refuses then too) or has no cart yet | `GameSession.RecallCart()`                                                                                                                                                     |
| `camera_shake`  | seconds | Shakes the camera, a wobble within 2°                                                                                                                  | `PlayerController.SetCameraShake(euler)` each frame, then `(0, 0, 0)`                                                                                                          |
| `spin`          |         | Turns the player once around in a second; the mouse still works meanwhile                                                                              | `PlayerController.SetLookDirection(LookYaw + step, LookPitch)` each frame                                                                                                      |
| `fly`           | seconds | The game's fly mode: WASD, jump to rise, crouch to sink, through walls. Off in the cart, and on again after it                                         | `PlayerController.SetGodFly(true)`, then `false`                                                                                                                               |
| `fast_walk`     | seconds | Walks twice as fast                                                                                                                                    | `UpgradeService.SetCheatOverride("walk_speed", 2 × GetEffect)`, then `GameSession.ApplyUpgradeEffects()`; at the end `ClearCheatOverride` and `ApplyUpgradeEffects` again      |
| `slow_walk`     | seconds | Walks at 40% of the speed                                                                                                                              | The same, with 0.4 ×                                                                                                                                                           |
| `super_collect` | seconds | Picks balls up from three times as far, three times as many at once, four times as often                                                               | The same for `collect_range` (3 × the range in use, `get_CollectRangeEffective`), `collect_amount` (3 ×) and `collect_speed` (the seconds between pickups, ÷ 4, at least 0.05) |
| `tiny_bag`      | seconds | The bag holds a tenth (at least 1); balls already in it stay, and it's just full until the end                                                         | The same for `backpack`, 0.1 ×                                                                                                                                                 |

- **Timed actions** (`camera_shake`, `fly`, the boosts): the same one sent while it runs adds its seconds; a spin adds its turn. Another boost of the same upgrade (a fast walk during a slow one) replaces the running one. They run on game time (`Time.time`), so the pause holds them, and each ends on time, or early when the session ends: at its main menu they're undone, and a session that's gone takes them with it. During the finale the shake and the spin wait, and the fly turns off until it's over.
- **The boosts** use the game's cheat overrides, which it keeps only in memory (`UpgradeService.ExportLevels` saves the levels, not the overrides). Each starts from what the upgrade gives at that moment and ends by clearing its overrides, which also clears one the player set themselves on the same upgrade.
- **The ball rain** never makes the field's list longer. The game loads a saved field only when its number of balls is the one it ships with (255,315), and otherwise starts a fresh field: one ball more would undo the player's whole progress. `UploadState`, the game's own way to load balls, also resets the starting count and the collected counters.
  - It takes plain balls at rest on open ground, the last yard's first and from the top of its heaps. Golden and mossy balls, sand piles and anything within 30 m of the player stay.
  - When the field has too few, it makes new plain balls in the places of collected ones, so a clean yard still gets its rain. Those can be collected and paid again. The game's collected total only grows, and its checks look at how much it grew, not at the ball count.
  - They fall within 5 m of the player from 6–10 m up, inside the fences, 40 a frame, each counting for the yard it lands in. That yard takes longer to finish; a finished one stays finished.
  - There's no cap (the user's call, as in Playrooms): a rain ends when every ball it may take has fallen once, about 246,000 in any save. Several rains add up. A pause, a load or the main menu holds them.
  - Each read of the field gives the next 2,000 balls, moved within a second or so: one collected in between would come back.

## Checked in the game

Checked on 2026-12-20 against the game with a stand-in for Tokio:

- It loads on Mono: the log says `Tokio for Ball Picker 0.1.0.`, connects, and says `Ticking on the game's frames.` about 13 s after the game starts, from `Application.onBeforeRender`. No exceptions or thread errors in `Player.log`.
- In a session, `money_give` and `money_take` answered `ok`, 80 times in a row alternating $1 each way.
- At the main menu they answer `not_in_game`: there's no `GameSession` there at all, so the `UiState.MainMenu` reading after it hasn't been needed yet.
- Before the first tick, the watchdog answers `not_in_game` ("The game isn't running its frames").

Checked on 2026-12-22 on the open field, with the player saying what they saw:

- `fast_walk`, `slow_walk`, `tiny_bag`, `super_collect`, `camera_shake` (two add their seconds), `spin`, `fly`, `teleport`, `empty_bag`, `cart_kick` and `cart_recall`, which answers `not_now` without a cart and while the player is in it. The cart is the fourth yard's reward.
- `rain_balls` with 50, 1,000 and 10,000: they fall, stay and look right. 1,000,000 dropped the 232,511 the field had left and stopped. It took 14 minutes, about 7 frames a second on an Intel Iris Xe at 98%; the game kept running and answering.
- After those, the saved field still had 255,315 balls, the collected ones included: none lost, none twice.
- That save loads again with the balls where they fell.
- `rain_balls` with 10,000 and only 752 to be had brought back all 205 collected balls and stopped: the save had no empty place left, and the collected total and the money stayed.

Checked on 2026-12-26 with the real Tokio and the shared core's `stop`: every action ran, the cart's two answering `not_now` without a cart. A rain of 20,000 balls ended at once on a pause, when its action was turned off and when Tokio closed, 16,000 to 18,000 balls short by the mod's log.

Left out: a burst with the sim's own `SandBurst`. It only digs balls out of sand piles, and does nothing on grass.

Not checked: the `busy` answers while paused and during the finale, `slow_walk` replacing a running `fast_walk`, quitting to the menu with a timed action on, and `money_take` with more than the balance.
