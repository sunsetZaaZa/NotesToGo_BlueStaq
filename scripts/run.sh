#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export NOTES_ENV=development
exec cargo run --locked
