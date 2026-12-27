# Tokio for How to Fish

`version.dll`, a native DLL for [How to Fish](https://store.steampowered.com/app/4001890/) (Dazed Games; Unity 6000.4, Mono, x64), built from this folder on the shared core (`native/core`). Game id `howtofish`: it connects to `ws://<address>:37893/howtofish` with the User-Agent `TokioHowToFish/<version>`. Its config is `TokioHowToFish.ini` and its log `TokioHowToFish.log`, both next to `How to Fish.exe`.

**The game's folder:** Steam's `How to Fish` folder holds a second one with the same name, and the exe is in that one: `steamapps/common/How to Fish/How to Fish/How to Fish.exe`.

**Testing it locally:** `cargo build --release` in `native/` builds `native/target/release/tokio_howtofish.dll` (the release ships it renamed). With the game closed, copy it next to `How to Fish.exe` as `version.dll`.

It gets into the game as Ball Picker's does, through Mono and `BeforeRenderHelper` (`native/ballpicker/README.md`).

## Who feels it

- **Up to four people play together, and one hosts.** Money, health, items, creatures and the boat are the host's to decide, so those actions need the streamer to host, or to play alone. A guest's game answers `not_now`.
- What happens to the streamer's own moves, view and hands works in anybody's game. The table marks those with "anyone".
- The money, the boat and the island are everybody's: the whole crew feels those.
- What viewers send is the game's own, so it counts as the player's: a boss they kill gives its trophy, new fish go in the journal, and Steam achievements unlock.

## When it answers what

- `not_in_game`: the main menu and the game's ending.
- `busy`, which Tokio sends again every second: the player is dead (`revive` is for then); the game is paused, a menu is open, or an island loads; another boss is there; the player isn't on the boat; their hands are empty, or hold nothing the action is for; nothing hangs on the line; there's no other land nearby to teleport to. An action that moves the player makes them let go of the boat's wheel first.
- `not_now`: what can't be done at all, like a volcano on an island without one, a boss's health without a boss, or more health with all of it.

The game goes on in the background, so Tokio's Test works while the streamer is in Tokio.

## Actions

Seconds add to the same effect still running, and only go by while the player can act. Effects on the same thing multiply. No amount has a cap but the percentages of a whole.

### Fishing

| Action                    | Amount  | What it does                                                                                                                                                                           | Game call                                                        |
| ------------------------- | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| `fish_rain`               | count   | Dead fish of the kinds the player's own bait catches fall around them, one in ten a drip one. 12 a second; from 80 lying on, the rest waits. A counter shows how many are left to sell | `GameInfo.GetSpawnable`, `Creature.ServerKillOnSpawn`, `SetDrip` |
| `quick_bites`             | seconds | Something bites half a second after the bait sinks                                                                                                                                     | `Bait.RandomizedCatchTime`                                       |
| `no_bites`                | seconds | Nothing bites                                                                                                                                                                          | `Bait.TimeUnderWater`                                            |
| `shiny_fish`              | seconds | Every fish that bites is a drip one                                                                                                                                                    | `WishboneUpgrade._shinyCreatureChance`                           |
| `heavy_fish`              | seconds | What bites weighs, and pays, four times as much                                                                                                                                        | `Item._syncedRandomWeight`                                       |
| `fast_reel`, `slow_reel`  | seconds | The reel turns three times as fast, or a third. Anyone                                                                                                                                 | `FishingRod._holdReelSpeed`                                      |
| `line_snap`               |         | What hangs on the line gets away. Anyone                                                                                                                                               | `FishingRod.ReleaseItem`                                         |
| `give_bait`, `steal_bait` | count   | More or less of the bait on the line. With the plain one, a random lure                                                                                                                | `PlayerInventory._ownedBaits`, `ServerSetCurBait`                |
| `cook_fish`, `burn_fish`  |         | The fish in the player's hands, just as it sells best, or burnt and worth nothing                                                                                                      | `Item.CookItem`                                                  |

### Money

| Action                      | Amount  | What it does                                                                | Game call                              |
| --------------------------- | ------- | --------------------------------------------------------------------------- | -------------------------------------- |
| `give_money`, `steal_money` | dollars | More or less of the crew's money                                            | `MoneyManager.AddMoney`, `RemoveMoney` |
| `cash`, `robbery`           | percent | The same, of what there is: `robbery` up to 100                             | The same                               |
| `give_euros`, `steal_euros` | euros   | The same with the money of the euro island                                  | The same                               |
| `double_pay`, `half_pay`    | seconds | What the player earns pays double, or half. What viewers give doesn't count | The same, right after each sale        |

### Weapons and tools

| Action                    | Amount  | What it does                                                                                                                                                                                                                | Game call                                                                                     |
| ------------------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| `<thing>_give`            |         | Into the player's hands, for good. What they held goes to a pocket, or to the ground when all are full. `<thing>` is `pistol`, `shotgun`, `smg`, `rifle`, `sniper`, `bow`, `knife`, `knuckles`, `rod`, `beer` or `dynamite` | `PlayerInventory.ServerTryStoreHeldItem`, `Item.SetSyncedHolder`, `PlayerHolding.SetHeldItem` |
| `<thing>_lend`            | seconds | The same until the time is up, wherever it is by then. It can't be sold, and one the player drops stays where it falls. All but `beer` and `dynamite`                                                                       | The same, `Item.DestroyItem`                                                                  |
| `random_item`             |         | Any of those, for good                                                                                                                                                                                                      | The same                                                                                      |
| `random_tool`             |         | Something else out of the player's pockets. Anyone                                                                                                                                                                          | `PlayerInventory.LocalTrySelectSlot`                                                          |
| `random_skin`             |         | Another look for what the player holds. Anyone                                                                                                                                                                              | `Server.SetItemSkin`                                                                          |
| `ammo_full`, `ammo_empty` |         | A full or an empty magazine. Anyone                                                                                                                                                                                         | `Weapon.Ammo`                                                                                 |
| `strong_hits`             | seconds | Shots, blades and fists do three times the damage. Anyone                                                                                                                                                                   | `_damage` of the bullet, the edge or the fists                                                |
| `steady_aim`, `bad_aim`   | seconds | Shots go straight and don't kick the view, or go off by up to 14°. Anyone                                                                                                                                                   | `Weapon._spread`, `BarrelAttachment._screenRecoilAmount`                                      |
| `strong_recoil`           | seconds | Each shot throws the player back. Anyone                                                                                                                                                                                    | `Weapon._recoilKnockback`                                                                     |
| `drop_item`, `throw_item` |         | What the player holds falls, or flies far away. Anyone                                                                                                                                                                      | `Item.Drop`                                                                                   |
| `drop_items`              |         | Everything the player carries falls around them                                                                                                                                                                             | `Server.DropAllItems`                                                                         |
| `tool_jam`                | seconds | The player's click does nothing: no shots, no hits, no reel. Anyone                                                                                                                                                         | The `PlayerLeftClick` input, off                                                              |
| `bare_hands`              | seconds | Nothing stays in the player's hands. Anyone                                                                                                                                                                                 | `PlayerInventory.LocalTrySelectSlot(-1)`                                                      |

### Health

| Action           | Amount  | What it does                                                                       | Game call                                       |
| ---------------- | ------- | ---------------------------------------------------------------------------------- | ----------------------------------------------- |
| `heal`, `hurt`   | percent | More or less health, `hurt` down to death                                          | `PlayerVitals.Heal`, `TakeDamage`               |
| `feed`, `starve` | percent | More or less in the stomach                                                        | `PlayerVitals.RestoreFullness`, `LowerFullness` |
| `poison`, `fire` |         | The game's own, which wear off by themselves: some 50 and 30 of the health         | `PlayerVitals.ApplyNewPoison`, `ApplyNewFire`   |
| `cleanse`        |         | Neither poison nor fire                                                            | `PlayerVitals._syncedPoison`, `_syncedFire`     |
| `invincible`     | seconds | Nothing hurts                                                                      | `PlayerVitals._invulnerableUntil`               |
| `kill`           |         | The game's real death                                                              | `PlayerVitals.TakeDamage`                       |
| `revive`         |         | Up again right where they fell, with all they carry. `not_now` while they're alive | `Server.ResurrectPlayer`                        |

### Creatures and bosses

| Action                                                | Amount  | What it does                                                                                                                                                                                                                                  | Game call                                        |
| ----------------------------------------------------- | ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| `piranhas`, `crabs`, `eels`, `drippers`, `angry_fish` | count   | Live ones around the player, four a second. `angry_fish` is any of ten kinds that bite. From 40 alive on, the rest waits, gulls too, and of the dead ones the last 40 stay. More than 20 of a kind have a line that says how many are to come | `GameInfo.GetSpawnable`, `Server.Spawn`          |
| `giant_fish`, `tiny_fish`                             | count   | Angry fish three times as big, tough and heavy, where the player looks, or a third of the size                                                                                                                                                | The same, `Transform.localScale`, `Creature._hp` |
| `gulls`                                               | count   | Seagulls that snatch the fish lying around                                                                                                                                                                                                    | The same, `Bird.SetAttackingFood`                |
| `dynamite`                                            | count   | Lit, around the player                                                                                                                                                                                                                        | The same, `Explosive.ObserverActivate`           |
| Twelve bosses (`BOSSES` in `src/game/world.rs`)       |         | One drops from the sky where the player looks. One at a time: the next waits. Each leaves by itself when its own time is up                                                                                                                   | The same                                         |
| `boss_heal`, `boss_hurt`                              | percent | More or less health for the boss that's there, of all it had                                                                                                                                                                                  | `Creature.HealBoss`, `Server.HitCreature`        |

### Moves, the boat and the islands

| Action                                                                     | Amount  | What it does                                                                      | Game call                                                                                         |
| -------------------------------------------------------------------------- | ------- | --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| `fast_walk`, `slow_walk`, `high_jump`, `low_gravity`, `freeze`, `slippery` | seconds | The player's speed, jump, fall and grip. Anyone                                   | `PlayerMovement`'s numbers                                                                        |
| `reverse_controls`, `reverse_look`, `jumping`, `crouch`                    | seconds | Get in the way. Anyone                                                            | `PlayerMovement._moveInput`, `PlayerCamera.SetSensitivity`, `PlayerMovement.Jump`, `_crouchInput` |
| `launch`, `push`, `spin`                                                   |         | Up, to a side, or around. Anyone                                                  | `PlayerMovement.Knockback`, `PlayerCamera._rot`                                                   |
| `teleport`, `to_start`                                                     |         | Somewhere else on the island, or where the game has players appear. Anyone        | `Player.LocalTeleport`                                                                            |
| `boat_launch`, `boat_push`, `boat_spin`                                    |         | The boat with the player on it: 8 m up, ahead, or twice around                    | `Boat.HiddenPhysicsRig`                                                                           |
| `motor_off`                                                                | seconds | The boat's motor turns and does nothing                                           | `BoatMotor.Force`                                                                                 |
| `next_island`, `last_island`                                               |         | Everybody goes there, with what they carry. After the last island comes the first | `OnlineIslandManager.TpToNextIsland`                                                              |
| `volcano`                                                                  |         | It rumbles for 3 seconds and erupts. Only on the island that has one              | `ObserverToLocalAdapter.EruptVolcano`                                                             |

### The view

All for some seconds, and in anybody's game: `slow_motion`, `fast_motion` (the whole game, on the streamer's computer), `upside_down`, `tunnel_vision`, `dizzy`, `earthquake`, `blackout`, `fog`, `sunset` (the game's own, from its ending) and `hide_hud` (the game's money, pockets and hearts: what viewers do still shows).

## On the screen

What just happened shows at the top, what still runs at the right with its seconds, and the fish of a rain that are still to be sold on one counter: the core's notices, in the lettering of the game's own money. They move under a boss's health while one is there, and hide with the game's own behind a menu.

## Checked in the game

Checked on 2026-12-27 on version 1.1.3, alone, with a stand-in for Tokio and the player saying what they saw:

- It loads, connects, and ran for over an hour, at 50 to 60 fps on the first island with the game held at 60, on a PC without a graphics card. It takes some 0.1 ms a frame, and `Player.log` has no exception.
- 500 piranhas in one gift came in as they died. That PC runs that island at 39 fps: 32 with 73 dead ones lying around, 24 with 44 alive too, and 36 after 120 piranhas and 40 sticks of dynamite with only the last 40 dead left.
- Every action ran, but not each thing of `_give` and `_lend`: the pistol, the shotgun, the rifle, the bow, the rod and the beer did. The numbers were read back from the game: money, health, baits, the weapon's damage and spread, the reel, the boat's speed, a boss's health.
- Three weapons lent in the same moment all arrive, one in the hands and two in the pockets, and leave when their time is up.
- A boss drops where the player looks, on the small first island as well as on the volcano's.
- All five islands: `next_island` goes through them, and `volcano` answers `not_now` on the four without one.
- `kill`, then `revive`: up again where they fell.
- The release build with the real Tokio, which found the game's folder and the mod in it: a fish rain from two followers, a lent rifle, a boss with the counter under its health, a wave that a pause ended, and a blackout.

Not checked: that nothing bites during `no_bites`, other players in the game, as host or guest, and a controller.
