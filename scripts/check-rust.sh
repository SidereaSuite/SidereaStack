#!/usr/bin/env bash
# Local check of the Rust workspace (SIDEREA-231, no CI): format, lints, tests and the crate dependency rule.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/check-crate-deps.sh
