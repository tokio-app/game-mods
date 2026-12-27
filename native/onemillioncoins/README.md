# Tokio for One Million Coins

`version.dll`, a native DLL for [One Million Coins](https://store.steampowered.com/app/5258340/) (OYU Games; Unity 6000.6, Mono, x64), built from this folder on the shared core (`native/core`). Game id `onemillioncoins`: it connects to `ws://<address>:37893/onemillioncoins` with the User-Agent `TokioOneMillionCoins/<version>`. Its config is `TokioOneMillionCoins.ini` and its log `TokioOneMillionCoins.log`, both next to `One Million Coins.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_onemillioncoins.dll` (the release ships it renamed). With the game closed, copy it next to `One Million Coins.exe` as `version.dll`. Play in a save slot of its own: gifts change the run, and the game saves it.

It gets into the game as Ball Picker's does, through Mono and `BeforeRenderHelper` (`native/ballpicker/README.md`).

## What happens to the coins

A vault holds exactly a million coins, and the game ends once all of them are in the bank. The mod never makes or loses one, only moves them:

- **`coins` go from the pile into the bank.** They leave the pile where the player looks and fly to the nearest deposit machine, up to 5,000 a second. There's no limit but the pile: a big gift can bank everything but the last coin, which the game keeps for the player to deliver.
- **`coins_back` puts banked coins back into the pile.** The machine throws them out, and they land in a heap where the player looks, to be dug up again. There's no limit but the bank, counting the coins still flying in: the same amount sent both ways at once leaves the bank as it was. The skills already learned stay, with the points they cost.
- **A big return comes in waves of 10,000**, so the vault fills up over some seconds, and the player is lifted onto the coins that rise over their feet. Where the coins would trap them, under a gallery or the platform by the machine, they go back to the start.
- **Spilled and robbed coins stay on the floor**, as the game's own spilled gold. Walking up to a pile picks it up again.

Coins still on their way when the player leaves the vault stay where they were.

## The game's leaderboards

- **Speedruns:** the first action that helps takes the run off them for good, as the game's own test mode does (`RankingEligible`). Those are the ones marked "helps" below.
- **Lifetime coins (Collectors):** from the first `coins` or `fill_bag` on, the run's coins no longer count there. What the player banked before does.

The other actions leave both as they are. Achievements aren't touched.

## When it answers what

- `not_in_game`: the main menu, and a vault whose last coin is in the bank.
- `busy`, which Tokio sends again every second: the game is paused, in a menu, on the lift or in the ending; `spill_bag` with an empty bag, or `fill_bag` with one more than half full; a move while one of the game's tools has the player in the air.
- `not_now`: what this run can't do, like coins from an empty pile, any out of an empty bank, or another tool when the player only has their hands.

- `not_now` for the tools: one the player has already, or doesn't have to be taken away.

The game pauses itself when its window loses the focus. **Allow background play**, in its settings, keeps it going, and the actions with it.

## Actions

Seconds add to the same effect still running. Effects on the same thing multiply: `fast_walk` with `reverse_controls` is fast and backwards. `<tool>` is one of the tools below.

| Action             | Amount  | What it does                                                                         | Game call                                                                                             |
| ------------------ | ------- | ------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------- |
| `coins`            | coins   | Sends that many coins from the pile to the bank. Helps                               | `CoinFieldManager.ExtractWallCoins`, `GameProgressManager.BankWorldCoins`, `CosmeticCoinPool.FlyCoin` |
| `coins_back`       | coins   | Up to that many coins leave the bank and land on the pile                            | `GranularPileModel.ImportCounts`, `Money` and `CollectedCoins`                                        |
| `fill_bag`         |         | Fills the bag from the pile. Helps                                                   | `ReserveCarrySpace`, `ExtractWallCoins`, `CommitCarryReservation`                                     |
| `spill_bag`        |         | The bag bursts, and its coins are on the floor                                       | `ToolController.BurstSuction`, the vacuum's own                                                       |
| `robbery`          | coins   | Up to that many coins leave the bank, for up to 5 piles around the player            | `GameProgressManager.Money` and `_spills`                                                             |
| `skill_points`     | points  | Gives points for the skill tree, up to what every skill costs. Helps                 | `_legacySkillPointCredit`, which the game saves, then `RefreshSkillProgress`                          |
| `fast_walk`        | seconds | Twice the walking speed. Helps                                                       | `SkillBonuses.Movement`                                                                               |
| `slow_walk`        | seconds | 40% of the walking speed                                                             | The same                                                                                              |
| `reverse_controls` | seconds | Every direction is the opposite one, with the keys or a controller                   | The same, below zero                                                                                  |
| `freeze`           | seconds | The player can't walk or jump, only look and dig                                     | `Movement` and `Jump`                                                                                 |
| `high_jump`        | seconds | Jumps four times as high. Helps                                                      | `Jump`                                                                                                |
| `super_collect`    | seconds | Five times the coins per grab, twice as fast and wider, with every tool. Helps       | `ToolCoinGrowth`, `HandlingGrowth`, `HandRadiusGrowth`                                                |
| `big_bag`          | seconds | Three times the bag. Coins over its own size stay in it afterwards. Helps            | `CarryGrowth`                                                                                         |
| `tiny_bag`         | seconds | A fifth of the bag. The coins in it stay, but no more fit                            | The same                                                                                              |
| `low_gravity`      | seconds | Falls slowly, at 30% of the usual gravity. Helps                                     | `FirstPersonController._verticalVelocity`                                                             |
| `jumping`          | seconds | Can't stop jumping                                                                   | The same                                                                                              |
| `slippery`         | seconds | Ice underfoot                                                                        | `_toolImpulse`, the speed the game's tools give the player                                            |
| `bare_hands`       | seconds | Takes the tool away and gives it back at the end                                     | `ToolController.Select`                                                                               |
| `tool_jam`         | seconds | Nothing can be dug up                                                                | `ToolController._nextUseTime`                                                                         |
| `upside_down`      | seconds | Turns the view over                                                                  | The camera, turned just before each frame is drawn                                                    |
| `tunnel_vision`    | seconds | Narrows the view to 25°                                                              | `Camera.projectionMatrix`                                                                             |
| `dizzy`            | seconds | The view sways from side to side                                                     | The camera, as above                                                                                  |
| `blackout`         | seconds | Black fog: nothing shows past 5 metres                                               | `RenderSettings`' fog                                                                                 |
| `earthquake`       | seconds | The view shakes and the coins around the player slide                                | The camera, `GranularCoinPile.Agitate`                                                                |
| `launch`           |         | Throws the player up, about 8 metres                                                 | `_verticalVelocity`                                                                                   |
| `push`             |         | Shoves the player to a random side                                                   | `_toolImpulse`                                                                                        |
| `spin`             |         | Turns the player around once. More add their turns                                   | `Transform.Rotate`                                                                                    |
| `teleport`         |         | Somewhere else on the same floor, 5 to 25 metres away                                | `FirstPersonController.BlinkTo`                                                                       |
| `to_start`         |         | Back to where the run started, as the game's Unstuck without its extra minute. Helps | `FirstPersonController.ReturnToSpawn`                                                                 |
| `random_tool`      |         | Another of the player's tools in hand                                                | `ToolController.Select`                                                                               |
| `<tool>_on`        |         | Hands the tool over until the vault is loaded again. Helps                           | `GameProgressManager.OwnsItem`, answered by the mod                                                   |
| `<tool>_off`       |         | Takes it away until the vault is loaded again                                        | The same                                                                                              |
| `<tool>_lend`      | seconds | Hands it over for a while. Helps                                                     | The same                                                                                              |
| `<tool>_take`      | seconds | Takes it away for a while                                                            | The same                                                                                              |

## The tools

- `shovel`, `magnet` and `pocket_bank` are the ones a player can earn, and have all four actions.
- `vacuum`, `tiny_magnet`, `winch`, `singularity`, `rake`, `railgun`, `drillvac`, `grenade`, `blunderbuss`, `stormfork`, `thumper`, `prism` and `transmitter` are in the game, but this version never gives them. They only have `_lend`.
- None of it reaches the save: loading the vault gives the player the tools they earned.
- The game's tool bar has room for four. The others show after them, in the same look, for the player to reach with the wheel.
- What a tool leaves in the vault goes with it: a pocket bank that stands there is packed, and a thrown vacuum grenade bursts, its coins on the floor around the player.
- Some are very strong: by the game's own words, the seismic thumper digs up to 82,000 coins in one blow from high up.

## On the screen

What just happened shows at the top ("Ana (Rose): Blackout 10 s"), and what still runs at the right, with the seconds it has left. `coins` and `coins_back` count the coins still to move out of all that viewers sent, the ones waiting in Tokio too. It's in the font and colors of the game's own panels, and hides while the player can't act.

## Checked in the game

Checked on 2026-12-24 on One Million Coins 1.2.2, with a stand-in for Tokio and the player saying what they saw:

- It loads, connects, and says `Ticking on the game's frames.` 5 to 6 s later.
- Every action ran, each within 60 ms, and `Player.log` has no exception from them.
- 500,000 coins went into the bank in about two minutes and came back in 50 waves, in about 15 s. The game's own check of the pile (`ValidateInventory`) passed after every wave, and the save loaded with the same coins.
- The skills already learned stayed after `coins_back` emptied the bank, and after saving and loading.
- 20,000 `coins` and 20,000 `coins_back` sent at once left the bank as it was.
- The coins that came back lifted the player out of a pit. Under a gallery and under the platform by the machine, the player went back to the start once the coins closed them in, and not before: 5,000 back under a ceiling 2 metres up left them there.
- The lifetime coins kept what was banked before the first gift, and nothing after it.
- Three actions sent during a pause waited 14 s, and 25 s in another one, and ran as soon as the game went on.
- Tokio itself connects to it, and its Test waits while the game is in the background.

Checked on 2026-12-26 with the real Tokio and the shared core's `stop`: 12 actions, and 500,000 `coins` that stopped on a pause, when the action was turned off and when Tokio closed, by the bank's counter.

Checked on 2026-12-27 on One Million Coins 1.2.2, with a stand-in for Tokio and the player using the tools:

- All 16 tools in hand at once, with their models, and 17 places in the tool bar. The game's own books still had only what the player earned, and the saves too.
- Lent for 40 seconds, the pocket bank was placed and packed itself at the end. The gold winch filled a bag of 248 coins in 2 s.
- The vacuum grenade, thrown with G while the winch was in hand, took 1,200 coins. When its time was over, exactly those were on the floor, and the coins of the pile, the bag, the bank and the floor still added up.
- The messages, the lines and the count of the coins on their way ("326 / 12.000") show in the game's look.
- The mod's answers to `OwnsItem`, about 1,000 a frame, take under 0.1 ms.

Not checked: the last coin and the ending, the actions during a lift ride, and a controller.
