# Tokio for PEAK

`version.dll`, a mod for [PEAK](https://store.steampowered.com/app/3527290/) (Team PEAK; Unity 6000.3, Mono). Its game id is `peak`. For streamers there's [a page on Tokio's website](https://tokio.ialfaro.com/docs/features/games/peak/), and the [root README](../../README.md) has the install.

It runs next to BepInEx, which many PEAK players have, and with any of the game's launch options: DX12, DX11 or Vulkan. The developers don't support mods in lobbies with console players.

## When it answers what

- `not_in_game`: the main menu, the airport, and the end screen once a climb is over.
- `busy`: you're dead (until a friend revives you or the climb ends), passed out, carried, being warped or still waking up on the beach; the game is paused; a status other than `curse` and `petrify` meets `invincible`; or a `storm` waits for you to reach the part of the area that has them. `heal` and `revive` still reach you when you passed out, and `revive` when you're dead.
- `not_now`: what this climb or area can't do, like a storm where there are none, or an action for the host when a friend hosts. Also a status that a skeleton can't get.

## Actions

Percentages are of a full stamina bar, up to 100. Counts stop at 10 (20 for `thorns`). Seconds add to the same effect still running, except for `camera_shake` and `scoutmaster`. Only you see the messages on the screen, not the lobby.

### Your scout

These reach only your own scout, whoever hosts the lobby.

| Action                                                           | Amount  | What it does                                                           |
| ---------------------------------------------------------------- | ------- | ---------------------------------------------------------------------- |
| `poison`, `cold`, `heat`, `drowsy`, `hunger`, `injury`, `spores` | percent | Adds that much of the status. A full bar makes you pass out            |
| `curse`, `petrify`                                               | percent | The same, but they last                                                |
| `thorns`                                                         | count   | Thorns to be pulled out                                                |
| `web`                                                            |         | A spider's web to struggle out of                                      |
| `shuffle_status`                                                 |         | Clears every status, then gives random ones for about half the bar     |
| `heal`                                                           |         | Clears the thorns and every status but curse and petrify               |
| `bonus_stamina`                                                  | percent | Adds bonus stamina                                                     |
| `drain_stamina`                                                  |         | Uses up all the stamina, the bonus too: a climber lets go              |
| `infinite_stamina`, `invincible`, `low_gravity`, `blind`         | seconds | The game's own effects                                                 |
| `fast`, `slow`                                                   | seconds | Twice or half the speed                                                |
| `numb`                                                           | seconds | Hides the stamina bar                                                  |
| `reverse_controls`                                               | seconds | Swaps forward with back and left with right, on the keyboard only      |
| `upside_down`, `tunnel_vision`, `camera_shake`                   | seconds | Turns the view over, narrows it to 25° or shakes it                    |
| `skeleton`                                                       | seconds | The Book of Bones. `not_now` when you're one already                   |
| `trip`                                                           |         | You fall over for 2.5 s                                                |
| `launch`                                                         |         | Straight up. The landing takes 30% of the bar at most                  |
| `balloons`                                                       | count   | Ties balloons to you                                                   |
| `pass_out`                                                       |         | You wake after 3 s, unless the bar is full                             |
| `kill`                                                           |         | Ends a solo climb, unless a checkpoint flag saves you                  |
| `revive`                                                         |         | Wakes you, or brings you back where you died. `not_now` when you're up |
| `checkpoint`                                                     |         | An extra life: plants a flag here, and your next death brings you back |
| `warp_camp`, `warp_friend`                                       |         | To the last campfire (or the beach), or to a random friend who's alive |
| `random_item`, `random_food`                                     |         | Something the island's luggage can hold, or a safe food                |
| `mystery_mushroom`                                               |         | Poisonous half the time                                                |
| `give_*` (`GIFTS` in `src/game/items.rs`)                        |         | That item, in your hands or on the ground when every slot is taken     |
| `drop_items`                                                     |         | Drops everything, the backpack too                                     |

With nobody else up, the game gives you 10 s after you pass out before you die. While Tokio is connected you have 60 s, as with a friend still up, so a viewer's help can arrive. Holding the interact key still gives up at once.

### Around you

These are in the world for everyone in the lobby, whoever hosts.

| Action                            | Amount  | What it does                                              |
| --------------------------------- | ------- | --------------------------------------------------------- |
| `luggage`                         |         | A closed luggage in front of you                          |
| `banana_peels`, `dynamite`        | count   | Peels to slip on ahead, or lit dynamite around you        |
| `bees`                            | count   | Angry swarms. They leave when they lose sight of everyone |
| `scorpions`, `beetles`, `zombies` | count   | Sent after you. Zombies die after two minutes             |
| `tumbleweeds`                     | count   | Thrown at you                                             |
| `tornado`                         |         | Follows you for up to two minutes                         |
| `scoutmaster`                     | seconds | Hunts you, as when his bugle calls him                    |

### The island

These change the climb for everyone, and work only when you host, as you do alone.

| Action         | Amount  | What it does                                                   |
| -------------- | ------- | -------------------------------------------------------------- |
| `storm`        | seconds | The area's own storm, now. One that's blowing lasts longer     |
| `night`, `day` |         | An hour after dusk or dawn                                     |
| `fog`          |         | "The fog rises", now                                           |
| `next_area`    |         | Takes everyone to the next area's campfire, as far as the Kiln |

## Checked in the game

From 2026-12-24 to 2026-12-27, on PEAK 3.2.0, alone:

- It starts next to BepInExPack_PEAK 5.4.75301, on DX12.
- Every action but `storm` and `warp_friend` ran, most within 50 ms, several at once too: 10 thorns, 10 balloons, 3 scorpions, 3 zombies, 2 swarms and 3 sticks of dynamite.
- A `poison` sent during `invincible` landed when it ended.
- `injury` with 100 made the scout pass out, and `revive` woke them after 16 s, past the game's own 10.
- `checkpoint` then `kill` brought the scout back to the flag.
- `next_area` went from the beach to the Kiln, stop by stop, then answered `not_now`. It unlocked no badges.
- 18 actions with the real Tokio, and one more after a pause.
- The messages and lines on the screen, through a death, passing out and the menu. They take 0.04 ms a frame.

**Not checked:** a storm blowing, anything with other players in the lobby (`warp_friend` too), reviving a dead scout, and a controller.
