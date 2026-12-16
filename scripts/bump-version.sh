#!/usr/bin/env bash
# Keep the README install URL, workflow reference, and package metadata on the same patch.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
node --input-type=module <<'JS'
import { readFileSync, writeFileSync } from 'node:fs';
const read = name => readFileSync(name, 'utf8');
const pkg = JSON.parse(read('package.json'));
const lock = JSON.parse(read('package-lock.json'));
const current = pkg.version;
const match = /^(\d+\.\d+\.)(\d+)$/.exec(current);
if (!match) throw new Error('Expected a major.minor.patch version');
const next = match[1] + (Number(match[2]) + 1);
pkg.version = lock.version = lock.packages[''].version = next;

for (const name of ['README.md', 'docs/formal.md', '.github/workflows/formal.yml']) {
  const text = read(name)
    .replaceAll('/download/v' + current + '/specify-' + current + '.tgz', '/download/v' + next + '/specify-' + next + '.tgz')
    .replaceAll('.yml@v' + current, '.yml@v' + next)
    .replaceAll('default: v' + current + '\n', 'default: v' + next + '\n')
    .replaceAll('specify-ref: v' + current + ' ', 'specify-ref: v' + next + ' ');
  writeFileSync(name, text);
}
writeFileSync('package.json', JSON.stringify(pkg, null, 2) + '\n');
writeFileSync('package-lock.json', JSON.stringify(lock, null, 2) + '\n');
for (const file of ['Cargo.toml', 'Cargo.lock']) {
  const old = 'name = "specify"\nversion = "' + current + '"';
  if (!read(file).includes(old)) throw new Error('Stale ' + file);
  writeFileSync(file, read(file).replace(old, 'name = "specify"\nversion = "' + next + '"'));
}
console.log(next);
JS
./specify upgrade --quiet
node_modules/.bin/prettier --write formal/specify.install.json >/dev/null
./specify doctor --quiet
