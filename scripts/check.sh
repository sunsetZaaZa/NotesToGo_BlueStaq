#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -f Cargo.lock ]]; then
  echo 'Cargo.lock missing: run cargo generate-lockfile, review and commit it first.' >&2
  exit 1
fi
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
