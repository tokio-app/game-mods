# Tokio for PEAK

`version.dll`, a native DLL for [PEAK](https://store.steampowered.com/app/3527290/) (Team PEAK; Aggro Crab and Landfall; Unity 6000.3, Mono, x64), built from this folder on the shared core (`native/core`). Game id `peak`: it connects to `ws://<address>:37893/peak` with the User-Agent `TokioPeak/<version>`. Its config is `TokioPeak.ini` and its log `TokioPeak.log`, both next to `PEAK.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_peak.dll` (the release ships it renamed). With the game closed, copy it next to `PEAK.exe` as `version.dll`.

It gets into the game as Ball Picker's does, through Mono and `BeforeRenderHelper` (`native/ballpicker/README.md`), and runs next to BepInEx, which many PEAK players have. It works with any of the game's launch options: DX12, DX11 or Vulkan.

## Who feels it

- **The streamer's own scout** (`Character.localCharacter`): statuses, falls, items and the view. The game itself sends what others should see, so these work whoever hosts the lobby.
- **Everyone in the lobby:** creatures, dynamite and the other things left in the world. The storm, the time of day, the fog and the next area need the streamer to be the host.
- The developers don't support mods with console players (crossplay).
- What just happened shows at the top ("Ana (Rose): Poison 20 %"), and what still runs at the right, with its seconds: only on the streamer's screen, in the game's lettering. It's all hidden in the game's menu, which goes on behind it, and on the end screen. What came during the menu shows after it.

## When it answers what

- `not_in_game`: the main menu, the airport, and the end screen once a climb is over.
- `busy`, which Tokio sends again every second: the scout is dead (until a friend revives them, or the climb ends), passed out, carried, being warped or still waking up on the beach; the game is paused; or a status meets invincibility; or a storm waits for the scout to reach the part of the area that has them. `heal` and `revive` also reach a scout who passed out.
- `not_now`: what this climb or area can't do, like a storm where there are none.

## Actions

Percentages are of a full stamina bar, up to 100. Seconds add to the same effect still running. Counts stop at 10 (20 for thorns): each creature or item is one of the 1,000 network objects Photon gives a player.

| Action                                                                               | Amount  | What it does                                                                                           | Game call                                                                                                         |
| ------------------------------------------------------------------------------------ | ------- | ------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------- |
| `poison`, `cold`, `heat`, `drowsy`, `hunger`, `injury`, `spores`, `curse`, `petrify` | percent | Adds that much of the status. `curse` and `petrify` last, and a full bar makes the scout pass out      | `CharacterAfflictions.AddStatus`                                                                                  |
| `thorns`                                                                             | count   | Sticks thorns in the scout, to be pulled out                                                           | `CharacterAfflictions.AddThorns(0, count)`                                                                        |
| `web`                                                                                |         | A spider's web to struggle out of                                                                      | `AddStatus(Web, 0.25)`, what a spider gives                                                                       |
| `shuffle_status`                                                                     |         | Clears every status, then gives random ones for about half the bar, as Pandora's Lunchbox does         | `Affliction_Chaos`                                                                                                |
| `heal`                                                                               |         | Clears every status but curse and petrify, and the thorns                                              | `ClearAllStatus(true, true)`, `RemoveAllThorns()`                                                                 |
| `bonus_stamina`                                                                      | percent | Adds bonus stamina                                                                                     | `Character.AddExtraStamina`                                                                                       |
| `drain_stamina`                                                                      |         | Uses up all the stamina, the bonus too: a climber lets go                                              | `Character.SetExtraStamina(0)`, `CharacterData.set_currentStamina(0)`                                             |
| `infinite_stamina`, `invincible`, `fast`, `low_gravity`, `blind`, `numb`             | seconds | The game's own effects: `fast` doubles the speeds, `numb` hides the stamina bar                        | `Affliction.CreateBlankAffliction` with `totalTime`, `CharacterAfflictions.AddAffliction`                         |
| `slow`                                                                               | seconds | Half the walking and climbing speeds                                                                   | `CharacterMovement.movementModifier` and each `climbSpeedMod`, −0.5 and back                                      |
| `reverse_controls`                                                                   | seconds | Swaps forward with back and left with right, on the keyboard                                           | `CharacterInput`'s four static movement actions, swapped and put back                                             |
| `upside_down`, `tunnel_vision`                                                       | seconds | Turns the view over, or narrows it to 25°                                                              | The main camera, changed just before each frame is drawn                                                          |
| `camera_shake`                                                                       | seconds | Shakes the view                                                                                        | `GamefeelHandler.AddPerlinShake`                                                                                  |
| `skeleton`                                                                           | seconds | The Book of Bones, for a while. `not_now` for one already                                              | `CharacterData.SetSkeleton`                                                                                       |
| `trip`                                                                               |         | Falls over for 2.5 s                                                                                   | `Character.Fall`                                                                                                  |
| `launch`                                                                             |         | Straight up, as the scout cannon does. The landing takes 30% of the bar at most                        | `Fall`, `CharacterMovement.CapFallDamage`, `Character.AddForce`                                                   |
| `balloons`                                                                           | count   | Ties balloons to the scout                                                                             | `CharacterBalloons.TieNewBalloon`                                                                                 |
| `pass_out`                                                                           |         | Passes out. The game wakes them after 3 s, unless the bar is full                                      | `Character.PassOutInstantly`                                                                                      |
| `kill`                                                                               |         | Dies, which ends a solo climb. A checkpoint flag still saves them                                      | `Character.DieInstantly`                                                                                          |
| `revive`                                                                             |         | Wakes a scout who passed out, or brings a dead one back where they died. `not_now` when they're up     | `heal`'s, or `Character.Revive`                                                                                   |
| `checkpoint`                                                                         |         | An extra life: plants a checkpoint flag here, and the next death brings them back to it                | `Flag_planted_checkpoint`, `CheckpointFlag.Initialize`                                                            |
| `warp_camp`                                                                          |         | Back to the last campfire, or the beach                                                                | `MapHandler.CurrentBaseCampSpawnPoint`, `Character.WarpPlayer`                                                    |
| `warp_friend`                                                                        |         | To a random friend who's alive                                                                         | `Character.AllCharacters`, `WarpPlayer`                                                                           |
| `random_item`, `random_food`, `mystery_mushroom`                                     |         | Something the island's luggage can hold, a safe food, or a mushroom that's poisonous half the time     | `LootData.GetAllItemsInPool`; `PhotonNetwork.InstantiateItem`, `Item.Interact`                                    |
| `give_*` (`GIFTS` in `src/game/items.rs`)                                            |         | That item, in the hands or on the ground when every slot is taken                                      | The same                                                                                                          |
| `drop_items`                                                                         |         | Drops everything, the backpack too                                                                     | `CharacterItems.DropAllItems(true)`                                                                               |
| `luggage`                                                                            |         | A closed luggage in front of the scout                                                                 | `InstantiateItem` of a random luggage                                                                             |
| `banana_peels`, `dynamite`                                                           | count   | Peels to slip on ahead, or lit dynamite around the scout                                               | `InstantiateItem`, `Dynamite.LightFlare`                                                                          |
| `bees`, `scorpions`, `beetles`, `zombies`                                            | count   | Sends them after the scout. Bees leave when they lose sight of everyone, zombies die after two minutes | `PhotonNetwork.Instantiate`, then `BeeSwarm.GetAngry`, `Mob.SetForcedTarget` or `MushroomZombie.SetCurrentTarget` |
| `tumbleweeds`                                                                        | count   | Throws tumbleweeds at the scout                                                                        | `TumbleWeed` with its `Rigidbody.linearVelocity` set                                                              |
| `tornado`                                                                            |         | A tornado that follows the scout, for up to two minutes                                                | `Tornado`, with the scout's hip as its `targetParent`                                                             |
| `scoutmaster`                                                                        | seconds | Sends the Scoutmaster after the scout, as his bugle does                                               | `Scoutmaster.SetCurrentTarget`                                                                                    |
| `storm`                                                                              | seconds | The area's own storm, now. One that's blowing lasts longer. Host only                                  | `WindChillZone.untilSwitch`, which the host's game acts on for everyone                                           |
| `night`, `day`                                                                       |         | An hour after dusk or dawn. Host only                                                                  | `DayNightManager.timeOfDay`                                                                                       |
| `fog`                                                                                |         | "The fog rises", now. Host only                                                                        | `OrbFogHandler`'s `StartMovingRPC`                                                                                |
| `next_area`                                                                          |         | Takes everyone to the next area's campfire, as far as the Kiln. Host only                              | `MapHandler.JumpToNextSegment`                                                                                    |

**The last minute:** with nobody up, the game gives a passed-out scout 10 s before they die, too few for a viewer's help to arrive. While Tokio is connected they have 60 s, as with a friend still up (`CharacterData.deathTimer`). Holding the interact key still gives up at once.

## Checked in the game

Checked on 2026-12-24 on PEAK 3.2.0, alone, with a stand-in for Tokio and the player saying what they saw:

- It loads, connects, and says `Ticking on the game's frames.` 7 to 9 s later. Next to BepInExPack_PEAK 5.4.75301, on DX12, both start: BepInEx's log ends with "Chainloader startup complete".
- Every action but `storm` and `warp_friend` ran, each within 0.8 s, most within 50 ms, and `Player.log` has no exception from them. Several at once too: 10 thorns, 10 balloons, 3 scorpions, 3 zombies, 2 swarms and 3 sticks of dynamite.
- A poison sent during `invincible` waited (`busy`) and landed when it ended.
- Alone, `injury` with 100 made the scout pass out, and `revive` woke them after 16 s, past the game's own 10.
- Alone, `checkpoint` then `kill` brought the scout back to the flag. Without a flag, `kill` ends the climb at once, and `revive` comes too late.
- `next_area` went from the beach to the Kiln, stop by stop, and then answered `not_now`. It unlocked no badges.

The first `tornado` crashed the game: its target was set through a wrong pointer (`Field::set`, fixed). It has run since.

Checked on 2026-12-26 with the real Tokio and the shared core's `stop`, which has nothing to end here: 18 actions, and one more after a pause.

Checked on 2026-12-27 with a stand-in for Tokio: the messages and the lines, over a poison, a launch, blindness, the Scoutmaster's hunt and a death; with the menu open and right after it; and with the scout passed out, under the bar the game has there. It takes 0.04 ms a frame.

Not checked: a storm blowing (that day's island had one only in part of Roots, and the scout was outside it), `warp_friend` and everything else with other players in the lobby, reviving a dead scout, and a controller.
