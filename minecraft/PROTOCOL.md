# Protocol

How the mod and Tokio talk. Tokio's side is `MinecraftConnection` (`src/main/services/games/minecraft.ts` in `tokio-app/tokio`), which also serves Minecraft Bedrock Edition over the same socket. Change both sides together.

## Connecting

- While **Minecraft** is on in Tokio's Games page, Tokio listens for WebSockets on port **37892** (`MINECRAFT_PORT`), on every network interface.
- The player types `/tokio connect [address]` in the world. The mod opens `ws://<host>:<port>/`, default `localhost:37892`.
- The mod offers the subprotocol **`tokio.java.v1`** (`MINECRAFT_JAVA_PROTOCOL` in Tokio). Tokio selects it, which is how it tells the mod from Bedrock and skips Bedrock's encryption handshake.
- The mod sends no `Origin` header. Tokio refuses upgrades that carry one, so web pages can't take the socket.
- There is no handshake: once the socket opens, Tokio counts the game as connected and can send commands.
- Tokio keeps one game at a time: a new connection, Java or Bedrock, replaces the old one.

## Frames

Text frames of JSON, both ways. Either side ignores frames it doesn't understand.

### Tokio → mod: run a command

```json
{
  "header": {
    "version": 1,
    "requestId": "6c0f3a5e-…",
    "messageType": "commandRequest",
    "messagePurpose": "commandRequest"
  },
  "body": {
    "version": 42,
    "commandLine": "summon minecraft:zombie ~ ~ ~ {CustomName:\"Lucia\"}",
    "origin": { "type": "player" }
  }
}
```

It's the same frame Tokio sends Bedrock. The mod reads `header.requestId` and `body.commandLine` and ignores the rest. `commandLine` has no leading slash.

### Mod → Tokio: how it went

One answer per request, in any order:

```json
{
  "header": { "requestId": "6c0f3a5e-…", "messagePurpose": "commandResponse" },
  "body": { "statusCode": 0, "statusMessage": "Summoned new Zombie" }
}
```

- `statusCode` is `0` when the command ran and `-1` when it failed.
- `statusMessage` is the game's last feedback line on success, or why it failed. It's shown in Tokio as is, so keep it short and plain.

A `commandLine` that starts with `enableencryption` is Bedrock's handshake, from a Tokio that doesn't know this protocol. The mod doesn't run it, and answers `statusCode` `-1` and "Update Tokio to use the Java mod."

## Running commands

- Commands run in the world's server thread, in the order they come, as the world's host player, at their position (`~` and `@s` are the player).
- They run with gamemaster permission (level 2, as command blocks), whatever the world's **Allow Commands**.
- Their feedback only goes back to Tokio, not to the chat or to operators.
- A command that comes while the host isn't in the world fails with "The player isn't in the world yet.", and one that comes as the world closes with "The world is closing."
- `/time set` that fails because the clock is already at that time (26.3 refuses it, as when an action on every gift sets night twice in one tick) counts as run. The mod tells that error by its translation key, so it works in any language.

### The mod's own commands

Tokio's Java hazards (**Meteor** and the lasers), **Turn into mob** and **Back to normal** send these, and a command step can too. They need gamemaster permission.

- `tokio meteor [count]`, 1 to 100 and 1 by default, answers "A meteor is falling." or "5 meteors are falling."
- `tokio laser [super [duper]]` answers "A laser is aiming at you.", "A super laser is aiming at you." or "A super duper laser is aiming at you." Hazards answer at once and play out over the next few seconds.
- `tokio morph <mob> [seconds]` answers "Turned into Zombie." or "Turned into Zombie for 30 seconds.", with the mob's name in the game's language.
  - `<mob>` is an entity id, `zombie` or `minecraft:zombie`. Anything that isn't a living mob fails ("TNT isn't a mob.").
  - `seconds` is 1 or more. Without it, the morph lasts until `tokio unmorph`.
  - While a timed morph runs, a new one waits its turn and answers "Turns into Zombie next, for 10 seconds." or "Turns into Zombie after 2 other forms."
- `tokio unmorph` drops the waiting ones too, and always answers "Turned back.", even when the player wasn't a mob.

### What commands leave in the world

- The mod tags each entity a command adds `tokio`, passengers included, and the tag is saved with it. Mobs the world spawns, and the player's own commands, aren't touched.
- Tagged mobs never burn in daylight; fire and lava still burn them. For their first second they go after no one. Then the hostile ones (the game's `Enemy` mobs, with endermen, zombified piglins and piglins) go after the host and stay on them.
- What commands make targets, hurts and pushes the host alone, never another player in a LAN world, but for an evoker's vexes and a ravager's roar. Only the host gets the meteors, the lasers and a super laser's night, which never changes the world's clock. Broken blocks, fire, lava and traps are everyone's.

## Limits

- Tokio keeps at most 50 commands in flight and fails a command that gets no answer in 10 seconds. The mod answers every request.
- Viewer text reaches commands cleaned by Tokio (no quotes, backslashes, brackets, braces, `§`, `@`, `*` or control characters, with line breaks turned into spaces), so it can't break out of a name.

## Closing

| Code | Who   | When                                                                         |
| ---- | ----- | ---------------------------------------------------------------------------- |
| 1000 | mod   | `/tokio disconnect`, or the world closes                                     |
| 1001 | Tokio | **Minecraft** was turned off in Tokio ("Minecraft was turned off in Tokio.") |
| 4000 | Tokio | another game connected to Tokio ("Another game connected to Tokio.")         |

The mod tells the player when the connection ends, with Tokio's reason when there is one. It never reconnects by itself: the player types `/tokio connect` again.
