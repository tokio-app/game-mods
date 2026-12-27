#!/usr/bin/env bash
# Prints mods.json, the catalog Tokio installs and updates the mods from: each game's newest published
# release, with its file's URL, size and SHA-256, and for Minecraft the game version its jar targets
# (the jar's own depends.minecraft). Every release carries the whole catalog, so the latest release
# has it. Its format is in .claude/rules/releases.md, and Tokio's parser mirrors it.
# Usage: scripts/catalog.sh (needs gh signed in or GH_TOKEN, jq, unzip, sha256sum)
set -euo pipefail
repo=${GITHUB_REPOSITORY:-tokio-app/game-mods}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

# A failed listing stops here: an empty catalog would tell Tokio there's nothing to install
all=$(gh release list --repo "$repo" --limit 1000 --exclude-drafts --exclude-pre-releases \
	--json tagName --jq '.[].tagName')
tags=$(printf '%s\n' "$all" | grep -E '^[a-z]+-v[0-9]' || true)
entries=()
for game in $(printf '%s\n' "$tags" | sed 's/-v.*//' | sort -u); do
	version=$(printf '%s\n' "$tags" | sed -n "s/^$game-v//p" | sort -V | tail -1)
	tag="$game-v$version"
	gh release download "$tag" --repo "$repo" --dir "$dir/$game" --pattern '*.zip' --pattern '*.jar'
	# One file a release: a game's zip, or Minecraft's jar
	files=("$dir/$game"/*)
	if [ "${#files[@]}" -ne 1 ]; then
		echo "$tag has ${#files[@]} files, not one" >&2
		exit 1
	fi
	file=${files[0]}
	name=$(basename "$file")
	entry=$(jq -n \
		--arg game "$game" --arg version "$version" \
		--arg url "https://github.com/$repo/releases/download/$tag/$name" \
		--argjson size "$(stat -c %s "$file")" \
		--arg sha256 "$(sha256sum "$file" | cut -d' ' -f1)" \
		'{game: $game, version: $version, url: $url, size: $size, sha256: $sha256}')
	if [ "$game" = minecraft ]; then
		target=$(unzip -p "$file" fabric.mod.json | jq -r '.depends.minecraft')
		entry=$(jq --arg minecraft "$target" '. + {minecraft: $minecraft}' <<<"$entry")
	fi
	entries+=("$entry")
done
if [ "${#entries[@]}" -eq 0 ]; then
	echo "No <game>-v* release in $repo" >&2
	exit 1
fi
jq -n '{mods: [$ARGS.positional[] | fromjson]}' --args "${entries[@]}"
