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

- WinHTTP sends no `Origin`; keep it that way: Tokio refuses one, which is what keeps web pages off the socket.
- `protocol::parse` checks the id, the action and the amount against the game's catalog before anything reaches the main thread.
- `stop` is the core's, checked before the game's catalog. The socket's thread answers it, and the next frame calls the game's `stop` between the actions that came before it and the ones after (`jobs.rs`). A mod from before it answers `unknown_action`, which Tokio ignores.
- The amount's limit, 100,000,000 (`MAX_AMOUNT`, Tokio's `MOD_STEP_MAX_AMOUNT`), is no real cap (the user's call). An action clamps to what its game allows (Playrooms' money to the game's 100,000, its ball rains to what the game can draw).
- A mod shows `who`, `cause`, `name` and `text`, and never trusts them for more.
- Each code's meaning in `PROTOCOL.md` is Tokio's `CODES`.

## Gotchas

- WinHTTP allows one receive and one send at once, so each socket has one sender thread that sends the replies one at a time.
- WinHTTP is loaded from the system folder by full path: a game's folder may hold another `winhttp.dll` (BepInEx's is one), which a plain load would pick up.
- The socket's threads never touch the game's runtime (`native.md`): they parse and queue, and the main thread answers.
