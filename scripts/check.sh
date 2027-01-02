#!/usr/bin/env bash
# The whole check a merge waits for, on a machine with nothing set up: Argos runs it on every pull
# request (argos/validate) and agents run it before they push. It installs pinned tools into
# .specify/tools and node_modules, never globally, then runs the same checks as `npm run check`.
# Needs node, git, curl and rustup.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Tools a service's short PATH leaves out. Java runs Quint's model checker.
export PATH="$HOME/.cargo/bin:$PATH"
if ! java -version >/dev/null 2>&1; then
  for home in "$HOME"/.argos/jre/*/Contents/Home "$HOME"/.argos/jre/*; do
    if [ -x "$home/bin/java" ]; then
      export JAVA_HOME="$home" PATH="$home/bin:$PATH"
      break
    fi
  done
  java -version >/dev/null 2>&1 || { echo 'check.sh: Java 17 or later is required.' >&2; exit 127; }
fi

[ "${ARGOS_SKIP_INSTALL:-}" = 1 ] || npm ci --no-audit --no-fund
bash formal/install-tools.sh ael lean quint verus lemmascript
bash scripts/install-shellcheck.sh
export PATH="$PWD/.specify/tools/bin:$PATH"
rustup toolchain install 1.99.1 --profile minimal --component rustfmt,clippy
export RUSTUP_TOOLCHAIN=1.99.1

# Lake checks the one `challenge=` proof inside bubblewrap, which only Linux has. This script already
# runs the checkout's own build scripts and tests, so on a Mac the proof runs without that sandbox, and
# the gate's report says so. CI on Linux keeps the sandbox.
[ "$(uname -s)" = Darwin ] && export SPECIFY_TRUSTED_LOCAL_LEAN=1

npm run check
