# Tokio for One Million Coins

`version.dll`, a mod for [One Million Coins](https://store.steampowered.com/app/5258340/) (OYU Games; Unity 6000.6, Mono). Its game id is `onemillioncoins`. For streamers there's [a page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/one-million-coins/), and the [root README](../../README.md) has the install.

Play in a save slot of its own: gifts change the run, and the game saves it.

## When it answers what

- `not_in_game`: the main menu, and a vault whose last coin is in the bank.
- `busy`: the game is paused, in a menu, on the lift or in the ending; `spill_bag` with an empty bag, or `fill_bag` with one more than half full; a move while one of the game's tools has you in the air.
- `not_now`: what this run can't do, like coins from an empty pile or an empty bank, another tool when you only have your hands, handing over a tool you have, or taking one you don't.

The game pauses itself when its window loses the focus. **Allow background play**, in its settings, keeps it and the actions going.

## Actions

Seconds add to the same effect still running. Different effects on the same thing multiply: `fast_walk` with `reverse_controls` is fast and backwards. The ones marked "Helps" count for the [leaderboards](#leaderboards).

### Coins

A vault holds exactly a million coins, and the game ends once all of them are in the bank. The mod never makes or loses one, only moves them.

| Action         | Amount | What it does                                                            |
| -------------- | ------ | ----------------------------------------------------------------------- |
| `coins`        | coins  | From the pile, where you look, to the bank: up to 5,000 a second. Helps |
| `coins_back`   | coins  | From the bank to a heap on the pile, where you look                     |
| `robbery`      | coins  | From the bank to the floor, in up to 5 piles around you                 |
| `fill_bag`     |        | Fills the bag from the pile. Helps                                      |
| `spill_bag`    |        | The bag bursts, and its coins are on the floor                          |
| `skill_points` | points | Points for the skill tree, up to what every skill costs. Helps          |

- `coins` has no limit but the pile. It leaves the last coin, which the game keeps for you to deliver.
- `coins_back` has no limit but the bank, counting the coins still flying in: the same amount sent both ways at once leaves the bank as it was. The skills you've learned stay.
- A big return comes in waves of 10,000 and lifts you as the pile rises. Where the coins would trap you, under a gallery or the platform by the machine, you go back to the start.
- Walking up to coins on the floor picks them up again.
- Coins still on their way when you leave the vault stay where they were.

### You and the view

| Action             | Amount  | What it does                                                                         |
| ------------------ | ------- | ------------------------------------------------------------------------------------ |
| `fast_walk`        | seconds | Twice the walking speed. Helps                                                       |
| `slow_walk`        | seconds | 40% of the walking speed                                                             |
| `reverse_controls` | seconds | Every direction is the opposite one, with the keys or a controller                   |
| `freeze`           | seconds | You can only look and dig                                                            |
| `high_jump`        | seconds | Jumps four times as high. Helps                                                      |
| `low_gravity`      | seconds | You fall slowly, at 30% of the usual gravity. Helps                                  |
| `jumping`          | seconds | You can't stop jumping                                                               |
| `slippery`         | seconds | Ice underfoot                                                                        |
| `super_collect`    | seconds | Five times the coins per grab, twice as fast and wider. Helps                        |
| `big_bag`          | seconds | Three times the bag. Coins over its own size stay in it afterwards. Helps            |
| `tiny_bag`         | seconds | A fifth of the bag. The coins in it stay, but no more fit                            |
| `upside_down`      | seconds | Turns the view over                                                                  |
| `tunnel_vision`    | seconds | Narrows the view to 25°                                                              |
| `dizzy`            | seconds | The view sways from side to side                                                     |
| `blackout`         | seconds | Black fog: nothing shows past 5 metres                                               |
| `earthquake`       | seconds | The view shakes and the coins around you slide                                       |
| `launch`           |         | Throws you up, about 8 metres                                                        |
| `push`             |         | Shoves you to a random side                                                          |
| `spin`             |         | Turns you around once. More add their turns                                          |
| `teleport`         |         | Somewhere else on the same floor, 5 to 25 metres away                                |
| `to_start`         |         | Back to where the run started, without the extra minute of the game's Unstuck. Helps |

### Tools

| Action        | Amount  | What it does                                         |
| ------------- | ------- | ---------------------------------------------------- |
| `random_tool` |         | Another of your tools in hand                        |
| `bare_hands`  | seconds | Takes your tool away and gives it back at the end    |
| `tool_jam`    | seconds | Nothing can be dug up                                |
| `<tool>_on`   |         | Hands it over until the vault is loaded again. Helps |
| `<tool>_off`  |         | Takes it away until the vault is loaded again        |
| `<tool>_lend` | seconds | Hands it over for a while. Helps                     |
| `<tool>_take` | seconds | Takes it away for a while                            |

- `shovel`, `magnet` and `pocket_bank`, which you can earn, have all four.
- `vacuum`, `tiny_magnet`, `winch`, `singularity`, `rake`, `railgun`, `drillvac`, `grenade`, `blunderbuss`, `stormfork`, `thumper`, `prism` and `transmitter` only have `_lend`: they're in the game's files, but this version never gives them. You reach them with the wheel.
- Some are very strong: by the game's own words, the thumper digs up to 82,000 coins in one blow.
- What a tool leaves in the vault goes with it: a standing pocket bank is packed, and a thrown grenade bursts, its coins on the floor around you.

### Leaderboards

- **Speedruns:** the first action that helps takes the run off them for good.
- **Lifetime coins (Collectors):** from the first `coins` or `fill_bag` on, the run's coins no longer count. What you banked before does.

Achievements aren't touched.

## Checked in the game

From 2026-12-24 to 2026-12-27, on One Million Coins 1.2.2:

- Every action ran, each within 60 ms, and what's sent during a pause ran after it.
- 500,000 coins went into the bank in about two minutes and came back in 50 waves, in about 15 s. The game's own check of the pile passed after every wave, and the save loaded with the same coins.
- `coins` stopped on a pause, when the action was turned off and when Tokio closed, with the real Tokio.
- 20,000 coins sent both ways at once left the bank as it was, and the skills stayed after `coins_back` emptied it, after a load too.
- The coins that came back lifted the player out of a pit. Under a gallery and the platform by the machine, they sent the player to the start once they closed them in, and not before.
- The lifetime coins kept what was banked before the first gift, and nothing after it.
- All 16 tools in hand at once, and none in the save. A lent pocket bank packed itself at the end, and a thrown grenade left its 1,200 coins on the floor, with every coin still adding up.
- The messages, the lines and the count of the coins on their way.
- The mod's answers about the player's tools, about 1,000 a frame, take under 0.1 ms.

**Not checked:** the last coin and the ending, the actions during a lift ride, and a controller.
