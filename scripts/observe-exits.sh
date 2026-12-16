#!/usr/bin/env bash
# Exercise the packaged CLI after npm run build. Only the Quint process is a fixture.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
: > reports/exit.jsonl
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
archive=$(npm pack --offline --cache "$scratch/npm-cache" --ignore-scripts --silent --pack-destination "$scratch")
tar -xzf "$scratch/$archive" -C "$scratch"
node --input-type=module - "$scratch" <<'NODE'
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const work = process.argv[2];
const cli = join(work, 'package/dist/src/cli/index.js');
const specs = join(work, 'openspec/specs/fixture');
mkdirSync(specs, { recursive: true });
writeFileSync(join(work, 'Counter.qnt'), 'module Counter {}\n');
writeFileSync(join(work, 'quint'), `#!/bin/sh
case " $* " in
  *" --invariant safe "*) echo '[ok] No violation found' ;;
  *" --invariant broken "*) echo '[violation] Found an issue'; exit 1 ;;
  *) exit 2 ;;
esac
`, { mode: 0o700 });

function observe(scenario, properties, outcomes) {
  const lines = properties.map(property => '- Formal: quint Counter.qnt ' + property);
  writeFileSync(join(specs, 'spec.md'), [
    '### Requirement: Verdict', ...lines, '', '### Requirement: Unlinked', ''
  ].join('\n'));
  const binary = join(work, scenario === 'unavailable' ? 'missing' : 'quint');
  const child = spawnSync(process.execPath,
    [cli, 'formal', 'check', '--root', work, '--quint-bin', binary, '--format', 'json'],
    { encoding: 'utf8', timeout: 15000 });
  assert.ifError(child.error);
  assert.ok(Number.isInteger(child.status), 'CLI terminated without exit status');
  const { valid, results, unlinkedRequirementIds } = JSON.parse(child.stdout);
  // Ensure each fixture reached its intended branch before recording actual verdicts.
  assert.deepEqual(results.map(r => r.outcome.status), outcomes, scenario);
  assert.deepEqual(unlinkedRequirementIds, properties.length
    ? ['fixture/Unlinked'] : ['fixture/Verdict', 'fixture/Unlinked']);
  return JSON.stringify({
    requirement: 'formal-check/Report and exit status',
    operation: 'formal check',
    input: { scenario, checks: properties.length },
    output: { exit: child.status, valid, results: results.length },
  });
}

const observations = [
  observe('holds', ['safe'], ['holds']),
  observe('expected-counterexample', ['safe', 'broken expect=fails'], ['holds', 'fails']),
  observe('unexpected-counterexample', ['broken'], ['fails']),
  observe('unexpected-holds', ['safe expect=fails'], ['holds']),
  observe('mixed', ['safe', 'broken'], ['holds', 'fails']),
  observe('unavailable', ['broken expect=fails'], ['unavailable']),
  observe('empty', [], []),
];
writeFileSync('reports/exit.jsonl', observations.join('\n') + '\n');
NODE
