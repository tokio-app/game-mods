# Tokio for Playrooms

`version.dll`, a native DLL for [Playrooms](https://store.steampowered.com/app/5037510/) (Two Pixels UG; Unity 6000.6, IL2CPP, x64), built from this folder. Game id `playrooms`. Its config is `TokioPlayrooms.ini` and its log `TokioPlayrooms.log`, both next to `Playrooms.exe`. It replaced a BepInEx 6 plugin in C#, which is in the git history.

It's built on the shared core (`native/core`): the loader, the runtime API, the socket and the request queue. This crate holds Playrooms' actions (`src/game`), its catalog and its tick source.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_playrooms.dll` (the release ships it renamed). With the game closed, copy it next to `Playrooms.exe` as `version.dll`.

## How the native DLL runs

- **Loading:** `UnityPlayer.dll` imports `version.dll`, which isn't one of Windows' known DLLs, so the game loads the one in its folder. It passes all 17 of Windows' `version.dll` functions to the real one in the system folder.
- **Starting:** the core points `UnityPlayer.dll`'s import of `GetProcAddress` at its own, and hands Unity its own `il2cpp_init`, which calls IL2CPP's and then sets up on the main thread with every assembly loaded. It calls the game through IL2CPP's C API (`il2cpp_runtime_invoke` and the rest, exported by `GameAssembly.dll`), looking up each class, method and field by name the first time.
- **The main thread:** it swaps the code pointer in `TwoPixels.DayTime.DayTimeService::Update`'s `MethodInfo` for its own, which calls the game's and then runs the queued requests and the work spread over frames. IL2CPP is only ever called from there: its garbage collector stops the game ("Collecting from unknown thread") when another thread allocates. DayTimeService exists only during a shift, so the actions run only in one: a request with no tick for 1 s answers `busy` within 60 s of the last tick (the next shift is loading), else `not_in_game`.
- **Managed objects:** the collector scans the main thread's stack but not the DLL's heap, so objects are used within the frame that got them, and the ones kept across frames (the mod's own `TwitchEffects`, a playing jumpscare's creature and scare) are held through GC handles. This IL2CPP's handles are pointers into its handle table, not 32-bit numbers: cut to 32 bits, the first read after a jumpscare started crashed the game.
- **The socket:** Windows' WinHTTP WebSocket API, on its own threads, which never call IL2CPP. It loads `winhttp.dll` from the system folder by path, since the game's folder may hold BepInEx's.

## Actions

They all need a shift running: at the main menu they answer `not_in_game`, and while the next shift loads `busy`. Before each one the mod asks the game's own busy check (`TwitchEffects.IsBusy`: loading, the day's banner and change, death, a checkpoint), and a busy game answers `busy`, which Tokio sends again until the game takes it. Amounts are 1 to 100,000,000, but a rain stops at 10,000 balls and a burst at 1,000, money at the game's own 100,000, the time actions at 100,000 s and the other viewer effects at their game caps.

| Action                                       | Amount  | What it does                                                                                                             | Game call                                                                                                                         |
| -------------------------------------------- | ------- | ------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------- |
| `rain_balls`                                 | yes     | Balls rain in view, 200 a second                                                                                         | `BallService.SpawnLooseBall`, under the ceiling within 2.5 m of a spot 2.5 m in front, kept this side of walls                    |
| `rain_balls_around`                          | yes     | Balls rain anywhere within 25 m                                                                                          | `SpawnLooseBall` under the ceiling at each spot                                                                                   |
| `rain_golden`                                | yes     | Golden balls rain in view, only during the game's event                                                                  | `SeasonalBallRain.Current.SpawnRainGold`; `not_now` without the event                                                             |
| `rain_rainbow`                               | yes     | Rainbow balls rain in view                                                                                               | `BallService.SpawnRainbowBall`                                                                                                    |
| `ball_burst`                                 | yes     | Balls burst out from the player at once, before the rest of a rain                                                       | `SpawnLooseBall` from chest height, 4 to 8 m/s outward and up                                                                     |
| `clean_balls`                                | yes     | Takes up to that many balls within 15 m into the pits, 50 a frame                                                        | `TakeDormantSpot` + `DeliverCountToPit(Vent, color)`, loose ones `DeliverBallToPit`, as the vents do                              |
| `clean_balls_around`                         | yes     | The same at up to 5 random spots within 150 m, 30 m each                                                                 | as above                                                                                                                          |
| `add_time`                                   | secs    | More time left in the day or night                                                                                       | `DayTimeService._timer` back by that many seconds, past a whole day too                                                           |
| `remove_time`                                | secs    | Less time left, never under 10 s by day, so night still comes when the clock runs out; at night the morning comes sooner | `_timer` forward                                                                                                                  |
| `sunrise`                                    |         | Ends the night. `not_now` by day                                                                                         | `DayTimeService.WakeUp()`                                                                                                         |
| `blackout`                                   |         | The lights go out                                                                                                        | `LightSystemService.EnterTurningOff()` (private in the game)                                                                      |
| `restart_day`                                |         | Restarts the day. By night, when the game's own does nothing, a new day starts                                           | `DayTimeService.RestartDay()`, or `WakeUp()`                                                                                      |
| `creature_harmless`                          |         | The creature can't hurt the player, until turned dangerous or the shift ends                                             | `IsHarmless` on `EnemyService` and its `_activeEnemy`, set again every frame: the creature spawned for the night starts dangerous |
| `creature_dangerous`                         |         | It can again                                                                                                             | both back to false                                                                                                                |
| `creature_leaves`                            |         | It stops hunting for the night                                                                                           | `EnemyService.StandDownForNight()`                                                                                                |
| `coffee`, `apple`, `banana`, `lemon`, `pear` |         | The coffee machine's or fruit basket's boost, for 60 s or 90 s                                                           | `StatusService.ApplyStatusEffect`: `CoffeeBoost_Base`, `FruitBoost_Apple`, `_Banana`, `_Lemon`, `_Pear`                           |
| `jumpscare`                                  |         | The creature's scare, without the death                                                                                  | see below                                                                                                                         |
| `creature_kill`                              |         | The creature catches and kills the player: the real death flow, which in Hardcore deletes the save                       | `EnemyService.CatchPlayerOutright()`                                                                                              |
| `<tool>_on`                                  |         | Hands the tool to the player until the shift ends                                                                        | `ToolBehaviour.RebuildAvailableTools()`, with the mod's answers (below)                                                           |
| `<tool>_off`                                 |         | Takes it away until the shift ends                                                                                       | The same                                                                                                                          |
| `<tool>_lend`                                | seconds | Hands it over for a while                                                                                                | The same                                                                                                                          |
| `<tool>_take`                                | seconds | Takes it away for a while                                                                                                | The same                                                                                                                          |
| `bare_hands`                                 | seconds | Only the hands                                                                                                           | The same                                                                                                                          |
| `tool_jam`                                   | seconds | Neither the tools nor the hands pick anything up                                                                         | The same, and `BallService._nextCollectTime`                                                                                      |
| `random_tool`                                |         | Another of the player's tools in hand                                                                                    | `ToolBehaviour.Equip(index)`                                                                                                      |

The foods take the stations' default effect ids (`CoffeeStation.DefaultTierEffectIds`, `FruitBasketStation.DefaultFruitEffectIds`): a plain `coffee` or `apple` isn't an effect the game knows, and `ApplyStatusEffect` returns nothing for it, which the stations also read as not applied. The stations remove their boosts themselves when they run out, so the mod removes its own after their fallback durations (60 s coffee, 90 s fruit, in game time), and the same food again starts its boost over.

### The tools

`<tool>` is `broom` (the game's push broom, a shovel inside), `hand_vacuum`, `flashlight` or `scanner`. The game keeps what the player bought as statistics (`tool_shovel` at 1), which it saves, so the mod never writes them. Each tool has its own reference to the `StatisticService` and asks it only whether it was bought. While viewers have a say, the tools have a stand-in for it: an object of the same class, with books of its own that only list the four tools. Once viewers said nothing more, the game's own is back. A tool the player has can't be handed over again, and one they don't have can't be taken (`not_now`).

The big ball vacuums that stand in the room aren't among them. Those also listen to the `StatisticService` for the next purchase, and one that went with a stand-in would leave a dead listener behind.

### The game's viewer effects

The game has its own Twitch integration (`TwitchHost`, `TwitchEffects`). These actions run its effects, and the game caps the amount (`TwitchRules.MaxAmount`). Its own notices are off meanwhile (`TwitchRuleSet.notices`): the mod's say it in Tokio's language. Its own queue runs them only in a run of its holiday event (`TwitchEffects.Tick` drops them otherwise: "verworfen (kein Event-Lauf)"), so the mod calls `Execute` at once, as `Tick` does once `IsBusy` says the game isn't busy (death, loading, a day changing, a checkpoint). An outcome of `Retry` or `Defer`, the game's "not yet", answers `busy`. The holiday event's effects (`gingerbread_swarm`, `gift_drop`, `gold_turn`, `elves`, `scare_elves`, `fake_closing`, `cage`, `noise`) run only in a run of the event (`SeasonalEvent.IsEventRun`), the game's own rule, and answer `not_now` otherwise: run anyway, the gold turn crashed the game in a room where the event's rain was set up but not running, the cage releases itself at once (`TwitchCage.Update`), and the bell rings without a sound, its clips being the event's. When there's nothing to do an effect to (a strike with no robot at work, a hole in an empty bag, scares in Cozy), the game still says it's done, and why only in `LastResult`, in German: the mod reads it there and answers `not_now`. The mod uses the game's `TwitchHost`'s effects while there is one, else its own `TwitchEffects`, which it ticks paused so timed effects still end with the day. Its own runs its timed effects' coroutines on the shift's DayTimeService, and on the next shift's once that one's gone. Only the host loads the game's Twitch rules, and without them an effect runs but skips its notice, so the mod loads them (`TwitchRules.Load`) for its own. The game's robots are copies of a robot vacuum already in the world (`FindRobotPrefab`): with none there, active or not, the mod copies the loaded prefab itself as `SpawnRobot` does (`TryFindSpawnPoint`, `ConfigureGuest` with the rules' lifetime, the effects' guest list, which the strike uses), up to the rules' `guestRobotMax`, without the game's notice. Robots work from a placed robot station, which they drive out of and back to (`RobotDockRegistry`): without one they spawn and sit.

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

A ball rain, a burst and a cleaning answer once queued. A rain that would leave more than 10,000 balls still to fall answers `busy`. At most 1,000 of these balls lie around, and they cast no shadow. The oldest make room for new ones, and fall again in waves once the player picked up half of them, until all that viewers sent were collected (the user's call). What's still queued is dropped when the shift ends, when the player dies, at Tokio's `stop` and when its connection ends, and a spawn that throws drops the rest (logged once). Cleaned balls count for the player in the pits; with every pit full they just go. The time actions answer `busy` at dusk and dawn, between day and night.

## On the screen

- **What just happened** shows at the top ("Ana (Rose): Drink coffee"). One that came during a pause shows after it.
- **The balls still to pick up** are one number over it, bigger: "1.497 Balls". It has the balls of every rain and burst: still to fall, lying around, waiting for their wave and waiting in Tokio. One that rolls into a pit is picked up too.
- **What still runs** is at the right, with its seconds: the foods, lights out, the robot strike, the cage, and the tools lent or taken. The harmless creature has none.

It's in the font of the game's own cash, and hides during a pause, as the game's numbers do.

## Checked in the game

Checked on 2026-12-19 against the game with the native DLL and a stand-in for Tokio:

- The connection (path, subprotocol, User-Agent, no `Origin`), the refusal codes, and `not_in_game` at the main menu.
- In a shift, every action answered `ok`, and the holiday event's answered `not_now` outside the event. The game logged each viewer effect it ran.
- Three jumpscares and three rains sent at once: the rains ran at once, and each jumpscare answered `busy` and played as soon as the one before ended, about 5 s each. The screen came back after each one, and the player could move.
- `creature_kill` ran the game's real death.

Checked on 2026-12-26, in a shift:

- With the real Tokio, a rain of 10,000 balls ended at once on a pause, when its action was turned off, when Tokio closed and when the player died: about 9,000 balls short each time, by the mod's log. A rain sent while the player was dying waited, and fell after the respawn.
- A rain of 1.8 million and a burst sent during it left 1,000 balls lying around.
- 5,000 balls cleaned all around, without a freeze.
- Standing still with no events, the game reserved the same memory and drew the same frames as without the mod: 9.5 GB and 15.3 a second by day, 12.9 GB after dusk.

Still to check:

- That the food boosts end after 60 s and 90 s.
- Each action through Tokio's **Test**.
- A rain queued in one shift doesn't carry into the next, and the viewer effects across a shift change.
- A kill sent during a death killing again after the respawn, and the 60 s window against a real load between shifts.

### `jumpscare`

Checked on 2026-12-19, three scares in a row: the screen came back after each and the player could look around and move. The first version left the screen black and the camera frozen after the scare, and changed the game's own scares for good. From the game's native code:

- `EnemyJumpscare`'s sequence cuts to black (`ScreenFade.ToBlack`) in three places: when `fadeToBlack` is on, at its end when `blackAtVoiceEnd` is on, and, whatever the flags, when the randomly picked variant creeps. Only the death flow clears it (`EnemyService.OnGameOverDismissed`).
- `AimCamera` holds the camera every frame (`PlayerCameraFocus.Hold`), which turns off the player's controls. Only `PlayerCameraFocus.Release` gives them back.
- The sequence's end calls `onFinished`; an interrupted one never does.

What the mod does:

1. It saves `blackAtVoiceEnd` and `fadeToBlack` and turns both off, places the creature 1.5 m in front of the player (`TrailerShotRunner.PlaceEnemy`), then calls `EnemyController.CatchWithoutDeath()` and `PlayJumpscare` without a callback: the game checks it for null, and the sequence's end (`EnemyJumpscare.Finish`) sets `_sequence` back to null.
2. It releases on the frame after `_sequence` is null again, or 15 s of real time after the start if that never comes: `ScreenFade.Clear()`, `PlayerCameraFocus.Release(0.5f, Ease.InOutSine)`, the two flags back as they were (only now: `blackAtVoiceEnd` back before the end would cut to black again), `ClearCatch()`, `TrailerShotRunner.ParkEnemy()`, and the scare's `lensVolume.weight = 0` for an interrupted run. Each step runs even if one before it throws, and logs the failure.
3. One at a time: another while one plays answers `busy`, so Tokio plays it right after. So does one while the player is dying: the game's busy check sees a death only once the HUD hides, after the death's own scare, which this one would take over. If the shift ends during a scare, it lets the scare go with the shift rather than clear the next shift's screen.

After a change, check it several times, since the creep variant is random. Still unchecked: that the creature's own scares at night still end in black and the death screen, and what parking the creature does to a night that's running.

Checked on 2026-12-27 with a stand-in for Tokio, the player using the game:

- The messages, the lines and the counter: three gifts at once read "1.500 Balls", 600 cleaned left 897, and picking balls up by hand took them off one by one. All of it hides in the pause menu, and a gift from the pause showed after it.
- A robot strike counts down with robots there, and answers `not_now` without any, as a hole in an empty bag does.
- **What the mod costs:** finding one of the game's services takes 4 ms (`FindAnyObjectByType` goes through every object), and it was done on every frame: twice while a rain fell, once for each food and for a harmless creature. The core keeps what it found now: 0.6 ms a frame while it rains, 0.1 ms with 1,000 balls lying around.
- The four tools with the game's own keys, models and tool bar, handed over with none bought: the game's books still said 0. The vacuum was confiscated in the player's hands and came back after 8 s, the flashlight went while it was on, and a jam, bare hands and the random tool each did their part.
