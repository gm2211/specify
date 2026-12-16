#!/usr/bin/env bash
# Build a host-only release without publishing or touching the development launcher.
set -euo pipefail
cd "$(dirname "$0")/.."

platform="$(uname -s)-$(uname -m)"
version=$(node -p "require('./package.json').version")
archive="specify-$version.tgz"
out="$PWD/dist/local/$platform"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

cargo build --locked --release --bin specify
# Only include tracked project files and the freshly built host executable.
git ls-files -z -- package.json LICENSE README.md bin/specify docs examples skills |
  tar -cf - --null -T - | tar -xf - -C "$stage"
mkdir -p "$stage/dist/src/cli"
cp bin/compat.mjs "$stage/dist/src/cli/index.js"
cp "${CARGO_TARGET_DIR:-target}/release/specify" "$stage/bin/specify-$platform"

(
  cd "$stage"
  npm pack --ignore-scripts --silent
  shasum -a 256 "$archive" > SHA256SUMS
  tar -xzf "$archive"
  for entry in package/bin/specify package/dist/src/cli/index.js; do
    if [[ "$entry" == *.js ]]; then
      actual=$(node "$entry" --version)
    else
      actual=$("$entry" --version)
    fi
    if [[ "$actual" != "$version" ]]; then
      echo "$entry returned $actual, expected $version" >&2
      exit 1
    fi
  done
)
mkdir -p "$out"
mv "$stage/$archive" "$stage/SHA256SUMS" "$out/"
(cd "$out" && shasum -a 256 -c SHA256SUMS)
echo "Host package and checksums in $out"
