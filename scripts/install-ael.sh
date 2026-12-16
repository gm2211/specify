#!/usr/bin/env bash
set -euo pipefail
work="$(mktemp -d "$RUNNER_TEMP/specify-ael.XXXXXX")"
archive=ael-x86_64-unknown-linux-gnu.tar.gz
curl --retry 3 -sSLfo "$work/$archive" \
  "https://github.com/0xff-ai/ael/releases/download/v${AEL_VERSION}/$archive"
printf '%s  %s\n' "$AEL_SHA256" "$work/$archive" | sha256sum --check --strict
tar -xzf "$work/$archive" -C "$work"
"$work/ael" --version
echo "$work" >> "$GITHUB_PATH"
