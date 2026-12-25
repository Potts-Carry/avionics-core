#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Kinds of files, names, sizes, licence lines, other makers' names and the lints of each crate, in
# every file that git knows or would add.
set -euo pipefail
cd "$(dirname "$0")/.."

args=(--root . --words scripts/foreign-words.txt)
# No crate here is held to the rules for pure logic yet (`--logic`): `avionics-base` has a few loops
# whose limit a reader cannot see, and does not decide about overflow.
# Where links are turned off, git writes one as a file that holds its target, and nothing shows that
# it is a link elsewhere.
links="$(git -c core.quotePath=false ls-files -s | grep '^120000 ' || true)"
if [ -n "$links" ]; then
    echo "check-source: a symbolic link hides what is compiled: $links" >&2
    exit 1
fi
files="$(git -c core.quotePath=false ls-files -co --exclude-standard)"
while IFS= read -r file; do
    case "$file" in
        '"'*)
            echo "check-source: a name with quotes or control characters: $file" >&2
            exit 1
            ;;
    esac
    # A file that was deleted but not committed is still listed; a link to nowhere is there.
    if [ -e "$file" ] || [ -L "$file" ]; then printf '%s\n' "$file"; fi
done <<< "$files" | cargo run --quiet --locked -p source-rules -- "${args[@]}"
