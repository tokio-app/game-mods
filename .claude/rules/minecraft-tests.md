---
paths:
  - "minecraft/src/test/**"
  - "minecraft/src/gametest/**"
---

# The Minecraft mod's tests

- **Unit tests** (`src/test`): the connection against Java-WebSocket standing in for Tokio. No Minecraft classes, so they're fast.
- **Server game tests** (`src/gametest`):
  - They run Tokio's command forms (`PROTOCOL.md` and Tokio's `gameCommands`) through the game's command dispatcher with mock players.
  - They need `eula = true` in `build.gradle`, which agrees to the Minecraft EULA. The user agreed to it for these tests.
  - `HazardsTest` starts `Meteor.fall` and `Laser.fire` itself: game tests have no world host, so `/tokio` isn't reachable there. Its tests pad their area so the blasts can't reach other tests, and force-load the chunks a meteor starts in, since a test loads only its own. A test whose player is above its structure needs `skyAccess`: otherwise the barrier ceiling over the structure is the ground under them.
  - The mod is client-only, so the game test server never runs `Tokio.onInitialize` or loads its mixins.
    - A test ticks what it registers itself, as the super laser test ticks `Night` and `MorphTest` ticks `Morph`.
    - The test mod loads `tokio.mixins.json` itself (`"environment": "server"`).
  - The super laser tests run in their own batch, `tokio-test:noon` (`src/gametest/resources/data/tokio-test/test_environment/`), which starts at noon, since other tests set the time. They share its one night.
  - The test of `Night` alone runs in `tokio-test:noon_alone`, as any super laser beside it would hold the night. The first batch can start after its noon has run on, so that test compares the day with the hour it started at.
  - The sun tests run in `tokio-test:noon_morph`, out of the super lasers' night: the morph's, and `SpawnedTest`'s zombie that doesn't burn and spider that keeps attacking. The zombie test checks Tokio's zombie each tick for 200 ticks, beside one the test spawns that must catch fire, and clears the weather first.
  - `SpawnedTest` runs Tokio's summons through `CommandRunner` and checks the tag, and each family's grace and target after it (`afterTheirGrace`: no target each tick of the grace, even when told to, then the player). Those tests wait out the grace, so they get `maxTicks = 100` (a test gets 20). A magma cube's touch is checked on a player in the world (`HostOnlyTest.inTheWorld`), aged past the grace by `tickCount`. `CommandRunnerTest` has the chicken jockey's two forms, and the hazards Tokio builds from vanilla commands: the launch's clearing, the traps, the lava lake, the hole and the inventory clear. Each runs twice, so a second run over the first's blocks still succeeds.
  - `MockPlayer` has no connection, so it skips what a server player sends through one: its effects, the invulnerability check, combat and damage notices, and death. Tokio's hostile mobs attack it once their grace is over, in every test that runs that long, and it never dies. `/clear` updates the crafting grid through the connection, so its test uses the game's own `makeMockServerPlayerInLevel` and removes that player after.
  - `HostOnlyTest` checks Only the host with a host and another player beside them. Game tests have no host, so each test makes one (`setSingleplayerProfile`) for the tick it runs in, checks it all within that tick and removes its players, so no other test sees them. Its mobs are aged past their grace (`tickCount = Spawned.GRACE_TICKS`) before their targets are checked.
    - Its players are in the world, as blasts, bolts and fangs find their victims there; mock players aren't. The game's `makeMockServerPlayerInLevel` is creative, so they're its own: survival, 200 health so a blast at their feet doesn't kill them, and no spawn invulnerability.
    - It ticks the bolt, the fangs and a meteor itself, and sets TNT off with `explode`. Each check has a control the world made, which does reach the other player.
  - `ShotsTest` and `StrikesTest` run the morphs' attacks on mock players. They hold the key with `Attacks.held`, tick `Morph.tick`, and turn their players back at the end, so no key fires on into another test. `ShotsTest` takes each shot out of the world as it comes and counts ticks from the attack's start.
    - Their host-only checks make a host and a guest as `HostOnlyTest` does, beside a control the world made. An arrow skips its owner until it's clear of them, so those set `leftOwner` by reflection. Damage immunity is `damageCooldownTime` in 26.3.
    - A test's barriers stand 8 blocks out: they stop a look that doesn't go through walls, and a mob against them suffocates, so targets stand closer.
- **Client game tests** (`src/gametest`, the `fabric-client-gametest` entrypoint), `./gradlew runClientGameTest`:
  - `MorphClientTest` turns the host of a real singleplayer world into mobs through `CommandRunner` and takes screenshots, in third person and first person. They land in `build/run/clientGameTest/screenshots/`; look at them after a change to how morphs are drawn.
  - It also checks that every kind of mob is drawn as itself (`MorphLooks.drawnAs`).
  - `HostOnlyClientTest` fires a super laser at the host: night on their client's clock while the world's stays at noon, then the world's own clock again. Then it checks a meteor shower's particles on Minimal and on All, set by saving the options, which tells the server as the options screen does. Its screenshot of the night lands beside the morphs'.
  - `AttackClientTest` has the host, as each mob whose attack shows, hold the attack key (`AttackKey.key()`) at a still iron golem: the wither's skulls, the ghast's open mouth and fireball, the blaze's burst, the Warden's boom, the guardian's beam, the evoker's fangs, and the creeper's blast, which spares the host. The camera behind the host lines up with their aim, so the mob would hide the golem: the host stands on a pillar and turns 35° aside after each shot or during the windup. Its screenshots are `attack-*`.
  - `GraceClientTest` sends twenty chicken jockeys as Tokio sends a Spawn mob step of 20 (one every 5 ticks), then checks that none hurts the host in its grace and that they do after. The host has 100 health and Resistance IV, so they live to the end, and looks up so the front camera shows the crowd from above. Its three screenshots (`grace-*`) show the wait and the attack.
  - They open a game window, so `build` and the Release workflow don't run them. Fabric filters them only by mod id (`fabric.client.gametest.modid`), so to run one alone, list only it under `fabric-client-gametest` in the test mod's `fabric.mod.json` for that run.
- **Against Tokio:** run Tokio's built app with **Minecraft** on (its `drive-app` skill) and `./gradlew runClient`. Open a world, type `/tokio connect`, and use **Test** on the Games page.
