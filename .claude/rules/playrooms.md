---
paths:
  - "native/playrooms/**"
---

# Playrooms

Playrooms (Steam 5037510, Two Pixels UG; Unity 6000.6, IL2CPP) ticks on `TwoPixels.DayTime.DayTimeService::Update`, so actions run only during a shift. `native/playrooms/README.md` has each action's game call and what was checked in the game; read it before changing an action.

## The user's calls

- The catalog is Tokio's `MOD_ACTIONS.playrooms`, id for id; a new action goes in both, and stays out of Tokio's until it works in the game.
- No real cap on a step: amounts go to 100,000,000 (the user's call). Money stops at the game's own 100,000, the time actions at 100,000 s (past about 134,000 s the float clock stops moving), and the viewer effects at their `TwitchRules.MaxAmount`.
- Night comes only when the shift's clock runs out (the user's call): there's no action that makes night or dusk fall, and `remove_time` stops 10 s short of the day's end. At night, removing time still brings the morning sooner. Adding or removing time works by day and by night (the user's call).
- `creature_kill` runs the game's real death, Hardcore included, where it deletes the save (the user's call; Tokio's MCP asks first). One sent while the player is dying waits (`busy`) and kills again after the respawn (the user's call).
- Every jumpscare plays in turn: one sent while another plays answers `busy`, so Tokio plays it right after (the user's call). Each scare lasts about 5 s.
- `creature_harmless` is sticky: both `EnemyService.IsHarmless` and its `_activeEnemy`'s are set again every frame until it's turned dangerous or the shift ends, since the creature spawned for the night starts dangerous (the user saw it catch them otherwise).
- The game's 15 Twitch effects are Playrooms actions (the user's call), and the holiday event's ones are labeled "(holiday event)" in Tokio's step picker: the `holiday` flags in `game/effects.rs` mirror Tokio's `MOD_ACTIONS`.

## The game's traps

- **The jumpscare's black screen:** the scare's creep variant, picked at random, cuts to black (`ScreenFade.ToBlack`) whatever `fadeToBlack` and `blackAtVoiceEnd` say, and only the death flow clears it. The scare also holds the camera (`PlayerCameraFocus.Hold`), which turns off the player's controls. The release (`game/jumpscare.rs`) clears the fade, releases the camera, puts the flags back only then, and parks the creature; each step runs even when one before it fails. After any change to it, check it several times in the game: the creep variant is random.
- **A jumpscare during a death** would take over the death's own scare, and the game's busy check sees a death only once the HUD hides, after that scare: so `start` checks `EnemyService.IsDeathFlowActive` itself.
- **The viewer effects:** the game's own queue (`TwitchEffects.Tick`) drops them outside a run of its holiday event ("verworfen (kein Event-Lauf)"), so the mod calls `Execute` directly, after the game's busy check (`TwitchEffects.IsBusy`, which `run` asks before every action). Only the game's `TwitchHost` loads its rules, and without them an effect runs but skips its notice, so the mod loads them (`TwitchRules.Load`) for its own `TwitchEffects`.
- **Holiday effects outside the event** answer `not_now`: the gold turn crashed the game in a room where the event's rain was set up but not running, the cage releases itself at once (`TwitchCage.Update`), and the noise bell rings without a sound, its clips being the event's. The golden rain needs the event too.
- **Robots** are copies of a robot vacuum already in the world; with none, the mod copies the loaded prefab as the game's `SpawnRobot` does. They work only from a placed robot station, which they drive out of and back to: without one they spawn and sit (a game rule, not a bug).
- **Foods** take the stations' default effect ids (`CoffeeBoost_Base`, `FruitBoost_<Fruit>`): a plain `coffee` isn't an effect the game knows. The stations remove their boosts themselves, so the mod removes its own after 60 s (coffee) and 90 s (fruit).
