# Tokio for Playrooms

`version.dll`, a mod that lets a LIVE's viewers change [Playrooms](https://store.steampowered.com/app/5037510/) (Two Pixels UG; Unity 6000.6, IL2CPP, x64). Its game id is `playrooms`. Streamers have [a page on the website](https://tokio.ialfaro.com/docs/features/games/#playrooms), and the install is in [the root README](../../README.md).

It runs on the game's shift clock (`DayTimeService.Update`), so actions work only during a shift.

## When it answers what

- `not_in_game`: no shift is running.
- `busy`: the next shift loads, the game is busy itself (loading, the day's banner or change, a death, a checkpoint), or the action has to wait its turn, as the tables say.
- `not_now`: there's nothing for the action to do, or it needs the game's holiday event.

## Actions

Amounts go from 1 to 100,000,000 where the tables give no limit.

### Balls

| Action                       | Amount            | What it does                                                       |
| ---------------------------- | ----------------- | ------------------------------------------------------------------ |
| `rain_balls`, `rain_rainbow` | balls, to 200,000 | Plain or rainbow balls rain in view                                |
| `rain_golden`                | balls, to 200,000 | Golden balls rain in view, only in the holiday event               |
| `rain_balls_around`          | balls, to 200,000 | Balls rain anywhere within 25 m                                    |
| `ball_burst`                 | balls, to 1,000   | Balls burst out from the player at once, before the rest of a rain |
| `clean_balls`                | balls             | Takes balls within 15 m into the pits, 50 a frame                  |
| `clean_balls_around`         | balls             | The same at up to 5 random spots within 150 m, 30 m around each    |

- Rains fall at 200 balls a second. One that would leave more than 200,000 still to fall answers `busy`.
- Every ball that fell stays until it's picked up, with no limit. One that came to rest is frozen, so the next ones don't wake the whole pile. It moves again when the player walks into it, a tool works there, or what it lay on is gone.
- In view, each ball falls where they lie lowest, within 8 m of the rain's middle. Up to half a metre under the player's eyes, that is: then the rest waits until there's room.
- Rains, bursts and cleanings answer `ok` once queued. What's still queued is dropped when the shift ends, the player dies, Tokio sends `stop` or the connection ends.
- Cleaned balls count for the player. With every pit full, they just go.

### The clock, the creature and foods

| Action                             | Amount  | What it does                                                                           |
| ---------------------------------- | ------- | -------------------------------------------------------------------------------------- |
| `add_time`                         | seconds | More time left in the day or night, up to 100,000 s                                    |
| `remove_time`                      | seconds | Less time left. A day keeps at least 10 s; at night the morning comes sooner           |
| `sunrise`                          |         | Ends the night. `not_now` by day                                                       |
| `restart_day`                      |         | Restarts the day, or starts a new one at night                                         |
| `blackout`                         |         | The lights go out                                                                      |
| `creature_harmless`                |         | The creature can't hurt the player, until `creature_dangerous` or the end of the shift |
| `creature_dangerous`               |         | It can again                                                                           |
| `creature_leaves`                  |         | It stops hunting for the night                                                         |
| `jumpscare`                        |         | Its scare without the death, about 5 s. `not_now` while the shift has no creature      |
| `creature_kill`                    |         | The game's real death, which in Hardcore deletes the save                              |
| `coffee`                           |         | The coffee machine's boost, for 60 s                                                   |
| `apple`, `banana`, `lemon`, `pear` |         | The fruit's boost, for 90 s                                                            |

- At dusk and dawn, `add_time`, `remove_time`, `sunrise` and `restart_day` answer `busy`.
- While a jumpscare plays, another one or a kill answers `busy`.
- The same food again starts its boost over.

### Tools

`<tool>` is `broom`, `hand_vacuum`, `flashlight` or `scanner`. The save keeps what the player bought, whatever viewers do. The big vacuums that stand in the room can't be lent.

| Action                       | Amount  | What it does                                                |
| ---------------------------- | ------- | ----------------------------------------------------------- |
| `<tool>_on`, `<tool>_off`    |         | Hands the tool over, or takes it away, until the shift ends |
| `<tool>_lend`, `<tool>_take` | seconds | The same for a while                                        |
| `bare_hands`                 | seconds | Only the hands                                              |
| `tool_jam`                   | seconds | Neither the tools nor the hands pick anything up            |
| `random_tool`                |         | Another of the player's tools in hand                       |

Handing over a tool the player has, or taking one they don't, answers `not_now`.

### The game's viewer effects

The game made these for its own Twitch integration, and caps their amounts itself.

| Action                     | Amount            | What it does                                                                                         |
| -------------------------- | ----------------- | ---------------------------------------------------------------------------------------------------- |
| `money_give`, `money_take` | euros, to 100,000 | Gives or takes money                                                                                 |
| `robots`                   | to 3              | Robot vacuums named after the viewer. Without a robot station in the room, they appear and sit still |
| `robot_strike`             | seconds, to 120   | The robots stop working. `not_now` with none at work                                                 |
| `bag_hole`                 | percent, to 100   | A hole in the bag. `not_now` when it's empty                                                         |
| `lights_out`               | seconds, to 60    | The lights within 30 m go out, then come back                                                        |
| `vent_scare`               |                   | A scare from a vent. `not_now` in Cozy                                                               |

These run only in a run of the game's holiday event, and answer `not_now` otherwise:

| Action                           | Amount          | What it does                  |
| -------------------------------- | --------------- | ----------------------------- |
| `gold_turn`                      |                 | Balls turn gold               |
| `fake_closing`                   |                 | A fake closing time           |
| `noise`                          | level, to 4     | A bell rings                  |
| `cage`                           | seconds, to 300 | Locks the player in a cage    |
| `gingerbread_swarm`, `gift_drop` |                 | A gingerbread swarm, or gifts |
| `elves`, `scare_elves`           | to 3            | Elves, or elves that scare    |

## On the screen

The balls still to pick up are one number at the top, like "1,497 Balls": those still to fall, lying around and waiting in Tokio. One that rolls into a pit counts as picked up.

## Checked in the game

From 2026-12-19 to 2026-12-28, in a shift:

- Every action answered `ok`, and the holiday event's answered `not_now` outside the event.
- Three jumpscares sent at once played one after another. The screen and the controls came back after each.
- `creature_kill` ran the game's real death.
- With the real Tokio, a rain of 10,000 balls ended at once on a pause, when its action was turned off, when Tokio closed and when the player died. One sent while the player was dying fell after the respawn.
- Rains of 6,000 to 10,000 balls fell at 17 to 22 frames a second (Intel graphics, 22 to 25 without any). Before balls froze, it was 4.4 at 10,000. 21,000 lying in view ran at 16, 41,000 at 12 and 101,000 at 7.
- A rain of 60,000 filled the room to the chest and waited, with 17,000 lying there. The player walked through them and picked some up. In other piles they swept a lane with the broom and pulled balls in with the hand vacuum, and 3,000 were cleaned. No ball was left hanging in the air.
- The number at the top followed rains, cleaning and picking up by hand. Everything on the screen hides in the pause menu, and a message from the pause shows after it.
- The four tools, none of them bought, worked with the game's own keys, models and tool bar, and the game still had none as bought. Tools were confiscated while in use and came back, and the jam, the bare hands and the random tool each did their part.
- The mod takes 1.6 ms a frame while it rains and 0.5 ms with 5,000 balls lying around. With no events, the game drew the same frames (15.3 a second by day) and reserved the same memory as without the mod.

**Not checked:** the holiday event's effects during the event, golden balls freezing, robots in a frozen pile, frozen balls in water, that the foods' boosts end on time, each action through Tokio's **Test**, a rain and the viewer effects across a change of shift, a kill sent during a death, a load between shifts longer than 60 s, and after a jumpscare at night, the rest of that night and the creature's own scares.
