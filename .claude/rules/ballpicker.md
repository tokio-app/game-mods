---
paths:
  - "native/ballpicker/**"
---

# Ball Picker

BALL PICKER - Clean Up the Golf Yard (Steam 5035380, `BallPicker.exe`; Unity 6000.6 on Mono). Its code is in `BallPicker_Data/Managed`: `GolfYard.dll` (most of the game), `GolfYard.UI.dll`, `Assembly-CSharp.dll`, `IndieSouls.Runtime.dll`. Plain .NET, so the dumper reads it as it is, IL included (`--il`). `native/ballpicker/README.md` has each action's game call and what was checked in the game.

## What's decided

- The first version has four kinds of actions: money, ball chaos (a ball rain, emptying the bag), player chaos (camera shake, spinning, teleporting, out of the cart, the cart recalled, flying for a while) and timed boosts (upgrades changed for N seconds) (the user's call). Each joins Tokio's `MOD_ACTIONS.ballpicker` only once it works in the game.
- It's released as `tokio-ballpicker-<version>.zip` holding `version.dll`, like every native mod (the user's call).
- The ball rain is the main reason for this mod, and it drops real balls: moved from the last yards, then new ones in the places of collected balls. Both stay in the save. It has no cap: that's up to the streamer (the user's calls).
- Its three tools and the cart have the four tool actions, and there's a tool jam, bare hands and a random tool (the user's call: "just like in the other games").
- Money is in dollars: the game keeps cents (`Economy.CentsPerDollar`). `money_take` takes what's there when the amount is more than the balance.

## Waiting for the user

Built this way, not confirmed yet:

- A timed action sent while the same one runs adds its seconds (a spin, its turn): every gift counts and nothing waits. Another boost of the same upgrade (`fast_walk` during `slow_walk`) replaces the running one. Seconds have no cap but the protocol's.
- Everything but money answers `busy` while the game is paused or plays its finale, so Tokio's queue holds it until then.
- `empty_bag` loses the bag's balls: not paid, not dropped back.

## What the game offers

- It isn't Playrooms' studio (its `app.info` names Indie Souls Studio), so nothing of Playrooms' game code carries over. It has no Twitch integration, so there's no game notice naming the viewer.
- `GolfYard.Gameplay.GameSession` reaches everything: `get_Economy()`, `get_Bag()`, `get_Upgrades()`, `get_State()` (a `UiState`), and the fields `player` (`PlayerController`), `cart` (`CartController`), `sim` (`BallSimSystem`), `collector` and `toolBelt`.
- `UpgradeService.SetCheatOverride(id, value)` and `ClearCheatOverride(id)` change an upgrade's effect until cleared, kept in memory only. The effect is absolute (metres per second, seconds between pickups, the bag's size), and the game puts it in place only in `GameSession.ApplyUpgradeEffects` (private), which its own cheat menu calls after the override.

## The tools

- `ToolBelt.OwnedMask` is what the player bought, and the game may save it at any moment: never write it. The game asks it when the player picks a tool, so `tools.rs` corrects the pick right after, in the same frame, and takes back the message that they don't own it (`hush`).
- `ToolBeltViewModel.Apply` tells the tool bar which tools to show. The game calls it only when something changes, so the mod does while viewers have a say.
- The cart is the fourth yard's reward. It comes and goes with its GameObject, and the player leaves it first, through the game's own `Exit`.
- The game locks the tools itself in the cart (`ToolBelt.Locked`), so the jam's lock waits out a ride and only undoes its own.

## The screen

- It's drawn with NoesisGUI, whose fonts TextMeshPro can't use. The game's own (`Fredoka-Bold`) is in a `NoesisFont` as the file's bytes, which the mod writes to `%TEMP%\TokioBallPicker.ttf` for TextMeshPro to read.
- The messages start under the yard's sign, and the lines stay over the card the game shows for the picker.

## Traps

- Unity calls the tick (`unity::call_each_frame`) on every frame, menus and loading screens included, so each action checks for a session itself: none alive, or its state at `UiState.MainMenu`, answers `not_in_game`; a session still without its economy answers `busy`. Those two readings come from member names; confirm them in the game.
- Only the pause stops time (`UiState.Paused`, and `Feedback` opened from it, set `Time.timeScale` to 0). The shop, settings, stats and the other menus keep it running, and actions run behind them.
- `GameSession.Unstuck` resumes a paused game (`ResumeGame`): that's one reason `teleport` waits out the pause. Its warp home skips a flying player, so the mod warps them itself.
- The fly is the game's developer noclip (`SetGodFly`): the player's collider is off, so they go through walls and the ground. When it ends they fall; the game's own fall rescue (`TickStuckRescue`) brings them home from under the map, but a player left inside a wall has to use the game's Unstuck. `SetGodFly(true)` does nothing in the cart, and getting in turns it off, so the mod turns it on again after.
- The finale shakes the camera (`FinaleDirector.ApplyShake`, the same `SetCameraShake`) and moves the player: the shake, the spin and the fly step aside during it.
- `UpgradeIds` are `const` strings, which the game compiles into its calls, and Mono's `mono_field_static_get_value` may not hand back a string constant. So the mod writes the ids (`walk_speed`, `collect_range`, `collect_speed`, `collect_amount`, `backpack`) and checks each with `UpgradeService.Has`: one gone after an update answers `failed`.
- `collect_speed` is a cooldown: lower is faster, and the collector divides by it, so a boost never sets it to 0. The range in use is `max(config's, the effect)`, so `super_collect` starts from `get_CollectRangeEffective`.
- Never change how many balls the field's list holds (the game then drops the saved field and loads a fresh one, `BallSimSystem.LoadState`), and never write one that may have been collected since it was read: it would come back twice, and the field is saved on quit. Back up the save (`%USERPROFILE%\AppData\LocalLow\Indie Souls Studio\`) before testing anything that writes balls.
- `BallSimSystem.SandBurst` only digs balls out of sand piles: on grass it does nothing.
- The game reports crashes to its developers through Sentry, so a crash while testing a change reaches them. Test risky calls carefully.
