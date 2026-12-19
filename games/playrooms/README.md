# Tokio for Playrooms

`TokioPlayrooms.dll`, a BepInEx 6 plugin for [Playrooms](https://store.steampowered.com/app/5037510/) (Two Pixels UG; Unity 6000.6, IL2CPP, x64). GUID `com.ialfaro.tokio.playrooms`, game id `playrooms`. Its config is `BepInEx\config\com.ialfaro.tokio.playrooms.cfg`.

## Actions

Most need a shift running: at the main menu they answer `not_in_game`. Amounts are 1 to 100,000,000, but money stops at the game's own 100,000, the time actions at 100,000 s and the other viewer effects at their game caps.

| Action                                       | Amount | What it does                                                                                                             | Game call                                                                                                                         |
| -------------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------- |
| `rain_balls`                                 | yes    | Balls rain in view, 50 a frame                                                                                           | `BallService.SpawnLooseBall`, under the ceiling within 2.5 m of a spot 2.5 m in front, kept this side of walls                    |
| `rain_balls_around`                          | yes    | Balls rain anywhere within 25 m                                                                                          | `SpawnLooseBall` under the ceiling at each spot                                                                                   |
| `rain_golden`                                | yes    | Golden balls rain in view, only during the game's event                                                                  | `SeasonalBallRain.Current.SpawnRainGold`; `not_now` without the event                                                             |
| `rain_rainbow`                               | yes    | Rainbow balls rain in view                                                                                               | `BallService.SpawnRainbowBall`                                                                                                    |
| `ball_burst`                                 | yes    | Balls burst out from the player                                                                                          | `SpawnLooseBall` from chest height, 4 to 8 m/s outward and up                                                                     |
| `clean_balls`                                | yes    | Takes up to that many balls within 15 m into the pits                                                                    | `TakeDormantSpot` + `DeliverCountToPit(Vent, color)`, loose ones `DeliverBallToPit`, as the vents do                              |
| `clean_balls_around`                         | yes    | The same at up to 5 random spots within 150 m, 30 m each                                                                 | as above                                                                                                                          |
| `add_time`                                   | secs   | More time left in the day or night                                                                                       | `DayTimeService._timer` back by that many seconds, past a whole day too                                                           |
| `remove_time`                                | secs   | Less time left, never under 10 s by day, so night still comes when the clock runs out; at night the morning comes sooner | `_timer` forward                                                                                                                  |
| `sunrise`                                    |        | Ends the night                                                                                                           | `DayTimeService.WakeUp()`                                                                                                         |
| `blackout`                                   |        | The lights go out                                                                                                        | `LightSystemService.EnterTurningOff()` (private in the game)                                                                      |
| `restart_day`                                |        | Restarts the day                                                                                                         | `DayTimeService.RestartDay()`                                                                                                     |
| `creature_harmless`                          |        | The creature can't hurt the player, until turned dangerous or the shift ends                                             | `IsHarmless` on `EnemyService` and its `_activeEnemy`, set again every frame: the creature spawned for the night starts dangerous |
| `creature_dangerous`                         |        | It can again                                                                                                             | both back to false                                                                                                                |
| `creature_leaves`                            |        | It stops hunting for the night                                                                                           | `EnemyService.StandDownForNight()`                                                                                                |
| `coffee`, `apple`, `banana`, `lemon`, `pear` |        | The coffee machine's or fruit basket's boost, for 60 s or 90 s                                                           | `StatusService.ApplyStatusEffect`: `CoffeeBoost_Base`, `FruitBoost_Apple`, `_Banana`, `_Lemon`, `_Pear`                           |
| `jumpscare`                                  |        | The creature's scare, without the death                                                                                  | see below                                                                                                                         |
| `creature_kill`                              |        | The creature catches and kills the player: the real death flow, which in Hardcore deletes the save                       | `EnemyService.CatchPlayerOutright()`                                                                                              |

The foods take the stations' default effect ids (`CoffeeStation.DefaultTierEffectIds`, `FruitBasketStation.DefaultFruitEffectIds`): a plain `coffee` or `apple` isn't an effect the game knows, and `ApplyStatusEffect` returns nothing for it, which the stations also read as not applied. The stations remove their boosts themselves when they run out, so the mod removes its own after their fallback durations (60 s coffee, 90 s fruit, in game time), and the same food again starts its boost over.

### The game's viewer effects

The game has its own Twitch integration (`TwitchHost`, `TwitchEffects`). These actions run its effects: the game caps the amount (`TwitchRules.MaxAmount`) and shows a notice naming `who` and `cause`. Its own queue runs them only in a run of its holiday event (`TwitchEffects.Tick` drops them otherwise: "verworfen (kein Event-Lauf)"), so the mod calls `Execute` at once, as `Tick` does once `IsBusy` says the game isn't busy (death, loading, a day changing, a checkpoint). Busy, or an outcome of `Retry` or `Defer`, answers `not_now`. The holiday event's effects (`gingerbread_swarm`, `gift_drop`, `gold_turn`, `elves`, `scare_elves`, `fake_closing`, `cage`, `noise`) run only in a run of the event (`SeasonalEvent.IsEventRun`), the game's own rule, and answer `not_now` otherwise: run anyway, the gold turn crashed the game in a room where the event's rain was set up but not running, the cage releases itself at once (`TwitchCage.Update`), and the bell rings without a sound, its clips being the event's. What an effect can't do otherwise (scares in Cozy) the game says in its notice. The mod uses the game's `TwitchHost`'s effects while there is one, else its own `TwitchEffects`, which it ticks paused so timed effects still end with the day. Only the host loads the game's Twitch rules, and without them an effect runs but skips its notice, so the mod loads them (`TwitchRules.Load`) for its own. The game's robots are copies of a robot vacuum already in the world (`FindRobotPrefab`): with none there, active or not, the mod copies the loaded prefab itself as `SpawnRobot` does (`TryFindSpawnPoint`, `ConfigureGuest` with the rules' lifetime, the effects' guest list, which the strike uses), up to the rules' `guestRobotMax`, without the game's notice. Robots work from a placed robot station, which they drive out of and back to (`RobotDockRegistry`): without one they spawn and sit.

| Action              | Amount          | The game's effect                              |
| ------------------- | --------------- | ---------------------------------------------- |
| `money_give`        | euros           | `MoneyGive`: `SkillService.GrantCurrency`      |
| `money_take`        | euros           | `MoneyTake`                                    |
| `robots`            | up to 3         | `Robot`: robot vacuums named after `who`       |
| `robot_strike`      | seconds, to 120 | `RobotStrike`                                  |
| `bag_hole`          | percent         | `BagHole`                                      |
| `gold_turn`         |                 | `GoldTurn`, the holiday event's                |
| `lights_out`        | seconds, to 60  | `LightsOut`, the lights within 30 m, then back |
| `fake_closing`      |                 | `FakeClosing`                                  |
| `vent_scare`        |                 | `VentScare`                                    |
| `noise`             | level 1 to 4    | `Noise`                                        |
| `cage`              | seconds, to 300 | `Cage`: `TwitchCage.Lock`                      |
| `gingerbread_swarm` |                 | `GingerbreadSwarm`, the holiday event's        |
| `gift_drop`         |                 | `GiftDrop`, the holiday event's                |
| `elves`             | up to 3         | `Elf`                                          |
| `scare_elves`       | up to 3         | `ScareElf`                                     |

The game's own ball rain (`Balls`) and golden balls (`GoldenBalls`) are left out: `rain_balls` and `rain_golden` do those.

A ball rain or burst answers once queued. Balls still queued when the shift ends are dropped, and a spawn that throws drops the rest (logged once). Cleaned balls count for the player in the pits; with every pit full they just go. The time actions answer `not_now` at dusk and dawn, between day and night.

## Checked in the game

Checked on 2026-12-19 against the game with a stand-in for Tokio: the connection (path, subprotocol, User-Agent), the refusal codes, `not_in_game` at the main menu, both rains (a burst of five too), both cleans, `night`, `sunrise`, `dusk`, `blackout`, `restart_day` and the three creature actions answered `ok`, and a second `jumpscare` while one played `failed`. The foods failed then, with the plain names. Still to check:

- That the food boosts end after 60 s and 90 s. The foods themselves, with the stations' effect ids, answered `ok` and showed their boosts.
- Each action through Tokio's **Test**.
- A rain queued in one shift doesn't carry into the next.

### `jumpscare`

Checked on 2026-12-19, three scares in a row: the screen came back after each and the player could look around and move. The first version left the screen black and the camera frozen after the scare, and changed the game's own scares for good. From the game's native code:

- `EnemyJumpscare`'s sequence cuts to black (`ScreenFade.ToBlack`) in three places: when `fadeToBlack` is on, at its end when `blackAtVoiceEnd` is on, and, whatever the flags, when the randomly picked variant creeps. Only the death flow clears it (`EnemyService.OnGameOverDismissed`).
- `AimCamera` holds the camera every frame (`PlayerCameraFocus.Hold`), which turns off the player's controls. Only `PlayerCameraFocus.Release` gives them back.
- The sequence's end calls `onFinished`; an interrupted one never does.

What the mod does:

1. It saves `blackAtVoiceEnd` and `fadeToBlack` and turns both off, places the creature 1.5 m in front of the player (`TrailerShotRunner.PlaceEnemy`), then calls `EnemyController.CatchWithoutDeath()` and `PlayJumpscare(onFinished)`.
2. It releases on the frame after `onFinished`, or 15 s of real time after the start if that never comes: `ScreenFade.Clear()`, `PlayerCameraFocus.Release(0.5f, Ease.InOutSine)`, the two flags back as they were (only now: `blackAtVoiceEnd` back before the end would cut to black again), `ClearCatch()`, `TrailerShotRunner.ParkEnemy()`, and the scare's `lensVolume.weight = 0` for an interrupted run. Each step runs even if one before it throws, and logs the failure.
3. One at a time: another while one plays answers `failed`.

After a change, check it several times, since the creep variant is random. Still unchecked: that the creature's own scares at night still end in black and the death screen, and what parking the creature does to a night that's running.
