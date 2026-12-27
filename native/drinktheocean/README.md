# Tokio for Drink the Ocean

`version.dll`, a mod for [Drink the Ocean](https://store.steampowered.com/app/3498670/) (Fizzbox; Godot 4.7), game id `drinktheocean`. If you stream, start with [its page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/drink-the-ocean/); the install is in the [root README](../../README.md#install).

The mod takes the place of the game's crash reporter. While `version.dll` is there:

- **No scores go to Steam's leaderboards**, where a run that viewers helped would be unfair to everyone else. Achievements count as always, also when a viewer's event earned them.
- **The game sends its developer no crash reports.**
- **Viewers change the save for good**, and the game saves every five seconds. To go back to a save, copy the `saves` folder next to the exe first, with the game closed.

## When it answers what

- `busy`: the game is loading or paused, or a menu, the main menu or the shop is open. Also for a fourth kraken, a second `drink_or_lose`, a belly that's full already, or a sea with no room for another chest.
- `not_now`: anything that needs water once the ocean is empty; `sea_up` before the first sip; `steal_money`, `robbery` and `cash` without money; `thin_straw` for who has only that; `rescue` with nothing to end.
- `failed`: the script lacks something of the game's, likely after an update. The answer names it.

In a menu everything waits, clocks included. In the shop the game goes on, and so do its own boosts and `drink_or_lose`.

## Actions

Those with seconds last that long, and more seconds add to the same effect still running.

### The sea

| Action          | Amount  | What it does                                                                                                                                                  |
| --------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `treasure`      |         | A pelican drops a chest on the water, for the player to fetch                                                                                                 |
| `sea_down`      | percent | So much of the goal the player is on leaves the sea. It counts as drunk and pays as the water that helpers take. The last sip of the ocean stays the player's |
| `sea_up`        | percent | A wave gives the sea back so much of all they drank. Small ones close together share a wave                                                                   |
| `kraken`        |         | The show below                                                                                                                                                |
| `drink_or_lose` | percent | 60 seconds to drink an amount that fits what they have, or two waves take so much of all they drank and of their money (below)                                |
| `rescue`        |         | Ends all the trouble that runs, but a kraken                                                                                                                  |

**The kraken** is always the same show of some 20 seconds. A film camera shows it come out of the sea, with the controls locked for some 9 seconds. Its two waves give 25% of all the player ever drank back to the sea, bit by bit as they come closer, and throw the player up the beach. Then it spits ink on the screen, takes 10% of their money and goes. Up to three come up side by side.

**`drink_or_lose`** asks for 80% of what the player's own straw, belly and helpers could drink in that time, toilet trips included. What lent helpers or other viewers drink counts too. Tools and helpers are never at stake.

### Sips, the belly and money

| Action                      | Amount  | What it does                                        |
| --------------------------- | ------- | --------------------------------------------------- |
| `giant_sips`                | seconds | Sips three times as big                             |
| `lucky_sips`                | seconds | Every sip is a critical one                         |
| `bottomless`                | seconds | The belly never fills                               |
| `thin_straw`                | seconds | The game's first straw instead of what they hold    |
| `fill_belly`                |         | A full belly at once                                |
| `give_money`, `steal_money` | dollars | More or less money                                  |
| `cash`, `robbery`           | percent | The same, of what the player has                    |
| `toilet_jackpot`            |         | The jackpot of a lucky flush, worth 10% of the goal |
| `sale`                      | seconds | 30% off in the shop                                 |

### Helpers

`crab_lend`, `pelican_lend`, `camel_lend`, `robot_lend`, `pump_lend`, `whale_lend`, `vacuum_lend`, `tanker_lend`, `spout_lend`, `sun_lend`, `hole_lend`, `ufo_lend` and `multistraw_lend` each bring one of the game's 13 helpers for some seconds, with its viewer's name over it. `sea_horn` makes all helpers three times as fast, also for some seconds.

- Each gift brings one more, with its own time, up to six of a kind. One more after that adds to the one that would leave first.
- Each drinks 1% of the goal a second, as the goal was when it came. Nothing of it is saved.
- The camera shows each one arrive, unless a kraken or `drink_or_lose` is on: up to three in one film, with 8 seconds of play before the next.

### The player and the view

| Action                                                | Amount  | What it does                                                    |
| ----------------------------------------------------- | ------- | --------------------------------------------------------------- |
| `fast_walk`, `slow_walk`                              | seconds | 2.5 times the speed, or 40% of it                               |
| `high_jump`, `low_gravity`                            | seconds | Jumps five times as high, or three times with a slow fall       |
| `reverse_controls`, `reverse_look`                    | seconds | Every way, or the look, goes the other way                      |
| `freeze`, `slippery`, `jumping`                       | seconds | No walking or jumping, ice underfoot, or can't stop jumping     |
| `launch`, `push`, `spin`                              |         | 15 metres up, 8 to a random side, or two turns                  |
| `to_start`                                            |         | Back to where the player started from                           |
| `upside_down`, `dizzy`, `earthquake`, `tunnel_vision` | seconds | Turns the view over, sways it, shakes it, narrows it to a third |
| `blackout`                                            | seconds | Black fog: nothing shows a few metres away                      |

## On the screen

What viewers do shows in the game's own look, green for help and pink for trouble. What still runs has a line on the right, and the game's own list of boosts leaves those out. `drink_or_lose` has a big clock instead, with the litres so far.

## Checked in the game

On 2026-12-25 and 26, version 0.5.12, on a PC without a graphics card, with a stand-in for Tokio and then the real one, and the player saying what they saw:

- Every action ran in a freshly started game, in a row, and on the seabed of an empty ocean, where the 23 that need water are refused. Sent as Tokio does, all worked but four: `cash`, `fill_belly` and `toilet_jackpot` did their part only in a test copy of the DLL, with the same script, and `thin_straw` was refused to a player who has only that.
- Three krakens at once took a quarter each, only while their waves rolled. A lost `drink_or_lose` took exactly its share, and a won one nothing.
- The kraken, the waves and all 13 helpers work from the first goals to the last, where the bay is a ring of water around a temple and the kraken comes up smaller beside it.
- In the middle of a kraken: another save or starting over leaves nothing behind, it goes on through all four graphics qualities, and closing the game doesn't crash it.
- An event sent while the game starts, or in its main menu, waits until the beach. Viewers' names in Chinese, Cyrillic and emoji show.
- 23 frames a second with the mod and 22 without.

**Not checked:** a controller, a PC with a graphics card, and the game in other languages.
