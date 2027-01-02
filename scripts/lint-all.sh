#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null 2>&1; then
  for d in "${CARGO_HOME:-$HOME/.cargo}/bin" "$HOME"/.rustup/toolchains/*/bin; do
    if [ -x "$d/cargo" ]; then
      PATH="$d:$PATH"
      break
    fi
  done
  export PATH
fi
npm run quality
