---
paths:
  - ".github/workflows/**"
  - "scripts/**"
  - ".claude/skills/release/**"
---

# Releases, the catalog and CI

## Tags and files

- Each game releases on its own: `<game>-v<version>` (`minecraft-v0.2.4`, `playrooms-v0.1.0`). `release.yml` lists the tag patterns it runs on, so a new game adds its pattern there.
- The tag must match the game's version (`minecraft/gradle.properties`, or the `version` line of `native/<game>/Cargo.toml`): the workflow fails otherwise.
- Minecraft publishes `tokio-<version>.jar`, never the `-sources` jar. Tokio and the website pick the jar by that name.
- A native mod publishes `tokio-<game>-<version>.zip` holding only `version.dll` (the user's call): two games' bare `version.dll` downloads would land as `version (1).dll`. The workflow renames `tokio_<game>.dll` and refuses a DLL without its marker. Tokio refuses a zip holding anything else, or a `version.dll` without the game's marker.
- Every release is published with `--latest`: the newest release carries the newest catalog, and GitHub's "latest" would otherwise follow its own guess. GitHub's latest is still the whole repo's, so nothing links to it for one game: a game's releases are `releases?q=<game>`, and the website picks each game's newest file itself.

## The catalog (a contract with Tokio)

- `scripts/catalog.sh` writes `mods.json`: `{ "mods": [ { "game", "version", "url", "size", "sha256", "minecraft"? } ] }`, one entry per game for its newest published release by version. Tokio's parser mirrors this format (`../tokio`'s `.claude/rules/mod-installs.md`): a field renamed or removed needs Tokio to read both.
- Every release uploads the whole catalog, so `releases/latest/download/mods.json` is always complete. Tokio fetches only that URL, and only files under `https://github.com/tokio-app/game-mods/releases/download/`.
- `minecraft` is the jar's own `depends.minecraft` (`~26.3`), raw: Tokio compares it with the installed jar's to decide whether an update may install by itself.
- The catalog has no `tokio` or `versions` yet (versions only newer Tokio builds run, as the overlays catalog has). Add them in `catalog.sh` and here before a release needs a newer Tokio.
- `catalog.sh` stops on a failed release listing and on an empty catalog: publishing either would tell Tokio there's nothing to install.
- A release made without the workflow gets no catalog: run the workflow by hand (`workflow_dispatch`), which rebuilds it onto the latest release. A tag on a commit from before the root workflow existed (the renamed `minecraft-v*` tags) never runs it, so such a release is made with `gh release create`, then the catalog by hand.

## Notes and CI

- `scripts/release-notes.sh <game> [tag]` lists the commits under the game's folders since its previous tag (a native mod's include `native/core/`, which goes into every DLL), without merges and `chore(release)` commits. One whose scope is another game's folder is left out too: that game's work often touches the core, and its features would show in every mod's notes. The release's title is the first heading of the notes, from the game's README for a native mod.
- CI runs per folder, so a change to one mod doesn't build the other: `native.yml` on `native/**`, `minecraft.yml` on `minecraft/**`. A workflow's `paths` include its own file.
- The Gradle steps use the MIT cache (`cache-provider: basic`): the default one is a proprietary component with its own terms.
