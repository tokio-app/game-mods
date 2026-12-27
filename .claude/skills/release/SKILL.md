---
name: release
description: "Publish a version of one game's Tokio mod (minecraft, playrooms, ballpicker, peak, onemillioncoins, shredabillion, quadrillioncarrots, drinktheocean, howtofish). Bumps its version, previews the notes, commits and tags <game>-v<version>, then, once the user pushes, watches the Release workflow until the GitHub release has its file and the catalog. Use only when the user asks for a release."
argument-hint: "<game> [version]"
disable-model-invocation: true
---

# Release

A release is what players download, and what Tokio installs and updates from, as soon as the workflow publishes it. Release one game at a time. Confirm the version, and never push: the user does.

## Where things stand

- Minecraft: !`sed -n 's/^version=//p' minecraft/gradle.properties`
- Native mods: !`grep -H '^version' native/*/Cargo.toml`
- Last tags: !`git tag --sort=-creatordate | head -6`
- Branch: !`git status --short --branch`

## Steps

1. Check the branch: `main`, clean and level with `origin/main` (`git fetch origin`, then `git status --short --branch`). Check that CI passed on the game's last change: `gh run list --workflow native.yml --branch main --limit 1`, or `minecraft.yml`. It builds on the newest stable Rust, whose clippy can refuse what an older one here accepts, and the release runs the same checks. If anything is off, stop and tell the user.
2. Pick the version: the argument if there is one, otherwise propose one from the game's Conventional Commits since its last tag (`bash scripts/release-notes.sh <game>`): while the version is `0.x`, a `feat!:` or other breaking change bumps the minor, anything else the patch. A new first number is a breaking update, which Tokio never installs on its own. Confirm it with the user.
3. Run the checks:
   - Minecraft, with JDK 25 (in Git Bash, `export JAVA_HOME="/c/Program Files/Microsoft/jdk-25.0.4.101-hotspot"`), in `minecraft/`: `./gradlew build` passes, and `build/libs/tokio-<version>.jar` holds only `com/ialfaro/tokio/`, `assets/tokio/`, `fabric.mod.json`, `tokio.mixins.json`, `LICENSE_tokio` and the manifest (`unzip -l`).
   - A native mod, in `native/`: `cargo fmt --check`, `cargo clippy --workspace --release -- -D warnings`, `cargo test --workspace`, then `cargo build --release -p tokio-<game>`, and the DLL holds its marker (`grep -a -o 'TokioMod/<game>/[0-9.]*' target/release/tokio_<game>.dll`). A change to the mod's actions was checked in the game first (its README's "Checked in the game").
4. Show the notes: `bash scripts/release-notes.sh <game>`. A wrong one can be fixed in the release on GitHub afterwards, and a rerun keeps the edit.
5. Change only the version (`version` in `minecraft/gradle.properties`, or in `native/<game>/Cargo.toml`, whose DLL's marker and User-Agent take it), and commit it as `chore(release): <game> <version>`, subject only.
6. Tag it: `git tag <game>-v<version>`, lightweight. The workflow fails when the tag doesn't match the version.
7. Tell the user to push the commit and the tag: `git push origin main`, then `git push origin <game>-v<version>`.
8. Watch the Release workflow (`.github/workflows/release.yml`: build and tests, then the release, then the catalog). Give the user its page, `https://github.com/tokio-app/game-mods/actions/workflows/release.yml`. With `gh`, use `gh run watch`; without it, poll `https://api.github.com/repos/tokio-app/game-mods/actions/runs?event=push&branch=<game>-v<version>` once a minute in the background until its `status` is `completed`.
9. If it failed, give the user the run's `html_url` and the step that failed. A rerun on GitHub only replaces the files; if the fix needs a commit, it needs a new version.
10. Check the release at `https://api.github.com/repos/tokio-app/game-mods/releases/tags/<game>-v<version>`: published, not a draft, marked latest, with its file (`tokio-<version>.jar`, or `tokio-<game>-<version>.zip`) and `mods.json`, whose entry for the game has the new version.

## Done when

The release is published with its file and the catalog, and the user has its URL: `https://github.com/tokio-app/game-mods/releases/tag/<game>-v<version>`.
