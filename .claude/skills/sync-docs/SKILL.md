---
name: sync-docs
description: "Update every doc a change affects: the READMEs, PROTOCOL.md, AGENTS.md and the .claude rules and skills, the notices, and Tokio's and the website's docs. Use after a change to a mod's actions, its install, the protocol or the releases, or when asked to update or check the docs."
---

# Sync the docs

## What changed

!`git status --short`

!`git log --oneline -8`

Read the diff before writing anything: `git diff` for uncommitted work, `git diff <base>..HEAD` for commits.

## Where it goes

- **This repo:**
  - The root `README.md`: the games, the install and the connection, short. A native mod's README: when it answers what, its actions (id, amount, what it does), and "Checked in the game", never the game calls, which the code has. The Minecraft README: its install, commands and what Tokio's steps do in the world.
  - `PROTOCOL.md` or `minecraft/PROTOCOL.md` when what crosses the socket changes.
  - `AGENTS.md` for what crosses areas, `.claude/rules/<topic>.md` for one area (keep its `paths` right; a new area gets its own rule), and `.claude/skills/<name>/SKILL.md` when a procedure changed.
  - `THIRD_PARTY_NOTICES.md` (or the Minecraft mod's) when what a mod holds or links against changes.
- **Tokio, `../tokio`** (read its `AGENTS.md` first):
  - A native mod's action added, removed or changed: `MOD_ACTIONS` and the locale names in every language Tokio has, MCP's notes (`PLAYROOMS_ACTIONS`-style lines in `src/main/mcp/tools/games.ts`), and its `.claude/rules/mods.md` for the game's calls.
  - The protocol: its mods socket and `.claude/rules/mods.md` (native mods), or `MinecraftConnection` and `.claude/rules/minecraft-connection.md` (Minecraft), changed together with this repo.
  - The catalog's format or a release's file names: its mods catalog parser and `.claude/rules/mod-installs.md`.
  - A new game: the `add-game` skill.
- **The website, `../tokio-web`** (read its `AGENTS.md` first): the game's own page, `src/content/docs/docs/features/games/<game>.mdx` and its copies in `src/content/docs/es/docs/` and `src/content/docs/pt/docs/`, for its actions and what's particular to it; `_setup.mdx` beside them for what every mod's install shares; `src/lib/release.ts` (`getModDownload`) when release file names or tags change.

## Writing

- Check each fact against the code. Don't describe behavior you haven't confirmed, and don't say an action works before it was checked in the game.
- Match each doc's voice. READMEs and the website: plain English, second person, short sentences, UI names in bold. The website's Spanish and Portuguese use Tokio's own for every UI name (its `es-419.json` and `pt-BR.json`). `AGENTS.md`, rules and skills: terse, with names and paths in backticks.
- `AGENTS.md` and the rules hold what the next agent would get wrong without them: the user's calls, marked "(the user's call)"; gotchas, with the reason the obvious way breaks; contracts other code or repos depend on; couplings between files; how to check what tests can't.
- Leave out what reading the code shows, constants' values that aren't decisions, and history unless it stops a revert. Give each fact one home, and have other docs point to it.
- Run Prettier on what you touched, in each repo (`npx --yes prettier@3 --check` here; each other repo's own script).
- Each repo gets its own commit, `docs: <what changed>`, and only when the user asks.

## Done when

Every doc the change touches says what the code does, in each repo, in every language the website has.
