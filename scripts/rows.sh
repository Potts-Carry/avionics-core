#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Joins the requirements with the tests that ran: tags cite rows that exist, and every row of a
# finished step has its evidence. Leaves the table of proofs in target/rows.tsv; nextest keeps its
# report in target/ too, wherever CARGO_TARGET_DIR points.
# The requirements belong to a deck and none are here, so no gate of this repository runs this: it is
# for a deck that has this repository beside it.
# Usage: scripts/rows.sh NUMBER FOLDER, the number of the deck in its tags and where it lies
set -euo pipefail
core="$(cd "$(dirname "$0")/.." && pwd -P)"
. "$core/scripts/paths.sh"
if [ "$#" -ne 2 ]; then
    echo "rows: usage: scripts/rows.sh NUMBER FOLDER" >&2
    exit 2
fi
deck="$1"
cd "$2"

command -v cargo-nextest > /dev/null || {
    echo "rows: cargo-nextest is missing; cargo install --locked cargo-nextest" >&2
    exit 1
}
# `rows` reports a failed test itself, with the rows it leaves open. Without the report of an
# earlier run it also notices when the tests do not compile.
rm -f target/nextest/rows/junit.xml
tree="$(cargo tree --locked --workspace --depth 0 --prefix none --format '{p}' | slashes)"
cargo nextest run --locked --workspace --all-features --profile rows --no-fail-fast --status-level fail || true
args=(
    --table "$deck"=requirements/requirements.md
    --steps "$deck"=requirements/steps.md
    --anchors requirements/anchors.txt
    --reasons "$deck"=requirements/reasons.tsv
    --junit target/nextest/rows/junit.xml
    --pictures target/pictures
    --out target/rows.tsv
)
while IFS= read -r folder; do
    args+=(--src "$folder")
done < <(folders <<< "$tree")
while IFS= read -r step || [ -n "$step" ]; do
    [ -n "$step" ] && args+=(--done "$step")
done < requirements/done.txt
cargo run --quiet --locked --manifest-path "$core/Cargo.toml" -p rows -- "${args[@]}"
