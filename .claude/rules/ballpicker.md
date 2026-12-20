---
paths:
  - "native/ballpicker/**"
---

# Ball Picker

BALL PICKER - Clean Up the Golf Yard (Steam 5035380, `BallPicker.exe`; Unity 6000.6 on Mono). Its code is in `BallPicker_Data/Managed`: `GolfYard.dll` (most of the game), `GolfYard.UI.dll`, `Assembly-CSharp.dll`, `IndieSouls.Runtime.dll`. Plain .NET, so the dumper reads it as it is. `native/ballpicker/README.md` has each action's game call and what was checked in the game.

## What's decided

- The first version has four kinds of actions: money, ball chaos (a burst, emptying the bag, ball rains), player chaos (camera shake, spinning, teleporting, out of the cart, the cart recalled, flying for a while) and timed boosts (upgrades changed for N seconds) (the user's call). Each joins Tokio's `MOD_ACTIONS.ballpicker` only once it works in the game.
- It's released as `tokio-ballpicker-<version>.zip` holding `version.dll`, like every Unity game (the user's call).
- Money is in dollars: the game keeps cents (`Economy.CentsPerDollar`). `money_take` takes what's there when the amount is more than the balance.

## What the game offers

- It isn't Playrooms' studio (its `app.info` names Indie Souls Studio), so nothing of Playrooms' game code carries over. It has no Twitch integration, so there's no game notice naming the viewer.
- `GolfYard.Gameplay.GameSession` reaches everything: `get_Economy()`, `get_Bag()`, `get_Upgrades()`, `get_State()` (a `UiState`), and the fields `player` (`PlayerController`), `cart` (`CartController`), `sim` (`BallSimSystem`), `collector` and `toolBelt`.
- `UpgradeService.SetCheatOverride(id, value)` and `ClearCheatOverride(id)` change an upgrade until cleared, with ids in `UpgradeIds`: `WalkSpeed`, `BackPack`, `CollectRange`, `CollectSpeed`, `CollectAmount` and the rest.
- The balls are simulated on the GPU (`BallSimSystem`): adding some means reading the whole state back and uploading it with more, within the sim's capacity. That makes rains the riskiest action.

## Traps

- Unity calls the tick (`Application.onBeforeRender`) on every frame, menus and loading screens included, so each action checks for a session itself: none alive, or its state at `UiState.MainMenu`, answers `not_in_game`; a session still without its economy answers `busy`. Those two readings come from member names; confirm them in the game.
- The game reports crashes to its developers through Sentry, so a crash while testing a change reaches them. Test risky calls carefully.
