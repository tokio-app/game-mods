---
paths:
  - "native/quadrillioncarrots/**"
---

# Quadrillion Carrots

Quadrillion Carrots (Steam 5152560, `Quadrillion_Carrots.exe`; Unity 6000.6 on IL2CPP). `native/quadrillioncarrots/README.md` has each action's game call and what was checked in the game.

## What's decided

- The carrots work as One Million Coins' coins do (the user's call): `carrots` from the field to the selling point, `carrots_back` onto the field. No caps, the rain included (the user's call).
- What the field can't give is made up with new carrots, and `carrot_rain` is all new ones (the user's call): a gift never falls short.
- Viewers switch the tools on and off, one action each, and the tool bar shows it (the user's calls). It lasts until the save is loaded again, and nothing of it is saved.
- Low gravity also jumps three times as high, and the blackout is as dark as black fog (the user's calls).
- **The game ships an anti-cheat (Code Stage's ACTk) and an obfuscator, and encrypts its `global-metadata.dat`.** The mod decrypts nothing, leaves the anti-cheat on and writes protected numbers through the game's own setters (`set_Value`). If the anti-cheat ever objects to it, stop and tell the user.

## How the game works

- **The obfuscator gives most methods and helper classes another name with each update.** Fields, properties, Unity's messages and the movement library (ECM2) keep theirs. So a renamed class is reached through an object (`its!`), and a renamed method by what it takes (`taking!`), only when it's the one. After a game update, check that each `taking!` still finds one.
- Unity 6000.6 keeps a message's code from its first call: a hook put in later is never called, so all five go in at `start`.
- `Game.World` is there during the main menu's background too; `<IsLoaded>` says a save is being played. The game saves every three minutes, and not when it closes.
- Loose carrots are drawn like planted ones, by chunks of 10 metres. Each has the id of the field it grew in, and a sale counts it there: `Field` stops at its `Total`. What falls into the selling point is sold.
- `Field._target` is how many are sold. `<Collected>` and `_collectedSmooth` climb to it by themselves and never come down, so `unsell` lowers all three and `redraw` raises `OnProgressChanged`.
- `_isUnlocked` says a tool was bought, and it's saved. Most tools in hand don't look at it; the beacon does, on every click. So ours is over it only while the game reads the player's pick and during each tool's own frame (`lend`, `take_back`).
- The save keeps its own lists of creatures by id (`WorldSave.ExplosiveCarrots`, `.Mandragoras`), apart from the world's. Ours start with `tokio-`, the game doesn't bring them back on load, and `forget` takes them out of both.

## Traps

- The bag hands out a list with the field's id of each carrot; the selling point wants how many there are of each field. Given the list as it is, it counts carrots for fields they never grew in.
- `Interact` and the bag's size bound what one pull takes: `pull` lifts both, and puts them back in the same frame.
- An air strike's bombs come in on a slant and hit walls nobody sees, 28 to 50 metres up around the fields. Ours fall straight down.
- A cooldown doesn't stop the vacuum: `tool_jam` switches the tools' components off.
- The movement library's gravity getter hands back the number times a scale the game raises in a fall. Read and write the field.
- The fog, the sun and the reflections come from the game's `EnvironmentLighting` on every frame, so Unity's `RenderSettings` change nothing.
- The mandrake's close-up camera is off in the game itself: `close_up` switches it on for its scream.
