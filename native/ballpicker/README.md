# Tokio for Ball Picker

`version.dll`, a mod that lets a LIVE's viewers change [BALL PICKER - Clean Up the Golf Yard](https://store.steampowered.com/app/5035380/) (Indie Souls Studio; Unity 6000.6, Mono, x64). Its game id is `ballpicker`. Streamers have [a page on the website](https://tokio.ialfaro.com/docs/features/games/#ball-picker), and the install is in [the root README](../../README.md).

## When it answers what

- `not_in_game`: no save is loaded, or the game is at its main menu.
- `busy`: the save still loads, or the game is paused or plays its finale. Money doesn't wait for those two.
- `not_now`: there's nothing for the action to do, as the tables say.

## Actions

Amounts go from 1 to 100,000,000. The timed actions run on game time, so a pause holds them, and they end with the session. The same one again adds its seconds.

### Balls and money

| Action                     | Amount  | What it does                                                                                           |
| -------------------------- | ------- | ------------------------------------------------------------------------------------------------------ |
| `rain_balls`               | balls   | Real balls fall around the player, to be collected and paid as usual. `not_now` with none left to drop |
| `empty_bag`                |         | The bag's balls are lost: not paid, not dropped back on the field                                      |
| `super_collect`            | seconds | Picks balls up from three times as far, three times as many at once, four times as often               |
| `tiny_bag`                 | seconds | The bag holds a tenth. Balls already in it stay                                                        |
| `money_give`, `money_take` | dollars | Gives or takes money. Taking stops at $0                                                               |

Where the rain's balls come from:

- It moves plain balls from the last yards. When those run out, it brings back collected ones, which pay again.
- Golden and mossy balls, sand piles and anything within 30 m of the player stay.
- The yard they land in takes longer to finish. A finished one stays finished.
- Each ball falls once, so a rain ends after about 246,000 at most. Several rains add up. The game's pause holds them, and loading a save drops the rest.

### The player and the cart

| Action                   | Amount  | What it does                                                                              |
| ------------------------ | ------- | ----------------------------------------------------------------------------------------- |
| `teleport`               |         | The game's Unstuck: the player and the cart back to where they start                      |
| `cart_kick`              |         | Gets the player out of the cart. `not_now` when they aren't in it                         |
| `cart_recall`            |         | Sends the cart back to its start. `not_now` while the player is in it, or has no cart yet |
| `camera_shake`           | seconds | Shakes the camera                                                                         |
| `spin`                   |         | Turns the player once around in a second                                                  |
| `fly`                    | seconds | The game's fly mode, through walls. Off in the cart, and on again after it                |
| `fast_walk`, `slow_walk` | seconds | Walks twice as fast, or at 40% of the speed. Each replaces the other                      |

### Tools

`<tool>` is `sweeper`, `picker`, `vacuum` or `cart`. The save keeps what the player bought, whatever viewers do.

| Action                       | Amount  | What it does                                                          |
| ---------------------------- | ------- | --------------------------------------------------------------------- |
| `<tool>_on`, `<tool>_off`    |         | Hands the tool over, or takes it away, until the save is loaded again |
| `<tool>_lend`, `<tool>_take` | seconds | The same for a while                                                  |
| `bare_hands`                 | seconds | Only the hands. The cart stays                                        |
| `tool_jam`                   | seconds | Neither the tools nor the hands pick anything up                      |
| `random_tool`                |         | Another of the player's tools in hand                                 |

Handing over a tool the player has, or taking one they don't, answers `not_now`. Taking the cart gets the player out of it first.

## Checked in the game

From 2026-12-20 to 2026-12-27:

- Every action, with the player saying what they saw. At the main menu they answer `not_in_game`.
- A rain of 1,000,000 dropped the 232,511 balls the field had left and stopped. It took 14 minutes at about 7 frames a second on an Intel Iris Xe, and the game kept answering.
- With 752 balls to be had, a rain of 10,000 brought back all the collected ones and stopped. The money and the collected total stayed.
- After those, the saved field still had its 255,315 balls, and loaded again with them where they fell.
- With the real Tokio, a rain of 20,000 ended at once on a pause, when its action was turned off and when Tokio closed.
- With every tool handed over, the save had none as bought. The cart, confiscated while the player drove it, came back after 8 s.
- What's on the screen hides during a pause, and takes about 0.3 ms a frame.

**Not checked:** the `busy` answers during a pause and the finale, `slow_walk` replacing a running `fast_walk`, quitting to the menu with a timed action on, and `money_take` with more than the balance.
