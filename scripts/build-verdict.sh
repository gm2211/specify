#!/usr/bin/env bash
# Capture the same Rust modules the CLI compiles as a native library for the observation harness.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
rustc --edition 2024 --crate-type rlib --crate-name verdict src/verdict.rs -o reports/libverdict.rlib
