# Tokio for Shred a Billion

`version.dll`, a native DLL for [SHRED A BILLION](https://store.steampowered.com/app/5472080/) (Light Triad Games; Unity 6000.0, IL2CPP, x64), built from this folder on the shared core (`native/core`). Game id `shredabillion`: it connects to `ws://<address>:37893/shredabillion` with the User-Agent `TokioShredABillion/<version>`. Its config is `TokioShredABillion.ini` and its log `TokioShredABillion.log`, both next to `ShredABillion.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_shredabillion.dll` (the release ships it renamed). With the game closed, copy it next to `ShredABillion.exe` as `version.dll`. Play in a stream run (**Play with TikTok**, then **Play**) or in a save slot of its own: gifts change the run, and the game saves it.

It gets into the game as Playrooms' does, through IL2CPP (`native/playrooms/README.md`), and ticks on two methods Unity calls on every frame: the Steam driver's `Update`, menus included, and the stats' `LateUpdate`, once the game has placed the camera.

The game also has a TikTok mode of its own, fed by TikFinity or by its webhook. The mod doesn't use it or need it.

## What happens to the money

A vault holds a billion bills, and the mod only moves them:

- **`bills` go from the pile to the shredder**, which pays the player at once. They leave the pile where the player looks, and a big gift goes on at other places: one place has some 40 million at most. When a level is empty the next floor opens by itself, and the rest waits for it.
- **`bills_back` throws bills out of the shredder** into the pile, where the player looks. The more there are, the wider they land.
- **`money_rain` pours bills from the ceiling** over the part of the pile nearest to where the player looks, never over the platform. The more there are the longer it rains, 4 to 20 seconds.
- Neither puts in more than was taken out: a full vault takes nothing, though it still rains.
- **A bag that bursts** (`spill_bag`) goes back into the pile around the player, from the platform too.

In co-op only the host's game holds the vault, so there the money and the vault's events answer `not_now` to a guest.

## The game's leaderboard

The first action that helps takes the run off it for good, by the game's own mark for a run its developer cheated in (`RunData.dev`). Those are the ones marked "helps" below. Achievements aren't touched.

## When it answers what

- `not_in_game`: the title screen, and while a vault loads.
- `busy`, which Tokio sends again every second: the game is paused, in a menu or in a scene; the player is down already; another of the vault's events is on; a boost bill is out already; `spill_bag` with an empty bag, or `fill_bag` with one more than half full.
- `not_now`: what this run can't do, like more money in a full vault, a tool the player has already or doesn't have, or another tool when they only have their hands.

The game goes on in the background, so Tokio's Test works while the streamer is in Tokio.

## Actions

Seconds add to the same effect still running. Effects on the same thing multiply: `slow_walk` with `reverse_controls` is slow and backwards.

| Action                                                                                                       | Amount  | What it does                                                                                                                                                                    | Game call                                                            |
| ------------------------------------------------------------------------------------------------------------ | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| `bills`                                                                                                      | bills   | From the pile to the shredder. Helps                                                                                                                                            | `MoneyPile.Take`, `DepositService.ShredNow`, `ToolService.LaunchArc` |
| `bills_back`                                                                                                 | bills   | Out of the shredder into the pile                                                                                                                                               | `StreamActions.Put`                                                  |
| `money_rain`                                                                                                 | bills   | From the ceiling into the pile                                                                                                                                                  | `FlyingItemPool.LaunchBallistic`, `StreamActions.Put`                |
| `avalanche`                                                                                                  | bills   | The game's own avalanche                                                                                                                                                        | `StreamActions.Avalanche`                                            |
| `fill_bag`                                                                                                   |         | Fills the bag from the pile. Helps                                                                                                                                              | `ToolService.Collect`                                                |
| `spill_bag`                                                                                                  |         | The bag bursts, and the tools jam for 2 seconds                                                                                                                                 | `ToolService.EmptyBag`, `StreamActions.Put`                          |
| `cash`                                                                                                       | percent | So much more of the player's dollars. Helps                                                                                                                                     | `EconomyService.Add`                                                 |
| `robbery`                                                                                                    | percent | So much of the player's dollars gone                                                                                                                                            | `EconomyService.TrySpend`                                            |
| `points`, `levels`                                                                                           | count   | Proficiency points, or levels, which bring them. Help                                                                                                                           | `DevCheats.AddPoints`, `AddLevels`                                   |
| `double_money`, `double_speed`, `golden_touch`, `time_warp`, `frenzy`                                        | seconds | The game's own boosts, at its own strength. Help                                                                                                                                | `BoostService.Activate`                                              |
| `boost_bill`                                                                                                 |         | One of the game's boost bills appears nearby, to be caught. Helps                                                                                                               | `BoostService.DevSpawnOrb`                                           |
| `overdrive`, `golden_minute`, `flash_sale`                                                                   | seconds | The vault's own events: a faster shredder, bills worth more, a sale. Help                                                                                                       | `VaultEventService.TriggerFor`                                       |
| `golden_pallet`, `jackpot_crate`                                                                             |         | The vault's own treasure hunts. Help                                                                                                                                            | `VaultEventService.Trigger`                                          |
| `jam`                                                                                                        | seconds | The shredder takes nothing                                                                                                                                                      | `StreamActions.Jam`                                                  |
| `<gear>_on`                                                                                                  |         | Hands it to the player until the vault is loaded again: `bucket`, `shovel`, `vacuum`, `jetpack`, or four `drones`. Helps                                                        | `StatService._unlocks`, `DroneCount`                                 |
| `<gear>_off`                                                                                                 |         | Takes it away until then. What the player bought is theirs again after a load                                                                                                   | The same                                                             |
| `<gear>_lend`                                                                                                | seconds | Hands it over for a while. Helps                                                                                                                                                | The same                                                             |
| `<gear>_take`                                                                                                | seconds | Takes it away for a while                                                                                                                                                       | The same                                                             |
| `launch`                                                                                                     |         | Throws the player up                                                                                                                                                            | `CoopFun.ThrowSelf`, a friend's shove in co-op                       |
| `push`                                                                                                       |         | Shoves the player to a random side                                                                                                                                              | The same                                                             |
| `knock_down`                                                                                                 | seconds | On the floor                                                                                                                                                                    | The same                                                             |
| `spin`                                                                                                       |         | Turns the player around once. More add their turns                                                                                                                              | `PlayerController.AddLook`                                           |
| `teleport`                                                                                                   |         | Somewhere else on the money                                                                                                                                                     | `PlayerController.Teleport`                                          |
| `to_start`                                                                                                   |         | Back to the platform                                                                                                                                                            | `PlayerController.Respawn`                                           |
| `random_tool`                                                                                                |         | Another of the player's tools in hand                                                                                                                                           | `ToolService.Select`                                                 |
| `bare_hands`                                                                                                 | seconds | Takes the tool out of their hands and gives it back at the end                                                                                                                  | The same                                                             |
| `tool_jam`                                                                                                   | seconds | Nothing can be picked up, with the button held too                                                                                                                              | `ToolService.ClaimPrimaryPress`                                      |
| `super_collect`                                                                                              | seconds | Five times the money per grab, and faster, with every tool. Helps                                                                                                               | `StatService._values`                                                |
| `big_bag`                                                                                                    | seconds | Five times the bag. Money over its own size stays in it afterwards. Helps                                                                                                       | The same                                                             |
| `tiny_bag`                                                                                                   | seconds | A tenth of the bag. The money in it stays, but no more fits                                                                                                                     | The same                                                             |
| `fly`                                                                                                        | seconds | The player's own fly mode, without a jetpack. Helps                                                                                                                             | `PlayerController.Flying`                                            |
| `slow_walk`, `reverse_controls`, `reverse_look`, `freeze`, `high_jump`, `low_gravity`, `slippery`, `jumping` | seconds | 40% of the speed, every way the other way, the look too, no walking or jumping, five times as high (helps), a quarter of the gravity (helps), ice underfoot, can't stop jumping | The `PlayerController`'s own numbers                                 |
| `upside_down`, `dizzy`, `earthquake`                                                                         | seconds | Turns the view over, sways it, shakes it                                                                                                                                        | The camera, turned once the game has placed it                       |
| `tunnel_vision`                                                                                              | seconds | Narrows the view to 30%                                                                                                                                                         | `PlayerController.baseFov`                                           |
| `blackout`                                                                                                   | seconds | Black fog: nothing shows past 5 metres                                                                                                                                          | `RenderSettings`' fog                                                |

## On the screen

What just happened shows under the money counter ("Ana (Rose): Blackout 10 s"), and what still runs at the right, with the seconds it has left. It's in the game's font and colors, and hides while a menu is open. The game shows its own boosts and events, and the money, so those have no line of ours.

Checked on 2026-12-27 on a run in the vault, with a stand-in for Tokio: the messages, the lines, the upgrades menu, and the gear lent and taken. The vacuum left on time, and the bucket came back into the player's hand. It takes 0.1 ms a frame, and `Player.log` has no exception.

## Checked in the game

Checked on 2026-12-24 on SHRED A BILLION 1.0.26, in a stream run unless it says otherwise, with a stand-in for Tokio and the player saying what they saw:

- Every action ran, most within 2 ms, the slowest in 17, and `Player.log` has no exception from them. After the timed ones each number was the game's own again.
- 100,000,000 bills went to the shredder in 6 s and back in 7, to the bill, and 2,000,000 rained down with the player on the platform. The game ran at 12 to 40 frames a second throughout, and 15 to 22 before, on a PC without a graphics card.
- 300,000,000 bills emptied the first level: its floor opened within 5 s, and the rest came out of the second.
- With the button held, the bag stopped growing while the tools were jammed, and with each tool taken away.
- A finished run is refused by the leaderboard's own rule (`RunMath.LeaderboardEligible`) after an action that helps, and isn't before.
- In a normal run too, a new one: ten of the actions, with the money back to the bill, a jam that ended by itself, and the run saved as one that got help.

Checked on 2026-12-26 with the real Tokio and the shared core's `stop`: 12 actions, and `bills` that stopped on a pause, when the action was turned off and when Tokio closed, by the vault's counter. A million bills out and back with a rain of two million on top left a full vault at exactly its billion.

Not checked: co-op as the host or a guest, the ending, and a controller.
