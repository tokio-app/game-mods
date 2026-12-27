---
paths:
  - "native/howtofish/**"
---

# How to Fish

How to Fish (Steam 4001890, `How to Fish.exe`; Unity 6000.4 on Mono, FishNet for up to four players). Its code is in `How to Fish_Data/Managed/Assembly-CSharp.dll`, all of it in the global namespace (`field!("", "Player", …)`). `native/howtofish/README.md` has each action's game call and what was checked in the game.

## What's decided

- A lent thing the player drops stays where it falls, and lending it again only adds seconds: "if the player drop it, that is on them, no returns" (the user's call). Its loan goes on, and ends with the thing.
- What viewers give, lend and send is the game's own thing, so it counts for the journal and the achievements.
- No amount has a cap (the user's standing call for every game). Tokio lets 100 million through, so nothing is made ahead of time: `fish_rain` waits at 80 lying around, and `world.rs` at 40 alive (`MOST`), each action's wave in its turn, but not dynamite. Of the ones it sent, the last 40 to die stay: the game never clears a dead creature until the island goes, and each is a networked body with bones.
- Bosses drop from 10 m up where the player looks: the fish among them swim, and nobody saw one that came up in the water.

## How the game works

- The host's game decides nearly everything: check `me.hosting()` before what it keeps (`SyncVar`s), and before spawning. A `ServerRpc` (`Server.*`) runs a moment later, on the next tick. Two of them in one frame that build on each other lose the second: that's why `hands.rs` does what `BuyItem` does itself.
- To spawn: `Instantiate` one of `GameInfo`'s originals, get it ready, then `Server.Spawn`. The numbers in `THINGS`, `CREATURES` and `BOSSES` are the game's own ids, which its saves keep.
- `BossManager.Boss` is one at a time, and the game looks after its health bar, its music and its time.
- Upgrades (`BulletUpgrade`, `SharpnessUpgrade`, `WishboneUpgrade`) are plain objects each thing has its own copy of. `tuned.rs` changes a number there while an effect runs, and puts it back when the thing is put away or the effect ends.
- The game doesn't stop for its menus. `clock()` is real seconds that only go by while the player can act, and every effect steps aside meanwhile (`On::default()`).
- `DazedCommands` are the developers' chat commands, off for players. Call what they call, and never turn cheats on.

## Traps

- `Player._camera` is a component whose transform never turns. Which way the player looks is `Me::looks` (`GameInfo.CurCamera`).
- `Player.transform` stays at the origin: the body is `Player._transform` (`Me::at`).
- A lent thing's worth is multiplied by `LENT_WORTH`, not by 0: it's saved with the thing, and after the game was closed in the middle of a loan it's how the mod knows the thing in the player's pocket is its own.
- The physics take 100 steps a second, and the player's own gravity comes on top of Unity's (`FALL`).
- A creature picked up goes back to its own size: the game resets its scale.
- `Creature.OnStartServer` gives a random weight only to one that has exactly 1: a weight set before the spawn stays.
- Its Spanish names are Mexico's (`es-MX`): Tokio's Spanish uses them (a drip creature is "de lujo").
