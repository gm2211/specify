#!/usr/bin/env bash
set -euo pipefail

: "${RUNNER_TEMP:?GitHub Actions temporary directory is required}"
: "${GITHUB_PATH:?GitHub Actions path file is required}"

lemmascript_version=0.6.20
dafny_version=4.11.0
dafny_archive="dafny-${dafny_version}-x64-ubuntu-22.04.zip"
dafny_sha256=a46a9ff7cdd720f7955854c78e95df13f4cfe6b80691b05f8654fe19e8267179
install_dir="$(mktemp -d "${RUNNER_TEMP}/specify-lemmascript.XXXXXX")"

curl --fail --silent --show-error --location --retry 3 --output "$install_dir/lsc.tgz" \
  "https://registry.npmjs.org/lemmascript/-/lemmascript-${lemmascript_version}.tgz"
expected='aEY3ptjMoqslc58NqlspcuSsF0Ofln/MgadL99HpZ/oTeT+5Dsp0kAYEwy7bVwgcWk+NQXs/D5LDo9DDCSyoLw=='
actual="$(openssl dgst -sha512 -binary "$install_dir/lsc.tgz" | base64 -w0)"
[[ "$actual" == "$expected" ]] || { echo 'LemmaScript checksum mismatch' >&2; exit 1; }
npm install --global --prefix "${install_dir}/npm" --ignore-scripts --no-audit --no-fund \
  "$install_dir/lsc.tgz"

(
  cd "${install_dir}"
  curl --fail --silent --show-error --location --retry 3 --output "${dafny_archive}" \
    "https://github.com/dafny-lang/dafny/releases/download/v${dafny_version}/${dafny_archive}"
  printf '%s  %s\n' "${dafny_sha256}" "${dafny_archive}" | sha256sum --check -
  unzip -q "${dafny_archive}"
  rm "${dafny_archive}"
)

"${install_dir}/npm/bin/lsc" version
"${install_dir}/dafny/dafny" --version
printf '%s\n' "${install_dir}/npm/bin" "${install_dir}/dafny" >> "${GITHUB_PATH}"
