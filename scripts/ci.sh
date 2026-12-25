#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Every check of the repository, in gate order. Each cargo step is `--locked`: a lock that does
# not match Cargo.toml is a failure, never an update.
set -euo pipefail
cd "$(dirname "$0")/.."

gate() {
    echo "==> $*"
    "$@"
}

for check in scripts/check-*.sh; do
    gate "$check"
done
gate cargo fmt --check
# The avionics stay fit for a computer without an operating system.
gate cargo check --locked -p avionics-base --features alloc --target thumbv7em-none-eabihf
# Nothing in the core allocates but what its features say.
gate cargo build --locked -p no-allocator --target thumbv7em-none-eabihf
gate cargo clippy --locked --workspace --all-targets -- -D warnings
gate cargo test --locked --workspace --all-targets --exclude sim-glass-view --exclude frame-picture
# One at a time: the Vulkan loader of Linux crashes now and then when one process makes several
# devices at once.
gate env RUST_TEST_THREADS=1 cargo test --locked -p sim-glass-view -p frame-picture --all-targets
# Examples are no target. Those of the base show what must not compile.
gate cargo test --locked -p avionics-base --doc
RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" gate cargo doc --locked --workspace --no-deps --features avionics-base/alloc
gate cargo build --locked --release --workspace --features avionics-base/alloc
