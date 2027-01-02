#!/usr/bin/env bash
# Installs the pinned, checksum-verified ShellCheck into .specify/tools/bin, unless one is already on PATH.
set -euo pipefail

command -v shellcheck >/dev/null && exit 0
bin="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/.specify/tools/bin"
[ -x "$bin/shellcheck" ] && exit 0

version=0.11.0
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) name=darwin.aarch64 sum=56affdd8de5527894dca6dc3d7e0a99a873b0f004d7aabc30ae407d3f48b0a79 ;;
  Darwin-x86_64) name=darwin.x86_64 sum=3c89db4edcab7cf1c27bff178882e0f6f27f7afdf54e859fa041fca10febe4c6 ;;
  Linux-x86_64) name=linux.x86_64 sum=8c3be12b05d5c177a04c29e3c78ce89ac86f1595681cab149b65b97c4e227198 ;;
  Linux-aarch64 | Linux-arm64) name=linux.aarch64 sum=12b331c1d2db6b9eb13cfca64306b1b157a86eb69db83023e261eaa7e7c14588 ;;
  *) echo "install-shellcheck: no pinned build for $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location --proto '=https' --retry 3 --output "$work/sc.tar.xz" \
  "https://github.com/koalaman/shellcheck/releases/download/v$version/shellcheck-v$version.$name.tar.xz"
if command -v sha256sum >/dev/null; then actual="$(sha256sum "$work/sc.tar.xz")"; else actual="$(shasum -a 256 "$work/sc.tar.xz")"; fi
if [ "${actual%% *}" != "$sum" ]; then
  echo "install-shellcheck: checksum mismatch, got ${actual%% *}" >&2
  exit 1
fi
tar -xJf "$work/sc.tar.xz" -C "$work"
mkdir -p "$bin"
install -m 0755 "$work/shellcheck-v$version/shellcheck" "$bin/shellcheck"
