---
name: verify
description: "Run the checks a change needs before it's done: the native workspace's fmt, clippy, tests and build, the Minecraft mod's Gradle build, the scripts and workflows, and Prettier on the docs. Use when finishing a change, before a commit, or when asked to verify or check the work."
---

# Verify a change

## Changed files

!`git status --short`

## Checks

Run what the changed files call for, the narrow checks first.

- **`native/`** (from `native/`):
  1. `cargo fmt --check`, then `cargo clippy --workspace --release -- -D warnings`: no warnings.
  2. `cargo test --workspace`.
  3. `cargo build --release`, and each changed game's DLL still carries its marker: `grep -a -o 'TokioMod/<game>/[0-9.]*' target/release/tokio_<game>.dll`.
  4. A change to what an action does, to the loader, the runtime API or the tick needs a check in the game too (the `live-check` skill). Tests can't load a game.
- **`minecraft/`** (from `minecraft/`, with `JAVA_HOME` set to JDK 25 as in AGENTS.md's Commands): `./gradlew build` (compile, unit tests, server game tests). A change to how morphs, attacks or the super laser's night are drawn also runs `./gradlew runClientGameTest`, then look at its screenshots in `build/run/clientGameTest/screenshots/`. A change to commands or the connection is checked against Tokio too (`minecraft-tests.md`, Against Tokio).
- **`scripts/`:** `bash -n` on each changed script. A change to `catalog.sh` is tried against fake releases: a stand-in `gh` early in `PATH` (an MSYS path like `/c/...` in Git Bash) that lists tags and copies archives made with Python's `zipfile` (Git Bash has no `zip`).
- **`.github/workflows/`:** each file parses: `node -e "require('yaml').parse(require('fs').readFileSync(process.argv[1],'utf8'))" <file>`, run from `../tokio`, which has the `yaml` package. A workflow can't run before the repo is on GitHub, so read its tag checks and paths against the files they name.
- **Docs** (`*.md`, `.claude/`): `npx --yes prettier@3 --check <files>`, and `--write` to fix.

## Traps

- A `cargo` command run from the repo's root fails: the workspace is `native/`.
- Gradle's daemon can't find the Microsoft JDK 25 here by itself: without `JAVA_HOME`, the build fails before compiling.
- `cargo build` while the game runs with the same DLL copied in is fine; replacing the game's copy isn't (Windows keeps it in use).

## Report

Say what ran and passed, show the output of what failed, and say what you skipped and why: above all a check in the game the change needs, which only the user can start.
