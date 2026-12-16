#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked
mkdir -p dist/src/cli
cp bin/compat.mjs dist/src/cli/index.js
cp "${CARGO_TARGET_DIR:-target}/debug/specify" "bin/specify-$(uname -s)-$(uname -m)"
