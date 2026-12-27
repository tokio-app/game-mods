---
paths:
  - "native/playrooms/**"
---

# Playrooms

Playrooms (Steam 5037510, Two Pixels UG; Unity 6000.6, IL2CPP) ticks on `TwoPixels.DayTime.DayTimeService::Update`, so actions run only during a shift. `native/playrooms/README.md` has each action's game call and what was checked in the game; read it before changing an action.

## The user's calls

- The catalog is Tokio's `MOD_ACTIONS.playrooms`, id for id; a new action goes in both, and stays out of Tokio's until it works in the game.
- No real cap on a step: amounts go to 100,000,000 (the user's call). The balls are the exception (below). Money stops at the game's own 100,000, the time actions at 100,000 s (past about 134,000 s the float clock stops moving), and the viewer effects at their `TwitchRules.MaxAmount`.
- Night comes only when the shift's clock runs out (the user's call): there's no action that makes night or dusk fall, and `remove_time` stops 10 s short of the day's end. At night, removing time still brings the morning sooner. Adding or removing time works by day and by night (the user's call).
- `creature_kill` runs the game's real death, Hardcore included, where it deletes the save (the user's call; Tokio's MCP asks first). One sent while the player is dying waits (`busy`) and kills again after the respawn (the user's call).
- Every jumpscare plays in turn: one sent while another plays answers `busy`, so Tokio plays it right after (the user's call). Each scare lasts about 5 s.
- `creature_harmless` is sticky: both `EnemyService.IsHarmless` and its `_activeEnemy`'s are set again every frame until it's turned dangerous or the shift ends, since the creature spawned for the night starts dangerous (the user saw it catch them otherwise).
- The game's 15 Twitch effects are Playrooms actions (the user's call), and the holiday event's ones are labeled "(holiday event)" in Tokio's step picker: the `holiday` flags in `game/effects.rs` mirror Tokio's `MOD_ACTIONS`.

## The balls

- What the mod drops are the game's loose balls (`BallService.SpawnLooseBall`). Each is an object of its own for as long as it lies there, with a collider and a renderer. The game's own 270,000 sleep in a grid it draws together (`DormantBallGrid`), and it doesn't count the loose ones among its active balls. Its own viewer rain keeps to 400 of them, 80 a second (`TwitchEffects`).
- So a rain falls at 200 a second (`PER_SECOND`), an event brings at most 10,000 (`LONGEST`) or a burst of 1,000, and at most 1,000 lie around (`MOST`). `LONGEST` and `MOST` are the `max` of these actions in Tokio's `MOD_ACTIONS`: change both together.
- The oldest make room for new ones, and fall again in waves of up to 1,000 once fewer than 500 lie there (`owed`, `again`; the user's call), so the player has to pick up all that viewers sent. The counter at the top says how many that is (`running`): one number for every rain and burst (the user's call). A ball that's no longer loose was picked up, or went into a pit.
- Measured on 2026-12-26 with Intel graphics, 18.5 frames a second without any: 15.6 through a long rain, 17 with 1,000 lying in view. At 400 a second it was 7 to 10, since the balls wake the ones they land on, and 13.7 with 2,000 lying there.
- They cast no shadow (`keep`). They start right under the ceiling's lamps, so each one's shadow swept over the floor, and the light on every ball there flickered for as long as others fell.
- A death ends a rain, and one sent during it waits (`busy`): the streamer whose rain never ended tried dying first.
- Cleaning takes 50 balls a frame too: 5,000 at once froze the game for 0.4 s.

## The tools

- **`StatisticService` has the purchases, and the save** (`tool_shovel`, `tool_handvac`, `tool_flashlight`, `tool_scanner`): never write them. The tools get a stand-in to ask (`stand_in` in `game/tools.rs`). It's there for Unity because it shares the real one's `m_CachedPtr`.
- **Only what never listens to the service may keep the stand-in.** `ToolBehaviour` does listen (`OnStatisticUpdated`), and lets go in `Dispose`: on the stand-in, it would stay in the real one's list for good. So it has ours only while it makes its list (`RebuildAvailableTools`). The standing ball vacuums (`VacuumDevice`) listen too, which is why they can't be lent.
- The game makes that list again after a purchase, by its own books: the tick sees it by the list's `_version` and has it made again.
- What a method of the game checks can be read in `GameAssembly.dll`: its address from the running game (`Method::code_slot`), then `llvm-objdump` from the Rust toolchain. `RestartDay` was found that way to do nothing by night.

## The game's traps

- **The jumpscare's black screen:** the scare's creep variant, picked at random, cuts to black (`ScreenFade.ToBlack`) whatever `fadeToBlack` and `blackAtVoiceEnd` say, and only the death flow clears it. The scare also holds the camera (`PlayerCameraFocus.Hold`), which turns off the player's controls. The release (`game/jumpscare.rs`) clears the fade, releases the camera, puts the flags back only then, and parks the creature; each step runs even when one before it fails. After any change to it, check it several times in the game: the creep variant is random.
- **A jumpscare during a death** would take over the death's own scare, and the game's busy check sees a death only once the HUD hides, after that scare: so `start` checks `EnemyService.IsDeathFlowActive` itself.
- **The viewer effects:** the game's own queue (`TwitchEffects.Tick`) drops them outside a run of its holiday event ("verworfen (kein Event-Lauf)"), so the mod calls `Execute` directly, after the game's busy check (`TwitchEffects.IsBusy`, which `run` asks before every action). Only the game's `TwitchHost` loads its rules, and without them an effect runs but skips its notice, so the mod loads them (`TwitchRules.Load`) for its own `TwitchEffects`. Its notice is off while ours runs one. An effect with nothing to do it to counts as done for the game, so `did_nothing` reads its German result ("Ana: kein Roboter bei der Arbeit") and answers `not_now`.
- **Holiday effects outside the event** answer `not_now`: the gold turn crashed the game in a room where the event's rain was set up but not running, the cage releases itself at once (`TwitchCage.Update`), and the noise bell rings without a sound, its clips being the event's. The golden rain needs the event too.
- **Its memory is its own.** On a PC with no graphics card of its own, the game reserves 9.5 GB in a shift and 13 after dusk: it loads a set of lightmaps for each lamp group that goes off, 540 MB each, and keeps them all (`[LightSystemService]` in `Player.log`). It's the same without the mod, so for a report of lag look at the balls first.
- **Robots** are copies of a robot vacuum already in the world; with none, the mod copies the loaded prefab as the game's `SpawnRobot` does. They work only from a placed robot station, which they drive out of and back to: without one they spawn and sit (a game rule, not a bug).
- **Foods** take the stations' default effect ids (`CoffeeBoost_Base`, `FruitBoost_<Fruit>`): a plain `coffee` isn't an effect the game knows. The stations remove their boosts themselves, so the mod removes its own after 60 s (coffee) and 90 s (fruit).
