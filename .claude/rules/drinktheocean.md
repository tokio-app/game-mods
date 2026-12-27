---
paths:
  - "native/drinktheocean/**"
---

# Drink the Ocean

Drink the Ocean (Steam 3498670, `DrinkTheOcean.exe`; Godot 4.7.2 in a build of its own, a release one). `native/drinktheocean/README.md` has its actions and what was checked in the game. The mod is `src/mod.gd`; `src/game.rs` only lists the actions and calls it.

## What's decided

- The kraken is the dear one: always the same whole show, no time and no amount. Up to three side by side, a fourth waits. A smooth film with the player's camera locked, nothing written in its bars. Its two waves give back 25% of what was drunk, bit by bit while they roll. A rescue leaves it and its ink alone (all the user's calls).
- No countdown that restarts the save: the game saves every five seconds, so nothing would be lost. `drink_or_lose` came instead (the user's call).
- Water that comes back comes with a wave, for `sea_up` too (the user's call).
- Each gift brings a helper of its own, with its own time and its viewer's name, and the camera shows it arrive (the user's calls).
- The screen says what each event did, and what still runs with the seconds it has left (the user's call).
- Low gravity also jumps three times as high (the user's call).
- `keep_off_leaderboards` keeps scores off Steam by having the game think it sent unbeatable ones. Its board handles must stay as they are: at 0, GodotSteam uses the last board it found.
- Money and water go from cents to sextillions, so amounts are shares, of the goal or of what they have. Dollars are there beside them, as in the other games.

## How the game works

- **A release build of Godot takes the whole game down, with no error, when a typed variable or call meets null or something freed** (`var a: Array = null` too). So:
  - `NEEDS` and `EYE_NEEDS` list all that's used of the game, checked once at the start; a test in `game.rs` keeps them whole. A game update that renames something turns the mod off.
  - Nodes that may be gone are asked for with `is_instance_valid`, and the game's scene with `there()`: when it makes room for another (another save), it's out of the tree a frame before it's freed.
  - An error that isn't one of those ends the function: `run` then returned nothing, the DLL answers `failed`, and only the game's `logs/godot.log` says why.
- **The game makes some things on first use**, like the layer its coins fly on, so its own functions for them crash a freshly started game. Try each event right after a start. `spray_coins` is ours for that reason.
- "Drink another ocean" loads no scene, it only sets the numbers back. `Game.drunk` falling, but for our waves, is how the mod knows.
- **The sea is a round bay that shrinks:** its edge goes from 270 metres from the middle to 50, 44 metres lower down, and from about goal 28 on a temple stands out of the water there. `shore`, `on_beach`, `in_bay` and `on_rounds` place everything by that. `World.ground_y` is the ground; `terrain_y` is 0 everywhere.
- The game's kraken only looks out of the water, and its `surface_at` refuses less than 12 metres of it, which the last goals don't have: `call_kraken` sets its state itself.
- The game works the walking speed out on every step, lets nobody rise faster than a jump and brakes in the air: `carry` moves the player on top of that.
- With the shop open the game goes on (`input_enabled` is off, `paused` isn't), so `drink_or_lose` does too, or the player could sit it out there.
- `Game.add_boost` keeps the longer time; viewers' seconds add up, so the mod writes `Game.boosts` itself.
- It never saves in a menu. Only `thin_straw` turns its saving off (`set_saves`), since the tool in hand is saved.

## Traps

- Never put anything of ours into the game's own lists: `Helpers` looks up everything on them for good, and one that was gone crashed the game with the next. A lent helper is made with `_make` and moved by `tend`.
- A camera inside a wave sees nothing but foam: `over_waves` lifts it. Two waves are see-through things without an order: `render_priority` goes by distance.
- After a crash the game doesn't trust the graphics driver and starts on another one the next time (Direct3D 12, Vulkan, OpenGL). With the game closed, move `render_sessions/*.cfg` out of `%APPDATA%\Godot\app_userdata\Drink the Ocean`, and check `render.cfg` and `render_state.cfg` there.
- A test that jumps ahead in the game earns its achievements on the player's Steam account. Set `SteamBridge.ready_ok` and `Game.save_enabled` to false first, and close the game after.
- On a PC without a graphics card the game itself has two or three slow frames a second, without the mod too: measure against that.
