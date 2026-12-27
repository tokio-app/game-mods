---
paths:
  - "native/ballpicker/**"
---

# Ball Picker

BALL PICKER - Clean Up the Golf Yard (Steam 5035380, `BallPicker.exe`; Unity 6000.6 on Mono). Its code is in `BallPicker_Data/Managed`: `GolfYard.dll` (most of the game), `GolfYard.UI.dll`, `Assembly-CSharp.dll`, `IndieSouls.Runtime.dll`. `native/ballpicker/README.md` has its actions and what was checked in the game.

## What's decided

- Four kinds of actions came first: money, ball chaos, player chaos and timed boosts (the user's call). Each joins Tokio's `MOD_ACTIONS.ballpicker` only once it works in the game.
- The ball rain is the main reason for this mod, and it drops real balls: moved from the last yards, then new ones in the places of collected balls. Both stay in the save. It has no cap: that's up to the streamer (the user's calls).
- Its three tools and the cart have the four tool actions, and there's a tool jam, bare hands and a random tool (the user's call: "just like in the other games").

## Waiting for the user

Built this way, not confirmed yet:

- A timed action sent while the same one runs adds its seconds (a spin, its turn): every gift counts and nothing waits. Another boost of the same upgrade replaces the running one. Seconds have no cap but the protocol's.
- Everything but money answers `busy` while the game is paused or plays its finale.
- `empty_bag` loses the bag's balls: not paid, not dropped back.

## What the game offers

- It isn't Playrooms' studio, so nothing of Playrooms' game code carries over, and it has no Twitch integration.
- `GolfYard.Gameplay.GameSession` reaches everything: the economy, the bag, the upgrades, the state, the player, the cart, the balls (`sim`) and the tools.
- `UpgradeService.SetCheatOverride(id, value)` and `ClearCheatOverride(id)` change an upgrade's effect until cleared, kept in memory only. The effect is absolute (metres per second, seconds between pickups, the bag's size), and the game puts it in place only in `GameSession.ApplyUpgradeEffects` (private). A boost's end also clears an override the player set themselves on the same upgrade.

## The ball rain

- **Never change how many balls the field's list holds** (255,315): with another number the game drops the saved field, the player's whole progress, and loads a fresh one (`BallSimSystem.LoadState`). `UploadState`, the game's own way to load balls, also resets the starting count and the collected counters.
- Never write a ball that may have been collected since it was read: it would come back twice. So each read gives only what's moved within about a second (`PER_READ`).
- Bringing collected balls back is safe: the game's checks look at how much its collected total grew, not at the ball count.
- `BallSimSystem.SandBurst` is no burst: it only digs balls out of sand piles, and does nothing on grass.
- The field is saved on quit. Back up the save (`%USERPROFILE%\AppData\LocalLow\Indie Souls Studio\`) before testing anything that writes balls.

## The tools

- `ToolBelt.OwnedMask` is what the player bought, and the game may save it at any moment: never write it. The game asks it when the player picks a tool, so `tools.rs` corrects the pick right after, in the same frame, and takes back the message that they don't own it (`hush`).
- `ToolBeltViewModel.Apply` tells the tool bar which tools to show. The game calls it only when something changes, so the mod does while viewers have a say.
- The cart is the fourth yard's reward. It comes and goes with its GameObject, and the player leaves it first, through the game's own `Exit`.
- The game locks the tools itself in the cart (`ToolBelt.Locked`), so the jam's lock waits out a ride and only undoes its own.

## The screen

- It's drawn with NoesisGUI, whose fonts TextMeshPro can't use. The game's own (`Fredoka-Bold`) is in a `NoesisFont` as the file's bytes, which the mod writes to `%TEMP%\TokioBallPicker.ttf` for TextMeshPro to read.
- The messages start under the yard's sign, and the lines stay over the card the game shows for the picker.

## Traps

- The tick runs on every frame, menus and loading screens included, so each action checks for a session itself (`session`, `playing`). At the main menu there was no `GameSession` at all. Its other two readings, `UiState.MainMenu` and a session still without its economy, come from member names and weren't confirmed in the game.
- Only the pause stops time (`UiState.Paused`, and `Feedback` opened from it, set `Time.timeScale` to 0). The shop, settings, stats and the other menus keep it running, and actions run behind them.
- `GameSession.Unstuck` resumes a paused game (`ResumeGame`): that's one reason `teleport` waits out the pause. Its warp home skips a flying player, so the mod warps them itself.
- The fly is the game's developer noclip (`SetGodFly`): the player's collider is off, so they go through walls and the ground. When it ends they fall; the game's own fall rescue (`TickStuckRescue`) brings them home from under the map, but a player left inside a wall has to use the game's Unstuck. `SetGodFly(true)` does nothing in the cart, and getting in turns it off, so the mod turns it on again after.
- The finale shakes the camera (`FinaleDirector.ApplyShake`, the same `SetCameraShake`) and moves the player: the shake, the spin and the fly step aside during it.
- `UpgradeIds` are `const` strings, which the game compiles into its calls, and Mono's `mono_field_static_get_value` may not hand back a string constant. So the mod writes the ids itself and checks each with `UpgradeService.Has`: one gone after an update answers `failed`.
- `collect_speed` is a cooldown: lower is faster, and the collector divides by it, so a boost never sets it to 0. The range in use is `max(config's, the effect)`, so `super_collect` starts from `get_CollectRangeEffective`.
- The game reports crashes to its developers through Sentry, so a crash while testing a change reaches them. Test risky calls carefully.
