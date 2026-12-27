---
paths:
  - "native/playrooms/**"
---

# Playrooms

Playrooms (Steam 5037510; Unity 6000.6, IL2CPP) ticks on `TwoPixels.DayTime.DayTimeService::Update`, so actions run only during a shift. `native/playrooms/README.md` has its actions and what was checked in the game; read it before changing an action.

## What's decided

- The catalog is Tokio's `MOD_ACTIONS.playrooms`, id for id. A new action goes in both, and stays out of Tokio's until it works in the game.
- No real cap on a step: amounts go to 100,000,000 (the user's call). The exceptions are the balls (below), money at the game's own 100,000, the time left at 100,000 s (past about 134,000 s the float clock stops moving), and the viewer effects at their `TwitchRules.MaxAmount`, which Tokio's `max` mirrors.
- Night comes only when the shift's clock runs out (the user's call): no action makes night or dusk fall, and `remove_time` stops 10 s short of the day's end. Adding or removing time works by day and by night (the user's call).
- `creature_kill` runs the game's real death, Hardcore included, where it deletes the save (the user's call; Tokio's MCP asks first). One sent while the player is dying waits (`busy`) and kills again after the respawn (the user's call).
- Every jumpscare plays in turn: one sent while another plays answers `busy`, so Tokio plays it right after (the user's call).
- `creature_harmless` is set again on every frame, on `EnemyService` and on its `_activeEnemy`: the creature spawned for the night starts dangerous, and caught the user.
- The game's 15 Twitch effects are Playrooms actions (the user's call). Tokio's step picker labels the holiday event's "(holiday event)": the `holiday` flags in `game/effects.rs`, and the golden rain's check in `balls.rs`, mirror `MOD_ACTIONS`.

## The balls

- What the mod drops are the game's loose balls (`BallService.SpawnLooseBall`), each an object of its own for as long as it lies there, with a collider and a renderer. The game's own 270,000 sleep in a grid it draws together (`DormantBallGrid`), and its own viewer rain keeps to 400 loose ones.
- So a rain falls at 200 a second (`PER_SECOND`), an event brings at most 10,000 (`LONGEST`) or a burst of 1,000, and at most 1,000 lie around (`MOST`). Without limits, a rain of 1.8 million balls fell for the rest of a LIVE. `LONGEST` and `MOST` are the `max` of these actions in Tokio's `MOD_ACTIONS`: change both together.
- The oldest make room for new ones, and fall again in waves once fewer than half of `MOST` lie there (`owed`, `again`; the user's call), so the player has to pick up all that viewers sent. The counter at the top is one number for every rain and burst (`running`; the user's call). A ball that's no longer loose was picked up, or went into a pit.
- Measured on 2026-12-26 with Intel graphics, 18.5 frames a second without any: 15.6 through a long rain, 17 with 1,000 lying in view. At 400 a second it was 7 to 10, since the balls wake the ones they land on, and 13.7 with 2,000 lying there.
- They cast no shadow (`keep`): they start right under the ceiling's lamps, so the light on every ball below flickered for as long as others fell.
- A death ends a rain, and one sent during it waits (`busy`): the streamer whose rain never ended tried dying first.
- Cleaning takes 50 balls a frame too: 5,000 at once froze the game for 0.4 s.

## The tools

- **`StatisticService` has the purchases, and the save** (`tool_shovel`, `tool_handvac`, `tool_flashlight`, `tool_scanner`): never write them. The tools get a stand-in to ask (`stand_in` in `game/tools.rs`). It's there for Unity because it shares the real one's `m_CachedPtr`.
- **Only what never listens to the service may keep the stand-in.** `ToolBehaviour` does listen (`OnStatisticUpdated`), and lets go in `Dispose`: on the stand-in, it would stay in the real one's list for good. So it has ours only while it makes its list (`RebuildAvailableTools`). The standing ball vacuums (`VacuumDevice`) listen too, which is why they can't be lent.
- The game makes that list again after a purchase, by its own books: the tick sees it by the list's `_version` and has it made again.

## The game's traps

- **The jumpscare's black screen:** the scare's creep variant, picked at random, cuts to black (`ScreenFade.ToBlack`) whatever `fadeToBlack` and `blackAtVoiceEnd` say, and only the death flow clears it. The scare also holds the camera (`PlayerCameraFocus.Hold`), which turns off the player's controls. So the release (`game/jumpscare.rs`) undoes both itself, and puts the flags back only then: before the scare's end they'd cut to black again. After any change to it, check it several times in the game, since the variant is random.
- **A jumpscare during a death** would take over the death's own scare, and the game's busy check sees a death only once the HUD hides, after that scare: so `start` checks `EnemyService.IsDeathFlowActive` itself.
- **The viewer effects:** the game's own queue (`TwitchEffects.Tick`) drops them outside a run of its holiday event, so the mod calls `Execute` directly, after the game's busy check (`TwitchEffects.IsBusy`, which `run` asks before every action). An effect with nothing to do it to counts as done for the game, which says why only in German: `did_nothing` reads that and answers `not_now`.
- **Holiday effects outside the event** answer `not_now`: the gold turn crashed the game in a room where the event's rain was set up but not running, the cage releases itself at once (`TwitchCage.Update`), and the noise bell rings without a sound, its clips being the event's. The golden rain needs the event too.
- **Its memory is its own.** On a PC with no graphics card of its own, the game reserves 9.5 GB in a shift and 13 after dusk: it loads a set of lightmaps for each lamp group that goes off, 540 MB each, and keeps them all (`[LightSystemService]` in `Player.log`). It's the same without the mod, so for a report of lag look at the balls first.
- **Robots** are copies of a robot vacuum already in the world; with none, the mod copies the loaded prefab as the game's `SpawnRobot` does. They work only from a placed robot station: without one they spawn and sit (a game rule, not a bug).
- What a method of the game checks can be read in `GameAssembly.dll`: its address from the running game (`Method::code_slot`), then `llvm-objdump` from the Rust toolchain. `RestartDay` was found that way to do nothing by night.
