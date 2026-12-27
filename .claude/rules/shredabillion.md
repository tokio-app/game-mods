---
paths:
  - "native/shredabillion/**"
---

# Shred a Billion

SHRED A BILLION (Steam 5472080, `ShredABillion.exe`; Unity 6000.0 on IL2CPP). One developer, who updates it often. Its code is split into `Game.*` assemblies, each with its namespace. `native/shredabillion/README.md` has each action's game call and what was checked in the game.

## What's decided

- A mod, not the game's own webhook (the user's call: more control and feedback). The webhook (`http://127.0.0.1:<port>/live/<key>`) only passes a LIVE's events to the game's own rules, and answers ok to anything.
- The money works as One Million Coins' does (the user's call): `bills` from the pile to the shredder, `bills_back` into the pile. Neither has a cap.
- The money rain falls on the pile and stays there, never on the platform (the user's call).
- The bucket, the shovel, the vacuum, the jetpack and the drones have the four tool actions of `lent.rs` (the user's call): ours go over what the game worked out, never into the save.
- An action that helps sets `RunData.dev`, which `RunMath.LeaderboardEligible` refuses. The game's own `DevCheatUse.Mark()` doesn't reach the run. A new action that helps goes in `HELPS` (`game/mod.rs`).

- The messages are the core's, under the money counter, and not in the game's own feed: those are small and gone after 3 seconds (the user's call: "keep the bigger messages").

## How the game works

- `Game.Core.Services` is a registry of the game's parts by interface (`IPlayer`, `IMoneyPile`, `IToolService`…): `Scene::service`. It's one scene, title screen included, so `StreamSystem.TitleScreen()` tells the two apart.
- `UIManager.AnyOpen` covers its menus and `PlayerController.InputLocked` its scenes. It doesn't pause in the background.
- `StreamActions` holds the effects of the game's own TikTok mode, and is there in every run. It gives `SpotAwayFromPlayer`, `InVault` (over the money, off the walls and the platform), `Put` (into the pile) and `Jam`.
- `StreamSystem.Room()` is how many bills the vault still takes. The game never lets it hold more than its billion.
- `MoneyPile.Take` reaches some 40 million bills from one place, however wide its radius, so a big `bills` digs at several. A level that's empty opens the next floor a few seconds later, and a delivery waits for it (`TRIES`).
- `StatService` works out the player's numbers (`_values`, by `StatId`) and unlock keys (`_unlocks`) from what they bought, in its `LateUpdate` or when `Recalculate` is called, then raises `Changed`, which the tools and the player listen to. So the gear goes over it right after (`late_tick`), and a stat we change is ours only while it still holds what we wrote (`own`).
- The drones go by `StatId.DroneCount`: their key (`mech.drones`) changes nothing.

## Traps

- IL2CPP strips what the game doesn't use, Unity's methods too (`Time.maximumDeltaTime` and `Canvas.set_renderMode` are gone): check each new one in the game.
- The camera is placed in the player's `Update`. The view effects turn it in `late_tick`, and put it straight first when the game hasn't placed it since (`Turned`).
- `StreamActions.Jam` only ends if `Tick` is called, which the game does in its stream runs only: `events::tick` does it in every run.
- The flying bundles are 220 at most, the player's own included: the rain leaves some free (`SPARE`).
- An upgraded vacuum takes a whole bag's money back in a second, so `spill_bag` throws it far and jams the tools for a moment.
- The game names boosts it has no content for (AutoCollect, Flight, MagnetStorm), and an event that's never possible in this vault (GoldFever). A second vault is announced, with gold bars and a smelter: check every action again when it's out.
