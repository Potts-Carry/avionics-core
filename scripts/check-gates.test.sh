#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Breaks one rule at a time in a copy of this repository and requires `check-source.sh` to fail for
# that reason. The copy uses the same settings, so this also shows that they are in force. Then the
# same for `rows.sh`, with a small deck, since the requirements belong to the decks.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/paths.sh

command -v cargo-nextest > /dev/null || {
    echo "check-gates: cargo-nextest is missing; cargo install --locked cargo-nextest" >&2
    exit 1
}
scratch="$(cd "$(mktemp -d)" && pwd -P)"
trap 'rm -rf "$scratch"' EXIT
export CARGO_NET_OFFLINE=true
spdx='SPDX-License-Identifier: AGPL-3.0-or-later'
tree="$scratch/tree"
base="$tree/crates/avionics-base"
deck="$scratch/deck"

# A copy that breaks no rule.
fresh_tree() {
    rm -rf "$tree"
    mkdir -p "$tree"
    # The reader leaves the rest of the last block in the pipe, which stops the writer with an error.
    git -c core.quotePath=false ls-files -co --exclude-standard | while IFS= read -r file; do
        [ -e "$file" ] && printf '%s\n' "$file"
    done | tar -cf - -T - | { tar -xf - -C "$tree"; cat > /dev/null; }
    # The gate asks git for the files.
    git init --quiet "$tree"
}

# A deck with two requirements, a finished step and a test for each of its rows.
fresh_deck() {
    rm -rf "$deck"
    mkdir -p "$deck/.config" "$deck/requirements" "$deck/crates/page/src"
    printf '[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n' > "$deck/Cargo.toml"
    printf '[package]\nname = "page"\nversion = "0.1.0"\nedition = "2024"\n' > "$deck/crates/page/Cargo.toml"
    printf '[profile.rows.junit]\npath = "junit.xml"\n' > "$deck/.config/nextest.toml"
    printf '#[cfg(test)]\nmod tests {\n    /// [7: SYS-001]\n    #[test]\n    fn a() {}\n}\n' > "$deck/crates/page/src/lib.rs"
    printf '| id | source | requirement | basis | level |\n|---|---|---|---|---|\n| SYS-001 | 1a#s1 | a | sourced | high |\n| SYS-002 | 1a#s1 | b | sourced | high |\n' > "$deck/requirements/requirements.md"
    printf '## `one`: 1 rows\n\nstd: SYS 001 (1)\n\n## `two`: 1 rows\n\nstd: SYS 002 (1)\n' > "$deck/requirements/steps.md"
    printf '1a#s1\n' > "$deck/requirements/anchors.txt"
    printf 'row\twhy\n' > "$deck/requirements/reasons.tsv"
    printf 'one\n' > "$deck/requirements/done.txt"
    (cd "$deck" && cargo generate-lockfile --quiet)
}

# rejects FRESH REASON... -- GATE...: runs the gate, which has to fail and give every reason.
rejects() {
    local fresh="$1" out reason reasons=()
    shift
    while [ "$1" != -- ]; do
        reasons+=("$1")
        shift
    done
    shift
    if out="$("$@" 2>&1)"; then
        echo "check-gates: passed, expected: ${reasons[*]}" >&2
        exit 1
    fi
    for reason in "${reasons[@]}"; do
        grep -qF -- "$reason" <<< "$out" || {
            printf 'check-gates: failed without saying: %s\n%s\n' "$reason" "$out" >&2
            exit 1
        }
    done
    "$fresh"
}

passes() {
    local out
    out="$("$@" 2>&1)" || {
        printf 'check-gates: failed, though no rule is broken\n%s\n' "$out" >&2
        exit 1
    }
}

refused() { rejects fresh_tree "$@" -- "$tree/scripts/check-source.sh"; }
unproven() { rejects fresh_deck "$@" -- scripts/rows.sh 7 "$deck"; }

# list MODE NAME: tells git of a file that need not be on the disk, not even one whose name or kind
# this system does not have.
list() {
    local empty
    empty="$(git -C "$tree" hash-object -w --stdin < /dev/null)"
    git -C "$tree" -c core.protectNTFS=false update-index --add --cacheinfo "$1,$empty,$2"
}

# lines COUNT TEXT
lines() {
    awk -v count="$1" -v text="$2" 'BEGIN { for (i = 0; i < count; i++) print text }'
}

source_rules() {
    # The copies share what is built; only the first one builds it.
    export CARGO_TARGET_DIR="$scratch/target"
    fresh_tree
    passes "$tree/scripts/check-source.sh"

    # What is not ours.
    printf '%%PDF-1.7\n' > "$tree/guide.pdf"
    refused "guide.pdf:1: no kind of file that belongs here"
    printf '%%PDF-1.7\n' > "$tree/guide.txt"
    refused "guide.txt:1: is not text"
    printf '\211PNG\r\n' > "$tree/figure.png"
    refused "figure.png:1: no kind of file that belongs here"
    printf '%%PDF-1.7\n' > "$tree/crates/sim-glass/assets/faces/new.idtf"
    refused "crates/sim-glass/assets/faces/new.idtf:1: is not a face of letters"
    head -1 <(grep -v '^#' "$tree/scripts/foreign-words.txt") > "$tree/NOTES.md"
    refused "NOTES.md:1: "

    # Unsafe code, and a crate that takes itself out of the lints.
    sed -i.tmp '/^unsafe_code = /d' "$tree/Cargo.toml"
    refused '[workspace.lints.rust] needs `unsafe_code = "forbid"`'
    sed -i.tmp 's/^unsafe_code = .*/unsafe_code = "deny"/' "$tree/Cargo.toml"
    refused '[workspace.lints.rust] needs `unsafe_code = "forbid"`'
    local manifest line level crates=0
    while IFS= read -r manifest; do
        crates=$((crates + 1))
        # A crate takes the lints of the workspace or names them itself.
        sed -i.tmp -e '/^\[lints\]$/,/^workspace = true$/d' -e '/^unsafe_code = /d' "$tree/$manifest"
        # The gate names the line of its own list, and the first line when it has none.
        line="$(awk '/^\[lints\.rust\]$/ { print NR }' "$tree/$manifest")"
        # The crates whose files are named for unsafe code deny it.
        case "$manifest" in
        adapters/cockpit-xplane-plugin/* | adapters/glass-shared/*) level=deny ;;
        *) level=forbid ;;
        esac
        refused "$manifest:${line:-1}: [lints.rust] lacks \`unsafe_code=\"$level\"\`"
    done < <(git ls-files -co --exclude-standard -- '*/Cargo.toml')
    [ "$crates" -gt 0 ] || { echo "check-gates: no crates were found" >&2; exit 1; }

    local plugin=adapters/cockpit-xplane-plugin
    printf '// %s\n#![allow(unsafe_code)]\n' "$spdx" > "$tree/$plugin/src/new.rs"
    refused "$plugin/src/new.rs:2: unsafe code stands only in the files that are named for it"
    # The names that X-Plane demands stand in one file of each adapter.
    local names=adapters/cockpit-xplane/src/names.rs
    cp "$tree/$names" "$tree/adapters/cockpit-xplane/src/new.rs"
    refused "adapters/cockpit-xplane/src/new.rs:" "is another maker's name"
    names=adapters/avionics-xplane/src/names.rs
    cp "$tree/$names" "$tree/adapters/avionics-xplane/src/new.rs"
    refused "adapters/avionics-xplane/src/new.rs:" "is another maker's name"

    # Licence, names and sizes.
    touch "$base/src/new.rs"
    refused "crates/avionics-base/src/new.rs:1: does not start with"
    printf '// %s\n' "$spdx" > "$base/src/mod.rs"
    refused "crates/avionics-base/src/mod.rs:1: "
    local vague
    for vague in utils helpers common; do
        printf '// %s\n' "$spdx" > "$base/src/$vague.rs"
        refused "crates/avionics-base/src/$vague.rs:1: name a module after what it is about"
    done
    printf '// %s\n' "$spdx" > "$base/src/sun 2.rs"
    refused "crates/avionics-base/src/sun 2.rs:1: a stray copy"
    touch "$base/src/sun.rs.bak"
    refused "crates/avionics-base/src/sun.rs.bak:1: a stray copy"
    sed -i.tmp '/^\/\/!/d' "$base/src/lib.rs"
    refused "crates/avionics-base/src/lib.rs:1: lib.rs starts with"
    lines 101 '// x' >> "$base/src/lib.rs"
    refused "crates/avionics-base/src/lib.rs:1: " "lines, at most 100"
    { printf '// %s\n' "$spdx"; lines 500 '// x'; } > "$base/src/new.rs"
    refused "crates/avionics-base/src/new.rs:1: 501 lines, at most 500"
    { printf '// %s\nfn big() {\n' "$spdx"; lines 79 '    a();'; echo '}'; } > "$base/src/new.rs"
    refused "crates/avionics-base/src/new.rs:2: function big has 81 lines, at most 80"
    printf '// %s\nfn tick(n: &mut u32) {\n    *n += 1;\n}\n' "$spdx" > "$base/src/new.rs"
    refused "crates/avionics-base/src/new.rs:3: \`+= 1\`"
    # Pure logic also shows the limit of each loop and decides about overflow.
    printf '// %s\nfn f() {\n    loop {}\n}\n' "$spdx" > "$tree/crates/avionics-scales/src/new.rs"
    refused "crates/avionics-scales/src/new.rs:3: \`loop\` has no limit"
    sed -i.tmp '/^arithmetic_side_effects = /d' "$tree/crates/avionics-scales/Cargo.toml"
    refused "pure logic needs \`arithmetic_side_effects = \"deny\"\`"
    touch "$base/src/höhe.rs"
    refused "crates/avionics-base/src/höhe.rs:1: does not start with"

    list 120000 crates/avionics-base/src/new.rs
    refused "a symbolic link" "crates/avionics-base/src/new.rs"
    # On Windows a link needs a right that few have, and git writes a file in its place.
    if [ "$between" = / ]; then
        ln -s /nowhere "$base/src/new.rs"
        refused "crates/avionics-base/src/new.rs:1: a symbolic link"
    fi
    list 100644 'crates/avionics-base/src/a"b.rs'
    refused "a name with quotes"
}

rows() {
    unset CARGO_TARGET_DIR
    fresh_deck
    passes scripts/rows.sh 7 "$deck"
    [ -s "$deck/target/rows.tsv" ] || { echo "check-gates: rows.sh left no table" >&2; exit 1; }
    sed -i.tmp 's/SYS-001/SYS-999/' "$deck/crates/page/src/lib.rs"
    unproven "no row [7: SYS-999]"
    sed -i.tmp 's/fn a() {}/fn a() { assert_eq!(1, 2); }/' "$deck/crates/page/src/lib.rs"
    unproven "a\` failed"
    # The words for a missing file differ from system to system, the number does not.
    echo broken > "$deck/crates/page/src/lib.rs"
    unproven "junit.xml: " "(os error 2)"
    echo two >> "$deck/requirements/done.txt"
    unproven "[7: SYS-002] is in a finished step and has neither test nor picture"
    printf 'SYS-001\tno need\n' >> "$deck/requirements/reasons.tsv"
    unproven "a reason for [7: SYS-001]"
    printf '1a#s2\n' > "$deck/requirements/anchors.txt"
    unproven "which is not among the anchors"
}

rows
source_rules
echo "check-gates: ok"
