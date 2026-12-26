#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# The check of pins passes one revision per repository, and fails on a branch, in the manifest of
# the workspace or of a crate, on a second revision, on a lock without repositories or with another
# commit than its revision, and on a folder without a manifest.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
a=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
b=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb

mkdir -p "$root/crates/two words" "$root/none"

# Runs the check on a manifest line and the sources of a lock. $crate is a line in the manifest
# of a crate.
crate=
run() {
    printf '%s\n' "$1" >"$root/Cargo.toml"
    printf '%s\n' "$crate" >"$root/crates/two words/Cargo.toml"
    shift
    : >"$root/Cargo.lock"
    for source in "$@"; do printf 'source = "git+%s"\n' "$source" >>"$root/Cargo.lock"; done
    bash "$here/check-pins.sh" "$root" >/dev/null 2>&1
}

fail() {
    echo "check-pins.test: $1" >&2
    exit 1
}

pinned="one = { git = \"https://host/o/one\", rev = \"$a\" }"
run "$pinned" "https://host/o/one?rev=$a#$a" "https://host/o/two?rev=$b#$b" || fail "one revision each is refused"
if run 'one = { git = "https://host/o/one", branch = "main" }' "https://host/o/one?branch=main#$a"; then fail "a branch passes"; fi
if run "$pinned" "https://host/o/one?rev=$a#$a" "https://host/O/one.git?rev=$b#$b"; then fail "a second revision passes"; fi
if run "$pinned"; then fail "a lock without repositories passes"; fi
if run "$pinned" "https://host/o/one?rev=$a#$b"; then fail "another commit than the revision passes"; fi
if run "$pinned" "https://host/o/one?rev=$a#$a" "https://host/o/two?branch=main#$b"; then fail "a branch in the lock passes"; fi
crate="$pinned"
run "$pinned" "https://host/o/one?rev=$a#$a" || fail "a pin in a crate is refused"
crate='one = { git = "https://host/o/one", tag = "v1" }'
if run "$pinned" "https://host/o/one?rev=$a#$a"; then fail "a tag in a crate passes"; fi
if bash "$here/check-pins.sh" "$root/none" >/dev/null 2>&1; then fail "a folder without a manifest passes"; fi
echo "check-pins.test: ok"
