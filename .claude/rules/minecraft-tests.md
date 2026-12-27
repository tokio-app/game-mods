---
paths:
  - "minecraft/src/test/**"
  - "minecraft/src/gametest/**"
---

# The Minecraft mod's tests

- **Unit tests** (`src/test`): the connection against Java-WebSocket standing in for Tokio. No Minecraft classes, so they're fast.
- **Against Tokio:** run Tokio's built app with **Minecraft** on (its `drive-app` skill) and `./gradlew runClient`. Open a world, type `/tokio connect`, and use **Test** on the Games page.

## Server game tests

They run Tokio's command forms (`PROTOCOL.md` and Tokio's `gameCommands`) through `CommandRunner` with mock players. They need `eula = true` in `build.gradle`, which agrees to the Minecraft EULA; the user agreed to it for these tests.

- The mod is client-only, so the game test server never runs `Tokio.onInitialize` or loads its mixins. A test ticks what that registers itself (`Night`, `Morph`), and the test mod loads `tokio.mixins.json` (`"environment": "server"`).
- There's no world host, so `/tokio` isn't reachable: tests call `Meteor.fall`, `Laser.fire` and `Morph.start` themselves. One that needs a host (`HostOnlyTest`, the host-only checks in `ShotsTest` and `StrikesTest`) makes one with `setSingleplayerProfile`, checks all within one tick and removes its players, so no other test sees them. Each check has a control the world made, which does reach the other player.
- **Players:**
  - `MockPlayer` has no connection and isn't in the world's player list, so blasts, bolts and fangs don't find it. It never dies, and Tokio's hostile mobs attack it once their grace is over, in every test that runs that long.
  - `HostOnlyTest.inTheWorld` gives one they do find: survival, 200 health and no spawn invulnerability, which the game's `makeMockServerPlayerInLevel` (creative) lacks.
  - `/clear` updates the crafting grid through the connection, so its tests use `makeMockServerPlayerInLevel`, and remove that player after.
- **Area:** a test loads only its own chunks, so one with a meteor force-loads those it starts in, and one with blasts pads its area so they can't reach other tests. A player above their structure needs `skyAccess`: otherwise the barrier ceiling over it is the ground under them. The barriers stand 8 blocks out: they stop a look that doesn't go through walls, and suffocate a mob against them, so targets stand closer.
- **Time of day** (batches in `src/gametest/resources/data/tokio-test/test_environment/`, since other tests set the time):
  - `tokio-test:noon`: the super laser tests, which share its one night.
  - `tokio-test:noon_alone`: the test of `Night` alone, as any super laser beside it would hold the night. The first batch can start after its noon has run on, so it compares the day with the hour it started at.
  - `tokio-test:noon_morph`: the sun tests, out of the super lasers' night.
- **Grace:** a test that waits it out needs `maxTicks` (a test gets 20 ticks). One that checks targets or touch in a single tick ages its mob with `tickCount = Spawned.GRACE_TICKS`.
- `CommandRunnerTest` runs each hazard Tokio builds from vanilla commands twice, so a second run over the first's blocks still succeeds.
- `ShotsTest` and `StrikesTest` hold the key with `Attacks.held` and turn their players back at the end, so no key fires on into another test.
- An arrow skips its owner until it's clear of them, so the host-only checks set `leftOwner` by reflection. Damage immunity is `damageCooldownTime` in 26.3.

## Client game tests

`./gradlew runClientGameTest` (the `fabric-client-gametest` entrypoint) plays a real singleplayer world, sending commands as Tokio does. It opens a game window, so `build` and the release workflow don't run it.

- Look at the screenshots, in `build/run/clientGameTest/screenshots/`, after a change to how something is drawn:
  - `MorphClientTest`: the host as mobs, in third and first person. It also checks that every kind is drawn as itself (`MorphLooks.drawnAs`).
  - `AttackClientTest` (`attack-*`): each family's attack at a still iron golem. The camera behind the host lines up with their aim, so the mob would hide the golem: the host stands on a pillar and turns 35° aside after each shot or during the windup.
  - `HostOnlyClientTest`: a super laser's night on the host's screen while the world's clock stays at noon, and the meteors' particles on Minimal and on All.
  - `GraceClientTest` (`grace-*`): twenty chicken jockeys, 5 ticks apart as Tokio sends them, wait out their grace, then attack. The host has 100 health and Resistance IV to live to the end, and looks up so the front camera shows the crowd from above.
- Fabric filters them only by mod id (`fabric.client.gametest.modid`). To run one alone, list only it under `fabric-client-gametest` in the test mod's `fabric.mod.json` for that run.
