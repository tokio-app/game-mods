#!/usr/bin/env bash
# Prints the release notes of one game's mod for a tag, or for its next release (HEAD) without one:
# the Conventional Commits under its folders since its previous <game>-v* tag, grouped like Tokio's,
# without merges, chore(release) commits and the ones for another game.
# Usage: scripts/release-notes.sh <game> [tag]
set -euo pipefail
cd "$(dirname "$0")/.."

game=${1:?"Usage: scripts/release-notes.sh <game> [tag]"}
tag=${2:-}
to=${tag:-HEAD}
# The previous tag: the game's latest one before the tag, or its latest one for the next release.
if [ -n "$tag" ]; then ref="$tag^"; else ref=HEAD; fi
from=$(git describe --tags --abbrev=0 --match "$game-v*" "$ref" 2>/dev/null || true)
url="https://github.com/${GITHUB_REPOSITORY:-tokio-app/game-mods}"
if [ "$game" = minecraft ]; then
	paths=(minecraft)
	minecraft=$(sed -n 's/^minecraft_version=//p' minecraft/gradle.properties | tr -d '\r')
	title="Tokio for Minecraft"
	about="The Fabric mod that connects your Minecraft: Java Edition $minecraft world to Tokio. Put the jar in your \`mods\` folder, with Fabric Loader and Fabric API."
else
	# The shared core goes into every native mod's DLL
	paths=("native/$game" native/core)
	title=$(sed -n '1s/^# //p' "native/$game/README.md" | tr -d '\r')
	about="Unzip \`version.dll\` into the game's folder, next to its exe."
fi
# A commit for another game's mod can touch the shared core too, and is still that game's news
others=" $(cd native && printf '%s\n' */ | tr -d / | grep -vx -e core -e "$game" | tr '\n' ' ')"
if [ -n "$from" ]; then
	changelog="[\`$from...$to\`]($url/compare/$from...$to)"
else
	changelog="[\`$to\`]($url/commits/$to)"
fi

git log --no-merges --format='%H%x1f%h%x1f%an%x1f%B%x1e' "${from:+$from..}$to" -- "${paths[@]}" |
	awk -v url="$url" -v others="$others" -v title="$title" -v about="$about" -v changelog="$changelog" '
	BEGIN {
		RS = "\036"; FS = "\037"
		split("Breaking Changes|New Features|Fixes|Performance|Other Changes", titles, "|")
	}
	{
		sub(/^\n+/, "")
		if (NF < 4) next
		subject = $4; sub(/\n.*/, "", subject)
		type = ""; scope = ""; bang = 0; text = subject
		if (match(subject, /^[A-Za-z]+(\([^)]+\))?!?: /)) {
			head = substr(subject, 1, RLENGTH - 2); text = substr(subject, RLENGTH + 1)
			if (head ~ /!$/) { bang = 1; head = substr(head, 1, length(head) - 1) }
			if (match(head, /\(/)) { scope = substr(head, RSTART + 1, length(head) - RSTART - 1); head = substr(head, 1, RSTART - 1) }
			type = tolower(head)
		}
		if (type == "chore" && scope == "release") next
		if (index(others, " " scope " ")) next
		s = (bang || $4 ~ /(^|\n)BREAKING[ -]CHANGE:/) ? 1 : type == "feat" ? 2 : type == "fix" ? 3 : type == "perf" ? 4 : 5
		items[s] = items[s] "- [ [`" $2 "`](" url "/commit/" $1 ") ] - **" toupper(substr(text, 1, 1)) substr(text, 2) "** _by_ " $3 "\n"
		n++
	}
	END {
		print "## " title "\n"
		print about "\n"
		print "## What'\''s Changed\n"
		for (i = 1; i <= 5; i++) if (items[i] != "") print "## " titles[i] "\n\n" items[i]
		if (!n) print "No changes.\n"
		print "---\n\n**Full Changelog**: " changelog
	}'
