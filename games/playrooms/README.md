# Tokio for Playrooms

`TokioPlayrooms.dll`, a BepInEx 6 plugin for [Playrooms](https://store.steampowered.com/app/5037510/) (Two Pixels UG; Unity 6000.6, IL2CPP, x64). GUID `com.ialfaro.tokio.playrooms`, game id `playrooms`. Its config is `BepInEx\config\com.ialfaro.tokio.playrooms.cfg`.

## Actions

Most need a shift running: at the main menu they answer `not_in_game`. Amounts are 1 to 1000.

| Action               | Amount | What it does                                                    | Game call                                                       |
| -------------------- | ------ | --------------------------------------------------------------- | --------------------------------------------------------------- |
| `rain_balls`         | yes    | Balls rain on the player, 50 a frame                            | `BallService.SpawnLooseBall`, 5 m over a 2 m circle in front    |
| `rain_balls_around`  | yes    | Balls rain anywhere within 60 m, on the floor under each spot   | `SpawnLooseBall` 4 m over a raycast hit                         |
| `clean_balls`        | yes    | Takes up to that many balls within 15 m                         | `GetNearestDormantSpots` + `TakeDormantSpot`, then loose balls  |
| `clean_balls_around` | yes    | The same at up to 5 random spots within 150 m, 30 m each        | as above                                                        |
| `night`              |        | Night falls now                                                 | `DayTimeService.BeginNightNow()`                                |
| `sunrise`            |        | Ends the night                                                  | `DayTimeService.WakeUp()`                                       |
| `dusk`               |        | The lights start going down                                     | `LightSystemService.BeginDusk(1f)`                              |
| `blackout`           |        | The lights go out                                               | `LightSystemService.EnterTurningOff()` (private in the game)    |
| `restart_day`        |        | Restarts the day                                                | `DayTimeService.RestartDay()`                                   |
| `creature_harmless`  |        | The creature can't hurt the player                              | `EnemyService.IsHarmless = true`                                |
| `creature_dangerous` |        | It can again                                                    | `EnemyService.IsHarmless = false`                               |
| `creature_leaves`    |        | It stops hunting for the night                                  | `EnemyService.StandDownForNight()`                              |
| `coffee`, `apple`, `banana`, `lemon`, `pear` | | The food's buff                                 | `StatusService.ApplyStatusEffect("<food>")`                     |
| `jumpscare`          |        | The creature's scare, without the death                         | see below                                                       |

A ball rain answers once queued. Balls still queued when the shift ends are dropped, and a spawn that throws drops the rest of the rain (logged once).

## Checked in the game

Checked live with the first version of the mod (an in-game server, since replaced): both rains, both cleans, `night`, `sunrise`, `dusk`, `blackout`, `restart_day`, the three creature actions and the five foods. Check again with this version:

- Everything above, through Tokio's **Test**.
- `blackout` now calls `EnterTurningOff()` through its interop wrapper instead of Il2Cpp reflection.
- A food answers `failed` when `ApplyStatusEffect` returns nothing. That it returns the new effect's id on success is inferred from `RemoveStatusEffect(uniqueEffectId)`: check that a food that works answers `ok`.
- A rain queued in one shift doesn't carry into the next.

### `jumpscare`, unverified

Tokio doesn't offer it until it passes a check here. The first version left the screen black and the camera frozen after the scare, and changed the game's own scares for good. From the game's native code:

- `EnemyJumpscare`'s sequence cuts to black (`ScreenFade.ToBlack`) in three places: when `fadeToBlack` is on, at its end when `blackAtVoiceEnd` is on, and, whatever the flags, when the randomly picked variant creeps. Only the death flow clears it (`EnemyService.OnGameOverDismissed`).
- `AimCamera` holds the camera every frame (`PlayerCameraFocus.Hold`), which turns off the player's controls. Only `PlayerCameraFocus.Release` gives them back.
- The sequence's end calls `onFinished`; an interrupted one never does.

What the mod does:

1. It saves `blackAtVoiceEnd` and `fadeToBlack` and turns both off, places the creature 1.5 m in front of the player (`TrailerShotRunner.PlaceEnemy`), then calls `EnemyController.CatchWithoutDeath()` and `PlayJumpscare(onFinished)`.
2. It releases on the frame after `onFinished`, or 15 s of real time after the start if that never comes: `ScreenFade.Clear()`, `PlayerCameraFocus.Release(0.5f, Ease.InOutSine)`, the two flags back as they were (only now: `blackAtVoiceEnd` back before the end would cut to black again), `ClearCatch()`, `TrailerShotRunner.ParkEnemy()`, and the scare's `lensVolume.weight = 0` for an interrupted run. Each step runs even if one before it throws, and logs the failure.
3. One at a time: another while one plays answers `failed`.

Check it several times, since the creep variant is random: the screen comes back, the player can look and move after, the creature's own scares at night still end in black and the death screen, and what parking the creature does to a night that's running.
