# Tokio for Drink the Ocean

`version.dll`, a native DLL for [Drink the Ocean](https://store.steampowered.com/app/3498670/) (Fizzbox; Godot 4.7, x64), built from this folder on the shared core (`native/core`). Game id `drinktheocean`: it connects to `ws://<address>:37893/drinktheocean` with the User-Agent `TokioDrinkTheOcean/<version>`. Its config is `TokioDrinkTheOcean.ini` and its log `TokioDrinkTheOcean.log`, both next to `DrinkTheOcean.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_drinktheocean.dll` (the release ships it renamed). With the game closed, copy it next to `DrinkTheOcean.exe` as `version.dll`. Viewers change the save for good, and the game saves every five seconds: copy its `saves` folder, next to the exe, first.

The game is made with Godot, so it gets in another way than the Unity games' (`native/core/src/godot.rs`): it takes the place of one of the engine's extensions, the crash reporter's (Sentry), which imports `version.dll`. What it does in the game is a script, `src/mod.gd`, which the DLL has the game compile and run as a node of its own beside the game's scene. An error in it shows in the game's log, `%APPDATA%\Godot\app_userdata\Drink the Ocean\logs\godot.log`.

## With the mod in the game

- **No scores go to Steam's leaderboards.** A run that viewers helped would be unfair to everyone else there. Achievements count as always, also when a viewer's event is what earned them.
- **The game sends its developer no crash reports**, since its crash reporter never starts.

Without `version.dll`, both are as before.

## The kraken

It's always the same show of some 20 seconds, with nothing to set:

1. A film camera shows it come out of the sea, for some 9 seconds with the controls locked. A wall of water leaves with it.
2. It slams its arms on the water, which sends off a second wave. The two give 25% of all the player ever drank back to the sea, a bit with every metre they come closer, and throw the player up the beach.
3. It spits ink on the screen, blows a fountain, takes 10% of the player's money and goes.

Another one comes up beside it, up to three, and a fourth waits. A rescue leaves them alone.

## The sea

- **`drink_or_lose`** gives the player 60 seconds to drink an amount that fits what they have: 80% of what their own straw, belly and helpers could in that time, toilet trips included. What lent helpers or other viewers drink counts too. If they don't make it, two waves take the percentage at stake of all they drank and of their money. Tools and helpers stay.
- **`sea_up`** sends a wave that gives the sea that percentage of all they drank back. Small ones close together share a wave.
- **`sea_down`** takes that percentage of the goal the player is on out of the sea. It counts as drunk and pays as the water that helpers take. The last sip of the ocean stays the player's.

## Lent helpers

Each gift brings one more, with its own time and its viewer's name over it, up to six of a kind; one more after that adds to the one that would leave first. It isn't one the player owns, so nothing of it is saved. Each drinks 1% of the goal a second, as the goal was when it came. The camera shows each one arrive, unless a kraken or `drink_or_lose` is on: up to three in one film, with 8 seconds of play before the next.

## What shows on the screen

- **What just happened** is a message in the game's own look: who, with what and what it did ("Ana (Rose): Blackout 10 s"), green for what helps and pink for trouble. Up to six at once, the newest on top, for five seconds each.
- **What still runs** has a line on the right: its name, how many there are, the seconds left and a badge that empties ("Kraken ×2 14 s"). The game's own list of boosts leaves out the ones that are here. `drink_or_lose` has a big clock instead, with the litres so far.
- The names are Tokio's, in the streamer's language.

## When it answers what

- `busy`, which Tokio sends again every second: the game is loading or paused, or a menu or the shop is open. The main menu is one, with the save loaded behind it. Also a fourth kraken, a second `drink_or_lose`, a belly that's full already, or a sea with no room for another chest.
- `not_now`: anything that needs water once the ocean is empty; `sea_up` before the first sip; `steal_money`, `robbery` and `cash` without money; `thin_straw` for who has only that; `rescue` with nothing to end.
- `failed`: the script lacks something of the game's, likely after an update. It checks all it uses at the start, and names what's missing.

In a menu everything waits, clocks included. In the shop the game itself goes on, so its own boosts and `drink_or_lose` do too.

## Actions

Seconds add to the same effect still running.

| Action                                                                                                                                                                                 | Amount  | What it does                                                                                                                                                                                               | Game call                                              |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `treasure`                                                                                                                                                                             |         | A pelican drops a chest on the water, for the player to fetch                                                                                                                                              | `Flotsam.send_pelican`                                 |
| `sea_down`                                                                                                                                                                             | percent | Water leaves the sea                                                                                                                                                                                       | `Game._take_water`                                     |
| `sea_up`                                                                                                                                                                               | percent | A wave brings water back                                                                                                                                                                                   | `Game.drunk`                                           |
| `kraken`                                                                                                                                                                               |         | The show above                                                                                                                                                                                             | The game's own kraken, which only looks (`kraken_eye`) |
| `drink_or_lose`                                                                                                                                                                        | percent | The minute above                                                                                                                                                                                           | `Game.drunk`, `Game._change_wallet`                    |
| `rescue`                                                                                                                                                                               |         | Ends all the trouble that runs, but a kraken                                                                                                                                                               |                                                        |
| `giant_sips`, `lucky_sips`, `bottomless`, `sale`, `sea_horn`                                                                                                                           | seconds | The game's own boosts: sips three times as big, every sip a critical one, a belly that never fills, 30% off in the shop, helpers three times as fast                                                       | `Game.boosts`                                          |
| `thin_straw`                                                                                                                                                                           | seconds | The game's first straw instead of what they hold                                                                                                                                                           | `Game.tool`, with the game's saving off                |
| `fill_belly`                                                                                                                                                                           |         | A full belly at once                                                                                                                                                                                       | `Game.belly`                                           |
| `give_money`, `steal_money`                                                                                                                                                            | dollars | So much more or less money                                                                                                                                                                                 | `Game.add_bonus`, `Game._change_wallet`                |
| `cash`, `robbery`                                                                                                                                                                      | percent | So much of the player's money more or less                                                                                                                                                                 | The same                                               |
| `toilet_jackpot`                                                                                                                                                                       |         | The jackpot of a lucky flush, worth 10% of the goal                                                                                                                                                        | `Game.add_bonus`, `UI._prize_pop`                      |
| `crab_lend`, `pelican_lend`, `camel_lend`, `robot_lend`, `pump_lend`, `whale_lend`, `vacuum_lend`, `tanker_lend`, `spout_lend`, `sun_lend`, `hole_lend`, `ufo_lend`, `multistraw_lend` | seconds | One of the game's 13 helpers                                                                                                                                                                               | `Helpers._make`                                        |
| `fast_walk`, `slow_walk`, `high_jump`, `low_gravity`, `reverse_controls`, `reverse_look`, `freeze`, `slippery`, `jumping`                                                              | seconds | 2.5 times the speed, 40% of it, five times as high, a third of the gravity with jumps three times as high, every way the other way, the look too, no walking or jumping, ice underfoot, can't stop jumping | The player's own numbers, and their keys               |
| `launch`, `push`, `spin`                                                                                                                                                               |         | 15 metres up, 8 to a random side, two turns                                                                                                                                                                | `Player.move_and_slide`, `Player.yaw`                  |
| `to_start`                                                                                                                                                                             |         | Back to where the player started from                                                                                                                                                                      | `Player.respawn`                                       |
| `upside_down`, `dizzy`, `earthquake`, `tunnel_vision`                                                                                                                                  | seconds | Turns the view over, sways it, shakes it, narrows it to a third                                                                                                                                            | The player's camera                                    |
| `blackout`                                                                                                                                                                             | seconds | Black fog: nothing shows a few metres away                                                                                                                                                                 | A sheet of ours before the camera                      |

## Checked in the game

Checked on 2026-12-25 on Drink the Ocean 0.5.12, on a PC without a graphics card, with the player saying what they saw:

- With this DLL, sent as Tokio does: 42 of the 49 actions worked, with viewers' names in Chinese, Cyrillic and emoji, and `thin_straw` was refused to a player who has only that. The other six (`treasure`, `sea_down`, `fill_belly`, `give_money`, `cash`, `toilet_jackpot`) ran with the same script in a test copy of the DLL. An event sent while the game started, and in its main menu, waited until the beach.
- Every action also ran in a freshly started game, in a row, and on the seabed of an empty ocean, where the 23 that need water are refused.
- Three krakens at once took 3,690 litres to 1,557, a quarter each, only while their waves rolled. A lost `drink_or_lose` took exactly its 10% of water and money, and a won one nothing.
- The kraken, the waves and all 13 helpers were tried from the first goals to the last, where the bay is a ring of water around a temple and the kraken comes up smaller beside it.
- In the middle of a kraken: loading another save and starting over left nothing behind (the controls, the view, the light and the saving were the game's own again), it went on through all four graphics qualities, and closing the game didn't crash it.
- The game ran at 23 frames a second with the mod in it and 22 without.

Checked on 2026-12-26 with the real Tokio and the shared core's `stop`, which has nothing to end here: 13 actions, `treasure`, `sea_down`, `give_money` and the kraken among them, one more after a pause, and the game closing without a crash. `fill_belly` waited, the belly being full.

Not checked: a controller, a PC with a graphics card, and the game in other languages.
