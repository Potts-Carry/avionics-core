#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Builds the plugin for X-Plane and loads it into a stand-in for X-Plane, on Windows alone. The
# rest of the way to the cockpit is tested here too, since every simulator runs on this system.
set -euo pipefail
cd "$(dirname "$0")/.."
case "$(uname -s)" in
MINGW* | MSYS*) ;;
*)
    echo "plugin: the plugin is built for Windows, and this is $(uname -s)" >&2
    exit 1
    ;;
esac

gate() {
    echo "==> $*"
    "$@"
}

gate cargo clippy --locked -p cockpit-xplane-plugin --features plugin --all-targets -- -D warnings
gate cargo clippy --locked -p glass-shared --all-targets -- -D warnings
gate cargo test --locked -p cockpit-link -p cockpit-screen -p cockpit-xplane --all-targets
# Without `--all-targets`, which would make programs with tests out of the two stand-ins.
gate cargo test --locked -p cockpit-xplane-plugin --features plugin
RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" gate cargo doc --locked \
    -p cockpit-xplane-plugin -p glass-shared --features cockpit-xplane-plugin/plugin --no-deps
# A panic is contained only in a build that unwinds, so one that does not is refused.
echo "==> a release build with panic = abort is refused"
if out="$(CARGO_PROFILE_RELEASE_PANIC=abort cargo check --locked --release -p cockpit-xplane-plugin \
    --features plugin 2>&1)"; then
    echo "plugin: it builds with panic = abort" >&2
    exit 1
fi
grep -qF 'the plugin has to unwind' <<<"$out" || {
    printf 'plugin: it is refused for another reason:\n%s\n' "$out" >&2
    exit 1
}
gate cargo build --locked --release -p cockpit-xplane-plugin --features plugin
# Its tests need a graphics processor, which a runner of GitHub does not have.
if [ -n "${GITHUB_ACTIONS:-}" ]; then
    echo "==> NOT RUN: the tests of glass-shared, for there is no graphics processor here"
else
    # In one thread: a driver can hang if a device is opened while a thread that had one ends.
    gate cargo test --locked -p glass-shared -- --test-threads=1
fi
