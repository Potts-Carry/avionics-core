#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# One revision of each repository in the whole build: a second one makes every type of it exist
# twice. Each is pinned by its full revision, never by a branch, in whichever manifest it stands, and
# locked to the commit of that revision.
# Usage: scripts/check-pins.sh [folder]
set -euo pipefail
export LC_ALL=C
cd "${1:-$(dirname "$0")/..}"

failures=0
manifests="$(find . \( -name target -o -name .git \) -prune -o -name Cargo.toml -print)"
if [ -z "$manifests" ]; then
    echo "check-pins: there is no Cargo.toml" >&2
    exit 1
fi
loose="$(tr '\n' '\0' <<<"$manifests" | xargs -0 grep -nE '(^|[^a-z_-])git *= *"' /dev/null | grep -vE 'rev = "[0-9a-f]{40}"' || true)"
if [ -n "$loose" ]; then
    echo "check-pins: not pinned by a full revision:" >&2
    echo "$loose" >&2
    failures=$((failures + 1))
fi
sources="$(sed -n 's/^source = "git+\([^"]*\)"$/\1/p' Cargo.lock | sort -u)"
if [ -z "$sources" ]; then
    echo "check-pins: Cargo.lock names no repository" >&2
    failures=$((failures + 1))
fi
# Cargo builds the commit behind the `#`, also with `--locked`, whatever revision stands before it.
other="$(grep -vE '[?]rev=([0-9a-f]{40})#\1$' <<<"$sources" || true)"
if [ -n "$sources" ] && [ -n "$other" ]; then
    echo "check-pins: Cargo.lock holds another commit than a full revision asks for:" >&2
    echo "$other" >&2
    failures=$((failures + 1))
fi
twice="$(sed -E 's/[?#].*//; s/\.git$//' <<<"$sources" | tr 'A-Z' 'a-z' | sort | uniq -d)"
if [ -n "$twice" ]; then
    echo "check-pins: at more than one revision:" $twice >&2
    failures=$((failures + 1))
fi

[ "$failures" -eq 0 ] || exit 1
echo "check-pins: ok"
