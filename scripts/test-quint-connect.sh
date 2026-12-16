#!/usr/bin/env bash
set -euo pipefail

report=${1:-/dev/stdout}
write_report() {
  printf 'TAP version 13\n1..1\n%s 1 - gate/Rust trace replay\n' "$1" > "$report"
}

# Leave a failing result if setup or compilation fails, including over a previous successful run.
if [[ "$report" != /dev/stdout ]]; then
  mkdir -p "$(dirname "$report")"
  write_report 'not ok'
fi

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

run_replay() {
  local quint_bin quint_dir version
  quint_bin=$(command -v quint) || { echo 'Quint 0.33.1 is required on PATH.'; return 1; }
  quint_dir=$(cd "$(dirname "$quint_bin")" && pwd) || return
  quint_bin="$quint_dir/$(basename "$quint_bin")"
  version=$("$quint_bin" --version) || return
  if [[ "$version" != 0.33.1 ]]; then
    printf 'Quint 0.33.1 is required, found %s.\n' "$version"
    return 1
  fi
  # Quint Connect 0.1.2 calls "quint run" without a simulator option. Use the evaluator
  # bundled with the pinned npm package so replay needs no additional binary download.
  cat > "$work/quint" <<'QUINT' || return
#!/usr/bin/env bash
exec "$SPECIFY_QUINT" "$@" --backend typescript
QUINT
  chmod +x "$work/quint" || return

  SPECIFY_QUINT="$quint_bin" PATH="$work:$PATH" CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$work/target}" \
    cargo test --locked --manifest-path "$root/verification/quint-connect/Cargo.toml" --test verdict
}

if run_replay >&2; then
  write_report ok
else
  status=$?
  write_report 'not ok'
  exit "$status"
fi
