---
paths:
  - "PROTOCOL.md"
  - "native/core/src/protocol.rs"
  - "native/core/src/connection.rs"
  - "native/core/src/queue.rs"
---

# `tokio.mod.v1` and the socket

`PROTOCOL.md` is the contract with Tokio's mods socket (`ModConnection`, `../tokio/src/main/services/games/mods.ts`, and its `.claude/rules/mods.md`). Change the file, the mod's side and Tokio's together, and say so in both repos' docs.

## Contracts

- Tokio refuses a socket that sends an `Origin` (403), a path that isn't `/<game>` of a game that's on (404), and a client that doesn't offer `tokio.mod.v1` (400). WinHTTP sends no `Origin`; keep it that way, since that's how web pages are kept off the socket.
- The User-Agent is `Tokio<Game>/<version>` (`TokioPlayrooms/0.1.0`): Tokio logs it, and can read the running mod's version from it.
- After a 4000 close ("Another copy of the game connected to Tokio."), the mod stops trying until the game restarts: two copies would take the socket from each other every 5 s.
- Tokio sends every action id its catalog lists, so a mod that doesn't know one answers `unknown_action` (Tokio is newer than the mod). `protocol::parse` checks the id, the action and the amount against the game's catalog before anything reaches the main thread.
- `stop` is the core's, checked before the game's catalog. The socket's thread answers it, and the next frame calls the game's `stop` between the actions that came before it and the ones after (`jobs.rs`). The end of a connection counts as one. Tokio sends every mod one, so an older mod answers `unknown_action`, which Tokio ignores.
- An amount is a whole number from 1 to 100,000,000 (`MAX_AMOUNT`, Tokio's `MOD_STEP_MAX_AMOUNT`): the user asked for no real cap on a step (the user's call). An action clamps to what its game allows (Playrooms' money to the game's 100,000, its ball rains to what the game can draw).
- `who` and `cause` arrive trimmed and cut by Tokio (50 and 60 characters); a mod shows them, as the viewer's name in a game's notice, but never trusts them for more. The same goes for `name` and `text`, the action in the streamer's language.
- `detail` is English and reaches only Tokio's logs (cut to 1000 characters). Tokio shows its own text for each code, in the streamer's language.
- Codes: `busy` makes Tokio send the step again every second, with a new `id`, until the game takes it; `not_now` is final; an unknown code counts as `failed`. Each code's meaning in `PROTOCOL.md` is Tokio's `CODES`.
- Both sides cap a message at 64 KiB: the mod closes with 1009 over it.

## Gotchas

- WinHTTP allows one receive and one send at once, so each socket has one sender thread that sends the replies one at a time.
- WinHTTP is loaded from the system folder by full path: a game's folder may hold another `winhttp.dll` (BepInEx's is one), which a plain load would pick up.
- The socket's threads never touch the game's runtime (`native.md`): they parse and queue, and the main thread answers.
