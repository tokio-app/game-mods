# Tokio for Shred a Billion

`version.dll`, a mod for [SHRED A BILLION](https://store.steampowered.com/app/5472080/) (Light Triad Games; Unity 6000.0, IL2CPP). Its game id is `shredabillion`. For streaming with it, see [its page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/shred-a-billion/); to install it, the [root README](../../README.md#install).

The game's own TikTok mode, fed by TikFinity or a webhook, isn't used or needed. Gifts change the run, and the game saves it: test in a stream run (**Play with TikTok**, then **Play**) or in a save slot of its own.

## When it answers what

- `not_in_game`: the title screen, and while a vault loads.
- `busy`: the game is paused, in a menu or in a scene; the player is down already; another of the vault's events is on; a boost bill is out already; `spill_bag` with an empty bag, or `fill_bag` with one more than half full.
- `not_now`: what this run can't do, like `bills_back` in a full vault, a tool the player has already or doesn't have, or another tool when they only have their hands. In co-op only the host's game holds the vault, so a guest gets it for the money and the vault's events.

The game goes on in the background, so Tokio's **Test** works while you're in Tokio.

## Actions

Seconds add to the same effect still running. Effects on the same thing multiply: `slow_walk` with `reverse_controls` is slow and backwards.

The first action marked "Helps" takes the run off the game's leaderboard for good. Achievements aren't touched.

### Money and the vault

| Action                                                                | Amount  | What it does                                                                         |
| --------------------------------------------------------------------- | ------- | ------------------------------------------------------------------------------------ |
| `bills`                                                               | bills   | From the pile to the shredder, which pays at once. Helps                             |
| `bills_back`                                                          | bills   | Out of the shredder into the pile, where the player looks                            |
| `money_rain`                                                          | bills   | From the ceiling into the pile, never over the platform                              |
| `avalanche`                                                           | bills   | The game's own avalanche                                                             |
| `fill_bag`                                                            |         | Fills the bag from the pile. Helps                                                   |
| `spill_bag`                                                           |         | The bag bursts into the pile, from the platform too, and the tools jam for 2 seconds |
| `cash`                                                                | percent | So much more of the player's dollars. Helps                                          |
| `robbery`                                                             | percent | So much of the player's dollars gone                                                 |
| `points`, `levels`                                                    | count   | Proficiency points, or levels, which bring them. Help                                |
| `double_money`, `double_speed`, `golden_touch`, `time_warp`, `frenzy` | seconds | The game's own boosts, at its own strength. Help                                     |
| `boost_bill`                                                          |         | One of the game's boost bills nearby, to be caught. Helps                            |
| `overdrive`, `golden_minute`, `flash_sale`                            | seconds | What's shredded pays more, what's picked up pays double, or upgrades cost less. Help |
| `golden_pallet`, `jackpot_crate`                                      |         | The vault's own treasure hunts. Help                                                 |
| `jam`                                                                 | seconds | The shredder takes nothing                                                           |

- A big `bills` goes on at other places of the pile. When a level is empty the next floor opens by itself, and the rest waits for it.
- `money_rain` falls near where the player looks, for 4 to 20 seconds: the more bills, the longer.
- The vault never gets more than its billion. A full one takes nothing, though it still rains.

### Gear

| Action          | Amount  | What it does                                               |
| --------------- | ------- | ---------------------------------------------------------- |
| `<gear>_on`     |         | Hands it to the player until a vault is loaded. Helps      |
| `<gear>_off`    |         | Takes it away until then                                   |
| `<gear>_lend`   | seconds | Hands it over for a while. Helps                           |
| `<gear>_take`   | seconds | Takes it away for a while                                  |
| `random_tool`   |         | Another of the player's tools in hand                      |
| `bare_hands`    | seconds | Takes the tool out of their hands, and gives it back after |
| `tool_jam`      | seconds | Nothing can be picked up, with the button held too         |
| `super_collect` | seconds | Five times the money per grab, and faster. Helps           |
| `big_bag`       | seconds | Five times the bag. What's in it stays afterwards. Helps   |
| `tiny_bag`      | seconds | A tenth of the bag. What's in it stays, but no more fits   |

`<gear>` is `bucket`, `shovel`, `vacuum`, `jetpack` or `drones` (four of them). Once a vault is loaded, the player has what they bought.

### The player and the view

| Action                               | Amount  | What it does                                             |
| ------------------------------------ | ------- | -------------------------------------------------------- |
| `launch`, `push`                     |         | Throws the player up, or to a random side                |
| `knock_down`                         | seconds | On the floor                                             |
| `spin`                               |         | One turn around. More add their turns                    |
| `teleport`, `to_start`               |         | Somewhere else on the money, or back to the platform     |
| `fly`                                | seconds | The game's own fly mode, without a jetpack. Helps        |
| `slow_walk`                          | seconds | 40% of the speed                                         |
| `reverse_controls`, `reverse_look`   | seconds | The player walks, or looks, the other way                |
| `freeze`                             | seconds | No walking or jumping                                    |
| `high_jump`, `low_gravity`           | seconds | Jumps five times as high; a quarter of the gravity. Help |
| `slippery`, `jumping`                | seconds | Ice underfoot; can't stop jumping                        |
| `upside_down`, `dizzy`, `earthquake` | seconds | Turns the view over, sways it, shakes it                 |
| `tunnel_vision`                      | seconds | Narrows the view to 30%                                  |
| `blackout`                           | seconds | Black fog: nothing shows past 5 metres                   |

## On the screen

What just happened shows under the money counter ("Ana (Rose): Blackout 10 s"), and what still runs at the right, with its seconds. The game shows its own boosts and events, and the money, so those have no line of ours.

## Checked in the game

From 2026-12-24, on SHRED A BILLION 1.0.26, to 2026-12-27, mostly in stream runs, with a stand-in for Tokio and with the real one:

- Every action ran, with no exception in `Player.log`. After the timed ones, each number was the game's own again.
- 100,000,000 bills went to the shredder and back, to the bill. 300,000,000 emptied the first level, and the rest came out of the second.
- Frames per second on a PC without a graphics card: 15 to 22 before, 12 to 40 while that money moved. The messages and lines take 0.1 ms a frame.
- A million bills out and back, with a rain of two million on top, left a full vault at exactly its billion.
- A finished run is refused by the leaderboard's own rule after an action that helps, and isn't before.
- Ten of the actions in a new normal run too, which was saved as one that got help.
- The gear lent and taken: the vacuum left on time, and the bucket came back into the player's hand.
- `bills` stopped on a pause, when its action was turned off and when Tokio closed.

**Not checked:** co-op as the host or a guest, the ending, and a controller.
