# Tokio for How to Fish

`version.dll`, a mod for [How to Fish](https://store.steampowered.com/app/4001890/) (Dazed Games; Unity 6000.4, Mono), game id `howtofish`. If you stream, start with [its page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/how-to-fish/); the install is in the [root README](../../README.md#install).

**The game's folder:** Steam's `How to Fish` folder holds a second one with the same name, and the exe is in that one: `steamapps/common/How to Fish/How to Fish/How to Fish.exe`.

## Host or guest

Up to four people play together, and one hosts. The host's game decides on money, health, items, creatures and the boat, so those actions need the streamer to host, or to play alone. What happens to the streamer's own moves, view and hands works for a guest too. Each section below says which.

- The money, the boat and the island are everybody's, so the whole crew feels those.
- What viewers send counts as the player's: a boss they kill gives its trophy, new fish go in the journal, and Steam achievements unlock.

## When it answers what

- `not_in_game`: the main menu and the game's ending.
- `busy`: the player is dead (but for `revive`), the game is paused, a menu is open or an island loads. Also with another boss there, off the boat, with empty hands or the wrong thing in them, with nothing on the line, or with no other land nearby to teleport to. An action that moves the player makes them let go of the boat's wheel first.
- `not_now`: a guest's game, for what only the host's decides, and what can't be done at all, like a volcano on an island without one, a boss's health without a boss, or more health with all of it.

The game goes on in the background, so Tokio's **Test** works while you're in Tokio.

## Actions

Those with seconds last that long. More seconds add to the same effect still running, and they only go by while the player can act. Effects on the same thing multiply. Only percentages of a whole have a cap, 100.

### Fishing

| Action                    | Amount  | Guest | What it does                                                                                                                                |
| ------------------------- | ------- | ----- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| `fish_rain`               | count   | no    | Dead fish of the kinds the player's bait catches fall around them, 12 a second, one in ten a drip one. With 80 lying around, the rest waits |
| `quick_bites`, `no_bites` | seconds | no    | Something bites half a second after the bait sinks, or nothing does                                                                         |
| `shiny_fish`              | seconds | no    | Every fish that bites is a drip one                                                                                                         |
| `heavy_fish`              | seconds | no    | What bites weighs, and pays, four times as much                                                                                             |
| `fast_reel`, `slow_reel`  | seconds | yes   | The reel turns three times as fast, or a third                                                                                              |
| `line_snap`               |         | yes   | What hangs on the line gets away                                                                                                            |
| `give_bait`, `steal_bait` | count   | no    | More or less of the bait on the line. With the plain one there, it gives a random lure, or takes another bait the player has                |
| `cook_fish`, `burn_fish`  |         | no    | The fish in the player's hands, just as it sells best, or burnt and worth nothing                                                           |

### Money

All need the streamer to host.

| Action                      | Amount  | What it does                                                                |
| --------------------------- | ------- | --------------------------------------------------------------------------- |
| `give_money`, `steal_money` | dollars | More or less of the crew's money                                            |
| `cash`, `robbery`           | percent | The same, of what there is                                                  |
| `give_euros`, `steal_euros` | euros   | The same with the money of the euro island                                  |
| `double_pay`, `half_pay`    | seconds | What the player earns pays double, or half. What viewers give doesn't count |

### Weapons and tools

`<thing>` is `pistol`, `shotgun`, `smg`, `rifle`, `sniper`, `bow`, `knife`, `knuckles`, `rod`, `beer` or `dynamite`.

| Action                    | Amount  | Guest | What it does                                                                                                                                          |
| ------------------------- | ------- | ----- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `<thing>_give`            |         | no    | Into the player's hands, for good. What they held goes to a pocket, or to the ground when all are full                                                |
| `<thing>_lend`            | seconds | no    | The same until the time is up, wherever it is by then. It can't be sold, and one the player drops stays where it falls. All but `beer` and `dynamite` |
| `random_item`             |         | no    | Any of those, for good                                                                                                                                |
| `drop_items`              |         | no    | Everything the player carries falls around them                                                                                                       |
| `drop_item`, `throw_item` |         | yes   | What the player holds falls, or flies far away                                                                                                        |
| `random_tool`             |         | yes   | Something else out of the player's pockets                                                                                                            |
| `random_skin`             |         | yes   | Another look for what the player holds                                                                                                                |
| `ammo_full`, `ammo_empty` |         | yes   | A full or an empty magazine                                                                                                                           |
| `strong_hits`             | seconds | yes   | Shots, blades and fists do three times the damage                                                                                                     |
| `steady_aim`, `bad_aim`   | seconds | yes   | Shots go straight and don't kick the view, or go off by up to 14°                                                                                     |
| `strong_recoil`           | seconds | yes   | Each shot throws the player back                                                                                                                      |
| `tool_jam`                | seconds | yes   | The player's click does nothing: no shots, no hits, no reel                                                                                           |
| `bare_hands`              | seconds | yes   | Nothing stays in the player's hands                                                                                                                   |

### Health

All need the streamer to host.

| Action           | Amount  | What it does                                                                   |
| ---------------- | ------- | ------------------------------------------------------------------------------ |
| `heal`, `hurt`   | percent | More or less health, `hurt` down to death                                      |
| `feed`, `starve` | percent | More or less in the stomach                                                    |
| `poison`, `fire` |         | The game's own, which wear off by themselves: some 50 and 30 of the 100 health |
| `cleanse`        |         | Ends poison and fire                                                           |
| `invincible`     | seconds | Nothing hurts                                                                  |
| `kill`           |         | The game's real death                                                          |
| `revive`         |         | Up again right where they fell, with all they carry                            |

### Creatures and bosses

All need the streamer to host. Creatures come four a second. With 40 alive, gulls included, the rest waits, and only the last 40 dead ones stay. From 21 of a kind on, a line on the screen says how many are still to come.

| Action                                                | Amount  | What it does                                                                                       |
| ----------------------------------------------------- | ------- | -------------------------------------------------------------------------------------------------- |
| `piranhas`, `crabs`, `eels`, `drippers`, `angry_fish` | count   | Live ones around the player. `angry_fish` is any of ten kinds that bite                            |
| `giant_fish`, `tiny_fish`                             | count   | Angry fish three times as big, tougher and heavier, where the player looks, or a third of the size |
| `gulls`                                               | count   | Seagulls that snatch the fish lying around                                                         |
| `dynamite`                                            | count   | Lit, around the player                                                                             |
| `boss_heal`, `boss_hurt`                              | percent | More or less health for the boss that's there, of all it had                                       |

**A boss**, without an amount, is `old_pike`, `sunfish`, `blue_shark`, `tuna`, `goblin_shark`, `bowhead_whale`, `manta`, `albatross`, `giant_piranha`, `pufferfish`, `spider_crab` or `lava_whale`. It drops from the sky where the player looks. The game has one at a time, so the next waits, and each leaves by itself after some minutes.

### The boat and the islands

All need the streamer to host.

| Action                                  | Amount  | What it does                                                                      |
| --------------------------------------- | ------- | --------------------------------------------------------------------------------- |
| `boat_launch`, `boat_push`, `boat_spin` |         | The boat with the player on it: 8 m up, ahead, or twice around                    |
| `motor_off`                             | seconds | The boat's motor turns and does nothing                                           |
| `next_island`, `last_island`            |         | Everybody goes there, with what they carry. After the last island comes the first |
| `volcano`                               |         | It rumbles for 3 seconds and erupts. Only on the island that has one              |

### Moves and the view

All work for a guest too.

| Action                                                                     | Amount  | What it does                                                           |
| -------------------------------------------------------------------------- | ------- | ---------------------------------------------------------------------- |
| `fast_walk`, `slow_walk`, `high_jump`, `low_gravity`, `freeze`, `slippery` | seconds | The player's speed, jump, fall and grip                                |
| `reverse_controls`, `reverse_look`, `jumping`, `crouch`                    | seconds | Get in the way                                                         |
| `launch`, `push`, `spin`                                                   |         | Up, to a side, or around                                               |
| `teleport`, `to_start`                                                     |         | Somewhere else on the island, or where the game has players appear     |
| `slow_motion`, `fast_motion`                                               | seconds | The whole game, on the streamer's computer                             |
| `upside_down`, `tunnel_vision`, `dizzy`, `earthquake`, `blackout`, `fog`   | seconds | What the player sees                                                   |
| `sunset`                                                                   | seconds | The game's own, from its ending                                        |
| `hide_hud`                                                                 | seconds | No money, pockets or hearts on the screen. What viewers do still shows |

## On the screen

A counter shows how many fish of a rain are still to be sold, the ones to come included. While a boss is there, what viewers do moves under its health.

## Checked in the game

On 2026-12-27, version 1.1.3, playing alone on a PC without a graphics card, with a stand-in for Tokio and the player saying what they saw:

- Every action ran. The game's numbers for money, health, baits, damage, spread, the reel, the boat's speed and a boss's health were read back.
- Over an hour in one go, at 50 to 60 fps on the first island with the game held at 60. The mod takes some 0.1 ms a frame.
- 500 piranhas in one gift came in as they died. The test's island ran at 39 fps without them, 32 with 73 dead ones lying around, 24 with 44 alive too, and 36 after 120 piranhas and 40 sticks of dynamite with only the last 40 dead left.
- Three weapons lent at once all arrive, and leave when their time is up.
- All five islands, with a boss on the small first one and on the volcano's.
- The release build with the real Tokio, which found the game's folder and the mod: a fish rain from two followers, a lent rifle, a boss, a wave that a pause ended, and a blackout.

**Not checked:** that nothing bites during `no_bites`, other players in the game, as host or guest, and a controller. Of `<thing>_give` and `<thing>_lend`, only the pistol, the shotgun, the rifle, the bow, the rod and the beer ran.
