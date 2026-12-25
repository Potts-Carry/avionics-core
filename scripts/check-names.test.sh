#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# The check of names passes files that name no deck, and fails on a deck's crate, on its title
# and on a folder it cannot search.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT

run() {
    printf '%s\n' "$1" >"$root/page.rs"
    bash "$here/check-names.sh" "$root" >/dev/null 2>&1
}

fail() {
    echo "check-names.test: $1" >&2
    exit 1
}

run 'use sim_glass::Ui; // the simulator, sim-core, 3x zoom' || fail "a file without a deck is refused"
if run 'use sim9000_avionics::Plan;'; then fail "a deck's crate passes"; fi
if run '//! Pages of Sim9X.'; then fail "a deck's title passes"; fi
if bash "$here/check-names.sh" "$root/none" >/dev/null 2>&1; then fail "a folder that is not there passes"; fi
echo "check-names.test: ok"
