---
paths:
  - "minecraft/src/main/**"
  - "minecraft/build.gradle"
  - "minecraft/gradle.properties"
  - "minecraft/PROTOCOL.md"
  - "minecraft/README.md"
---

# The Minecraft mod

`README.md` has what each command, hazard and morph does for the player; the classes' comments have their numbers.

- `PROTOCOL.md` is the contract with Tokio. Change it, and Tokio's `MinecraftConnection` and its `.claude/rules/minecraft-connection.md`, together.
- Keep the README's `/tokio connect` in step with `MINECRAFT_CONNECT_COMMANDS` in `../tokio`.
- `TokioClient` gets frames on the JDK's HTTP client threads. Only the server thread may touch the world: `Commands.run` hops to it (`MinecraftServer.execute`) and completes there.
- `/tokio` is only for the singleplayer owner: a LAN guest could point the host's world at their own socket and run commands with the host's permission. The hazards and morphs also need gamemaster permission, which Tokio's commands have, so a world without cheats can't use them as free TNT.

## Only the host

What Tokio's commands make, and the hazards, reach the world's host alone (the user's call): no other player in a LAN world is targeted, hurt or pushed by them, or gets the hazards. What they leave (broken blocks, fire, lava, traps, anvils, the mobs themselves) is everyone's.

- `Host.tokios`: an entity is Tokio's when it's tagged (`Spawned`) or its owner is (`TraceableEntity`: a Tokio skeleton's arrow). An explosion is when its direct or indirect source is, or it's one of the mod's own (`Host.blast`).
- `Host.isOther` is false in a world without an owner, as in game tests, so nothing changes there.
- The mixins ask `Host.spares`: another player is spared by anything of Tokio's, and the owner by what their own morph's attack made (tagged, with an owner).
- Each way to hurt has its own mixin: blasts (`ServerExplosionMixin` the damage and push, `ServerLevelMixin` the mod's own particles, sound and push), lightning, evoker fangs, and projectiles (`canHitEntity`, which every projectile's own override calls). Splash potions and clouds have theirs, as they reach what's around them, not what they hit.
- `DragonFireballMixin` tags a tagged fireball's breath. A Tokio dragon's breath is Tokio's through its owner.
- Not covered: an evoker's vexes, which spawn after the command, untagged, and a ravager's roar.

## Hazards

- Each `Hazard` is a block display that runs itself in `tick()` on the server. Everything in it is vanilla: don't add registry content (entities, blocks, particles), or a vanilla client couldn't join.
- Only the host's client gets it. Send its particles and sounds through `Hazard.particles` and `Hazard.sound`: they go to the host alone, and the particles follow the host's Particles setting here (`Host.particlesShown`), since `overrideLimiter`, which shows a trail from 512 blocks, makes the client draw every one it gets.
- `LaserRenderer` draws the block displays named `Laser.BEAM` as beacon beams, and every other as the game does. Glass plates for rings and an impact disc were tried and dropped: up close they read as floating panes.
- **A super laser's night** (`Night`) is only on its host's screen. Never change the world's clock: other players, mob spawning and the save go by it.
  - Each super laser holds the night every tick it ticks (`Night.hold`). Don't count lasers in and out: one left outside the area the world simulates stops ticking without ending, and a count kept it night for good.
- What must not be saved goes on `SERVER_STOPPING`, before the world saves: a super laser's light blocks, and the morphs.

## Morphs

- `Morph.LOOK` and `Attacks.WINDUP` are Fabric attachments, synced and never saved. `Tokio.onInitialize` touches each first: a client reports the synced attachments it knows as it joins. Vanilla clients report none, so LAN guests without the mod still join, and see a player.
- The stats, size and sounds come from `Morph.instance`, a mob made but never added to the world, one per kind per side.
- Nothing is saved, so a crash can't leave a morph behind: the stats are transient modifiers, and the hidden effects last 3 seconds and are renewed. The flying speed is the exception, saved with the player, so `Morph.joined` puts it back.
- `Morph` ports `Mob.isSunBurnTick`, `Mob.burnUndead`, `WaterAnimal.handleAirSupply` and `EnderDragon.checkWalls` to the player.
- The mixins work on both sides, as the host's client and its integrated server share the JVM and the synced look. The size must hold on both: players move on their own client.
- The game never nudges a growing player out of blocks, so `Morph.resize` does. The game's own search for room (`fudgePositionAfterSizeChange`) is only for up to 4×4: past that it held the world for minutes on a dragon beside terrain, so a bigger mob rises until it fits.
- Sounds are played by the mob's instance where the player stands (`Strikes.mob`) or at the player, for everyone: a player's own `playSound` skips the player.
- `MorphLooks` swaps each morphed player's extracted state for one from a client-only copy of the mob, on `LevelExtractionEvents.END_EXTRACTION`. Don't hook `EntityRenderDispatcher.extractEntity` itself: the local player's own state must stay an `AvatarRenderState`.
- An exception while extracting crashes the game, so a kind that throws is logged once and drawn as a player from then on. One whose tick throws is kept still.
- A morph outlives death and leaving the End (the user's call). Its time stands still while the player is dead, and `AFTER_RESPAWN` puts it, and the waiting ones, on the new player. The dead body leaves the world 20 ticks in (`RemovalReason.KILLED`), which isn't the player leaving.
- **Waiting** (the user's call): while a timed morph runs, new ones line up and start in turn, each with its own seconds. One without seconds gives way at once to the next. Whatever else ends the morph drops the line.

### Attacks

- They're on a key, R by default, not left-click (the user's call). Its texts are only in `lang/en_us.json`.
- `Shots` has the projectiles, `Strikes` the rest and `Hits` what each mob's `doHurtTarget` adds to a melee hit, all with the game's own numbers, sounds and spots.
- `WINDUP` holds the id of what the attack is aimed at, or 0, from the start of a windup or burst to the last shot. `MorphLooks.charge` draws it on the player's copy, which stays silent: the server plays the sounds.
- The Warden's boom and the evoker's fangs go after what the player aimed at as they pressed the key, wherever it goes, as the mobs go after their target. The other shots aim where the player looks as they fire.
- They never hurt a player. `Attacks.own` tags what they make, before it's added, so `Host.spares` spares the other players and the shooter; `Attacks.aimed` never picks a player; the creeper's blast spares them all.
- The player owns what they fire, so kills are theirs. No vexes: they'd attack their summoner. A blaze's fireballs start fires whatever `mob_griefing` says, as the game's do for a player; the blasts follow it.

## Mobs Tokio spawns

- `CommandRunner` runs each command inside `Spawned.during`, and `ServerLevelMixin` tells it of every entity `ServerLevel.addEntity` takes meanwhile, passengers included. Not Fabric's `ENTITY_LOAD`: it also fires for entities loaded with their chunk.
- Each gets the scoreboard tag `tokio` (`Spawned.TAG`), saved with it, so all this still holds after the world reopens.
- `MobMixin` cancels `Mob.burnUndead` for tagged mobs, which also keeps their helmets from wearing down. Not fire resistance: fire and lava must still burn them.
- **Grace** (`Spawned.GRACE_TICKS`, 1 second, the user's call after trying 2): a tagged mob that young goes after no one, as it appears at the host's feet and a crowd's first hits could kill at once.
  - `Mob.canAttack` is false, so it has no target, and a creeper with none doesn't swell. Slimes, magma cubes and sulfur cubes hurt by touch with no target, so `AbstractCubeMobMixin` stops that.
  - The age is `tickCount`, which isn't saved: a mob loaded with its chunk gets a new grace.
- **Hostile** means the game's `Enemy` marker, so endermen, zombified piglins and piglins too; wolves, bees, iron golems and other neutral mobs are left alone. Hostile ones target the host once their grace is over, not before: `setTarget` keeps only what `canAttack` allows. Some need more than `setTarget` (`Spawned.attack`):
  - `NeutralMob` monsters (endermen, zombified piglins) drop a target they aren't angry at.
  - Brain-driven ones (piglins, brutes, hoglins, zoglins, the Breeze, the Creaking) need the `ATTACK_TARGET` and `ANGRY_AT` memories. `ANGRY_AT` has no expiry, so piglins stay on a host in gold.
  - The Warden needs the anger a hit gives, then `setAttackTarget`: anger alone would make it roar first.
  - Spiders drop their target in daylight about 1 tick in 100, so `SpiderAttackGoalMixin` keeps them at it.
  - The dragon's phases ignore its target, so it flies as it would.
- No tagged mob ever goes after a player but the host: every target goes through `Mob.canAttack`, the goals', the brains' and `setTarget`'s. The Warden's anger picks its own, so `WardenMixin` does the same in `canTargetEntity`.
