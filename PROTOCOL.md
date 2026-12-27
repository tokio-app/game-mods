# Protocol `tokio.mod.v1`

How a native mod and Tokio talk (the Minecraft mod speaks Tokio's Java protocol, in `minecraft/PROTOCOL.md`). Tokio is the server and the game a client. Tokio's side is its mod games socket (`MODS_PORT`, `MOD_PROTOCOL` and `MOD_ACTIONS` in `tokio-app/tokio`), and its docs mirror this file. Change both sides together. `native/playrooms` implements the mod's side (`protocol.rs`, `connection.rs`).

## Connecting

- While a mod game is on in Tokio's Games page, Tokio listens for WebSockets on port **37893** (`MODS_PORT`), on every network interface.
- The mod connects to `ws://<address>:37893/<game>`, where `<game>` is the game's id in Tokio (`playrooms`). The address comes from the mod's config, `127.0.0.1` by default.
- It offers the subprotocol **`tokio.mod.v1`**, sends no `Origin` header, and sends `User-Agent: Tokio<Game>/<version>` (`TokioPlayrooms/0.1.0`), which Tokio logs.
- Tokio refuses the handshake with:
  - 403 for a request with an `Origin`, so web pages can't take the socket;
  - 404 for a path that isn't `/<game>` of a known game that's turned on;
  - 400 when `tokio.mod.v1` isn't offered.
- While not connected, the mod tries again every 5 s. It logs a failure only when it differs from the last one.
- One socket per game. A new one replaces the old, which Tokio closes with 4000 "Another copy of the game connected to Tokio.". Turning the game off closes it with 1001 "<Game> was turned off in Tokio.". The mod logs the close code and reason.
- After a 4000 the mod stops trying until the game restarts; otherwise two copies would take the socket from each other every 5 s.

## Messages

JSON text frames, one object each. Either side ignores fields it doesn't know. A message may come split over several frames.

### Tokio → mod: run an action

```json
{
  "id": 7,
  "action": "blackout",
  "amount": 10,
  "who": "Ana",
  "cause": "Rose",
  "name": "Blackout",
  "text": "Blackout 10 s"
}
```

- `id` is a positive integer, unique per connection.
- `action` is one of the game's action ids (`native/<game>/README.md`).
- `amount` comes only for actions that take one: a whole number from 1 to 100,000,000. The mod ignores it on other actions.
- `waiting` comes with an amount when Tokio has more of the same action to bring: what they add up to, without the ones on their way. It's for the game to show how much of what viewers sent is left, like the balls of a rain. A request without it says that nothing more waits.
- `counts` is what the action brings, in Tokio's language ("Balls"), when the game shows several actions on one counter: `waiting` then has all of theirs. Up to 30 characters.
- `who` (the viewer who set it off, up to 50 characters) and `cause` (what they did, up to 60) come when Tokio has them. They're for the game to show, like the viewer's name in its own notices; the mod trims them and ignores blank ones.
- `name` (the action's name) and `text` (the same with its amount) come in Tokio's language for every action it lists. They're for the game to show too, up to 60 characters each: what just happened, and what still runs.
- A message without a valid `id` gets no reply; the mod logs it.

### Tokio → mod: stop

```json
{ "id": 8, "action": "stop" }
```

- It ends what the mod still has to do of the actions it took, like the rest of a ball rain. What's there already stays, and an effect with a time of its own runs to its end.
- Every mod knows it, whatever its game is doing, and answers `ok` at once. No game has an action of its own with this id.
- The actions that came before it still run, and the ones after it aren't touched.
- Tokio sends it on a pause and on a profile switch, and when the streamer turns off or removes one of the game's actions. It doesn't wait for the answer.
- A mod does the same by itself when its socket closes: Tokio was closed, or the game was turned off in it.

### Mod → Tokio: how it went

One reply per request, in any order:

```json
{ "id": 7, "ok": true }
```

```json
{ "id": 7, "ok": false, "code": "not_in_game", "detail": "BallService missing" }
```

| `code`           | When                                                                                             |
| ---------------- | ------------------------------------------------------------------------------------------------ |
| `not_in_game`    | The game isn't where the action can run, like its main menu: the services it needs aren't there. |
| `unknown_action` | The mod doesn't know the action, or none was given: Tokio is newer than the mod.                 |
| `bad_amount`     | The action takes an amount and it's missing, not a whole number, or outside 1 to 100,000,000.    |
| `busy`           | The game will take it soon: a scare is playing, the player is dying, the next shift is loading.  |
| `not_now`        | The game can't do it here, like a holiday event effect outside that event.                       |
| `failed`         | The game threw or refused, likely after a game update. `detail` says what happened.              |

Tokio treats a code it doesn't know as `failed`. `detail` is English, for logs only: Tokio doesn't show it to the user.

Tokio sends a step answered `busy` again every second, with a new `id`, until the mod takes it. The action's later runs wait for it, and other actions don't. A pause in Tokio drops it.

## Timing

- The mod runs each action on the game's main thread, on the next frame, and replies once it ran.
- An action that spreads over frames (a ball rain) replies once it's queued. What's still queued when the game's round ends, or at a `stop`, is dropped.
- Tokio fails a request with no reply after 10 s (the game may be loading), and every pending request when the socket closes (`dropped`). So the mod never runs an action that waited over 9 s for the main thread: it replies `failed` instead.
- The mod closes the socket with 1009 if a message is over 64 KiB.
