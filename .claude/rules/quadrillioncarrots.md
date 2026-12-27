---
paths:
  - "native/quadrillioncarrots/**"
---

# Quadrillion Carrots

Quadrillion Carrots (Steam 5152560, `Quadrillion_Carrots.exe`; Unity 6000.6 on IL2CPP). `native/quadrillioncarrots/README.md` has its actions and what was checked in the game.

**The game ships an anti-cheat (Code Stage's ACTk) and an obfuscator, and encrypts its `global-metadata.dat`.** The mod decrypts nothing, leaves the anti-cheat on and writes protected numbers through the game's own setters (`set_Value`). If the anti-cheat ever objects to it, stop and tell the user.

## What's decided

- `carrots` go to the selling point, the ones lying around first, and new ones make up what's missing: a gift never falls short. There's no action that puts sold carrots back: the rain, all over the field, and the burst, at the player, bring new ones. No caps (all the user's calls).
- Coins by number and by percentage, an action each (the user's call).
- Viewers give and take the tools, the bag's room and robots, until the save is loaded again or for some seconds, and the tool bar shows it (the user's calls). Nothing of it is saved.
- Low gravity also jumps three times as high, and the blackout is as dark as black fog (the user's calls).
- The screen says what each event did, and what still runs with the seconds it has left (the user's call).
- The carrots still to pick up are on the core's counter, as Playrooms' balls are (the user's call): the rain's and the burst's only.
- A vacuum that viewers hand over pulls planted carrots, twice as hard as the hands (`PULLS`, the user's calls).
- A lent robot is a collector that brings its own carrots: the user saw one with nothing to collect stand there for its whole time.

## How the game works

- **The obfuscator gives most methods and helper classes another name with each update.** Fields, properties, Unity's messages and the movement library (ECM2) keep theirs. So a renamed class is reached through an object (`its!`), and a renamed method by what it takes (`taking!`), only when it's the one. After a game update, check that each `taking!` still finds one.
- `Game.World` is there during the main menu's background too; `<IsLoaded>` says a save is being played. The game saves every three minutes, and not when it closes.
- `Field._target` is how many of a field's carrots are sold. The number on the screen climbs to it by itself.
- **A new carrot has no number of its own:** its `PersistentId` is -1, out of a rain, a burst or a bag, also after the save is loaded. The ones that grew in a field keep theirs when they're pulled out. So `new_ones` tells viewers' carrots by it, in each of the four places the game may have them.
- Loose carrots land on rocks and ledges too, up to 20 metres over the ground. A patch's `RenderBounds` says how high its own go, its `Bounds` don't.
- The world makes new robots with the function its save uses, and they work once `Purchase` was called, which counts them as recruited unless `Statistics._isRecording` is off. A collector has nothing to do without a plucker's carrots, nor a carrier without a collector's boxes, so robots come in that order.
- A collector's search finds new loose carrots and not the ones a loaded save brought back. With none it stands for 15 seconds (`NoWorkGracePeriod`), then parks at a selling point, where the other two go at once.
- `HUDTools` makes its slots show what was bought each time the HUD comes back, as after a menu, so `tools::show` runs on every frame while viewers' tools are out.
- `BonusPanel` writes its `CanvasGroup`'s alpha only when its own bonuses come or go, so `hud.rs` writes it on every frame it has lines.
- `MessagePanel` 1 (`UIMessageType.Gameplay`) is made for one message: its `VerticalLayoutGroup` is off, so more lie on top of each other, and at `_maxDisplayCount` it drops the newest. `make_room` changes both, and lets the oldest leave.
- `_isUnlocked` says a tool was bought, and it's saved. Most tools in hand don't look at it; the beacon does, on every click. So ours is over it only while the game reads the player's pick and during each tool's own frame (`lend`, `take_back`).
- The save keeps its own lists by id (`WorldSave.ExplosiveCarrots`, `.Mandragoras`, `.Robots`, `.PurchasedRobots`), apart from the world's. Ours start with `tokio-` (`saved.rs`). The game doesn't bring our creatures back on load, but it does our robots, so `robots::forget` sends them away too.

## Traps

- The bag hands out a list with the field's id of each carrot; the selling point wants how many there are of each field. Given the list as it is, it counts carrots for fields they never grew in.
- The new carrots that make up a gift are sold in one go, so a `stop` comes too late for them.
- An air strike's bombs come in on a slant and hit walls nobody sees, 28 to 50 metres up around the fields. Ours fall straight down.
- A cooldown doesn't stop the vacuum: `tool_jam` switches the tools' components off.
- The movement library's gravity getter hands back the number times a scale the game raises in a fall. Read and write the field.
- The fog, the sun and the reflections come from the game's `EnvironmentLighting` on every frame, so Unity's `RenderSettings` change nothing.
- The mandrake's close-up camera is off in the game itself: `close_up` switches it on for its scream.
