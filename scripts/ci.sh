#!/usr/bin/env bash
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
gate cargo check --locked -p avionics-base --target thumbv7em-none-eabihf
gate cargo clippy --locked --workspace --all-targets -- -D warnings
gate cargo test --locked --workspace --all-targets
RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" gate cargo doc --locked --workspace --no-deps
gate cargo build --locked --release --workspace
