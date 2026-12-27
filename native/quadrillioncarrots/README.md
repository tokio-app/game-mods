# Tokio for Quadrillion Carrots

`version.dll`, a mod for [Quadrillion Carrots](https://store.steampowered.com/app/5152560/) (TryMyGames; Unity 6000.6, IL2CPP). Its game id is `quadrillioncarrots`. For streaming with it, see [its page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/quadrillion-carrots/); to install it, the [root README](../../README.md#install).

The game has one save, and gifts change it. Before you test, close the game and copy `%USERPROFILE%\AppData\LocalLow\OWN IT SOLUTIONS\Quadrillion Carrots\Game`.

## When it answers what

- `not_in_game`: the main menu, and while a save loads.
- `busy`: the game is paused, a menu is open or a scene is playing; `fill_bag` with a bag more than half full, or `burst_bag` with an empty one; a creature or a robot with no room around the player; `air_strike` under a roof.
- `not_now`: what this save can't do yet or here, like `carrots` without a selling point, a tool the player has already or doesn't have, or `random_tool` with only their hands.

The game goes on in the background, so Tokio's **Test** works while you're in Tokio.

## Actions

Seconds add to the same effect still running. Effects on the same thing multiply: `slow_walk` with `reverse_controls` is slow and backwards.

### Carrots and coins

| Action                      | Amount  | What it does                                                |
| --------------------------- | ------- | ----------------------------------------------------------- |
| `carrots`                   | carrots | To the nearest selling point, which pays for them           |
| `carrot_rain`               | carrots | New ones fall all over the field                            |
| `carrot_burst`              | carrots | New ones burst out around the player                        |
| `fill_bag`                  |         | From the field, with new ones for what it can't give        |
| `burst_bag`                 |         | The bag's carrots land around the player                    |
| `bag_up`, `bag_down`        | carrots | Room for so many more, or fewer, until a save is loaded     |
| `big_bag`, `tiny_bag`       | seconds | Five times the room, or a tenth of it                       |
| `give_coins`, `steal_coins` | coins   | So many more, or fewer                                      |
| `cash`, `robbery`           | percent | So much more of the player's coins, or so much of them gone |

- `carrots` takes the ones around the player first, then the loose ones up to 100 metres away, then the field's own. New ones make up what's missing, so a gift always arrives in full. Carrots have no cap.
- New carrots count for the field too. It stops counting at its total, and is finished then, with its reward.
- A big rain lasts 20 seconds, and one of over 40,000 carrots longer: some 2,000 a second is the most.
- Carrots from a rain or a burst stay on the ground, and in the save, until somebody picks them up. The ones that fall into the selling point are sold.
- The bag always has room for one carrot, and what's over its size stays in it.

### Tools and robots

| Action                       | Amount  | What it does                                                    |
| ---------------------------- | ------- | --------------------------------------------------------------- |
| `<tool>_on`                  |         | Puts the tool in the player's hands, until a save is loaded     |
| `<tool>_off`                 |         | Takes it away until then                                        |
| `<tool>_lend`, `<tool>_take` | seconds | The same, for a while                                           |
| `random_tool`                |         | Another of the player's tools in hand, or their bare hands      |
| `bare_hands`                 | seconds | Every tool leaves the bar, and the one in hand comes back after |
| `tool_jam`                   | seconds | No tool works, nor do the hands                                 |
| `robots`                     | count   | So many robots, half a second apart, until a save is loaded     |
| `robot_lend`                 | seconds | One more robot, with carrots to pack                            |

- `<tool>` is `fork`, `rake`, `vacuum`, `grenades`, `boomerang`, `air_strike` or `beacon`.
- Nothing of this is saved: once a save is loaded, the player has what they bought.
- A vacuum from viewers pulls planted carrots too, twice as hard as the player's hands. The game's own only takes loose ones.
- A beacon that's taken away leaves the field, and its robots go back to work.
- `robots` brings in turn a plucker, which pulls carrots, a collector, which packs loose ones into boxes, and a carrier, which sells them. They're new ones, not the broken ones the player can repair, and don't count in the player's statistics.
- A lent robot is a collector. It brings two new carrots for each of its seconds, up to 1,000, and sells what it carries as it leaves.

### Creatures, the player and the view

| Action                               | Amount  | What it does                                                                                                 |
| ------------------------------------ | ------- | ------------------------------------------------------------------------------------------------------------ |
| `exploding_carrot`                   | count   | They wake up nearby and run after the player until they blow up, 10 at a time                                |
| `mandrake`                           |         | Wakes up nearby, screams in the player's face and runs until it hides. Caught, it counts like the game's own |
| `air_strike`                         | count   | Planes bomb the ground the player stands on, 0.8 seconds apart                                               |
| `launch`, `push`                     |         | Throws the player up, or to a random side                                                                    |
| `bonk`                               |         | The game's own rake, stepped on                                                                              |
| `spin`                               |         | One turn around. More add their turns                                                                        |
| `teleport`, `to_start`               |         | Somewhere else in the field, or back to where the player started                                             |
| `fast_walk`, `slow_walk`             | seconds | 2.5 times the speed, or 40% of it                                                                            |
| `reverse_controls`, `reverse_look`   | seconds | The player walks, or looks, the other way                                                                    |
| `freeze`                             | seconds | No walking or jumping                                                                                        |
| `high_jump`                          | seconds | Five times as high                                                                                           |
| `low_gravity`                        | seconds | A fifth of the gravity, with jumps three times as high                                                       |
| `slippery`, `jumping`                | seconds | Ice underfoot; can't stop jumping                                                                            |
| `upside_down`, `dizzy`, `earthquake` | seconds | Turns the view over, sways it, shakes it                                                                     |
| `tunnel_vision`                      | seconds | Narrows the view to 35%                                                                                      |
| `blackout`                           | seconds | Black fog: nothing shows a few metres away                                                                   |

## On the screen

- **What just happened** goes in the game's own list of messages: "Ana (Rose): Blackout 10 s". Up to six at once, five seconds each. The game's font has no emoji and no Arabic, Thai or Hindi letters, so a viewer's name loses those.
- **What still runs** has a line in the game's own list of bonuses, with its seconds and a clock that empties. `carrots` has one with how many are still to be sold.
- **The carrots still to pick up** are one number at the top, like the game's own for the coins: "7,131 Carrots". It counts every rain and burst, what waits in Tokio included, but not a lent robot's carrots or the bag's. It moves down while the game shows its tutorial or a boss's health there, and starts from nothing when a save is loaded.

## Checked in the game

From 2026-12-24, on Quadrillion Carrots 3.5, to 2026-12-27, in a save at the start of the game, with a stand-in for Tokio and with the real one:

- Every action ran, with no exception in `Player.log`. After the timed ones, each number was the game's own again.
- 30,000 carrots to the selling point paid to the carrot, and 1,000 sent to a field with 5 left finished it.
- Frames per second on a PC without a graphics card: 31 before a rain, 17 with 5,500 carrots around the player, 12 with 30,000. The mod takes 0.3 ms of a frame with 34,000 on the ground.
- The robots packed and sold by themselves, and worked around the player's beacon. A lent one sold its carrots as it left.
- Each tool worked in the player's hands and was gone after a load, with nothing bought in the save. Exploding carrots and mandrakes left nothing in it either.
- The counter was right to the carrot through rains, bursts, sales, air strikes and a pause.
- Ten events in the same frame all ran, and the longest message Tokio can send fits on one line.
- `carrots` stopped on a pause and when its action was turned off, and a rain when Tokio closed.

**Not checked:** a controller, the later zones, robots the player repaired, and a plucker that came first.
