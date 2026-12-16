import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { checkRefinement } from './refinement.js';

const first = 'counter/Increment';
const second = 'counter/Reset';
const contract = {
  version: 1,
  sources: ['source.py'],
  artifacts: ['bundle.zip'],
  cases: [
    { requirement: first, input: { n: 1, delta: 1 }, expected: { value: 2 } },
    { requirement: first, input: { n: 0, delta: 1 }, expected: { value: 1 } },
    { requirement: second, input: [1, 2], expected: null },
  ],
};
const observations = [
  { requirement: second, input: [1, 2], actual: null },
  { requirement: first, input: { delta: 1, n: 0 }, actual: { value: 1 } },
  { requirement: first, input: { delta: 1, n: 1 }, actual: { value: 2 } },
];

function fixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'specify-refine-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const write = (name: string, text: string) => writeFileSync(join(root, name), text);
  mkdirSync(join(root, 'openspec/specs/counter'), { recursive: true });
  mkdirSync(join(root, 'formal'));
  mkdirSync(join(root, 'reports'));
  write(
    'openspec/specs/counter/spec.md',
    '## Requirements\n\n### Requirement: Increment\n\n### Requirement: Reset\n',
  );
  write('source.py', 'source');
  write('bundle.zip', 'artifact');
  const sha = (text: string) => createHash('sha256').update(text).digest('hex');
  const run = (rows: unknown, reviewed = contract, requirement?: string) => {
    const bytes = JSON.stringify(reviewed);
    write('formal/refinement.json', bytes);
    write(
      'reports/refinement.json',
      JSON.stringify({
        version: 1,
        contractSha256: sha(bytes),
        files: { 'source.py': sha('source'), 'bundle.zip': sha('artifact') },
        observations: rows,
      }),
    );
    return checkRefinement(root, undefined, undefined, requirement);
  };
  return { root, run, write };
}

test('refinement/Finite case coverage compares JSON structurally and reports witnesses and missing behavior', (t) => {
  const { run } = fixture(t);
  const pass = run(observations);
  assert.equal(pass.valid, true, pass.failures.join('\n'));
  assert.equal(pass.scope, 'finite-cases-only');
  assert.equal(pass.matched, 3);
  assert.equal(pass.witnesses.length, 2);
  const missing = run(observations.slice(1));
  assert.equal(missing.valid, false);
  assert.deepEqual(missing.counterexamples, [
    { requirement: second, input: [1, 2], expected: null },
  ]);
  const failed = run([{ ...observations[0], actual: false }, ...observations.slice(1)]);
  assert.equal(failed.valid, false);
  assert.deepEqual(failed.counterexamples, [
    { requirement: second, input: [1, 2], expected: null, actual: false },
  ]);
  const filtered = run(observations.slice(1), contract, first);
  assert.equal(filtered.valid, true);
  assert.equal(filtered.total, 2);
  assert.equal(run(observations, contract, 'counter/Unknown').valid, false);
});

test('refinement/Finite case coverage rejects duplicate, contradictory, extra and vacuous cases', (t) => {
  const { run } = fixture(t);
  const extra = { ...observations[0], input: [2, 1] };
  for (const rows of [
    [],
    [...observations, extra],
    [...observations, observations[0]],
    [...observations, { ...observations[2], input: { n: 1, delta: 1 }, actual: { value: 99 } }],
    [...observations, { ...extra, requirement: 'counter/Absent' }],
    [{ requirement: second, input: [1, 2] }, ...observations.slice(1)],
    [{ ...observations[0], actual: null, error: 'operation failed' }, ...observations.slice(1)],
  ])
    assert.equal(run(rows).valid, false);
  assert.equal(run([], { ...contract, cases: [] }).valid, false);
  assert.equal(
    run(observations, { ...contract, cases: [...contract.cases, contract.cases[1]] }).valid,
    false,
  );
});

test('refinement/Evidence identity rejects stale sources, stale artifacts, changed contracts and missing reports', (t) => {
  const { root, run, write } = fixture(t);
  assert.equal(checkRefinement(root).valid, false);
  assert.equal(run(observations).valid, true);
  for (const [file, original] of [
    ['source.py', 'source'],
    ['bundle.zip', 'artifact'],
    ['formal/refinement.json', JSON.stringify(contract)],
  ]) {
    write(file, original + ' ');
    const stale = checkRefinement(root);
    assert.equal(stale.valid, false);
    assert.match(stale.failures[0], /stale/);
    write(file, original);
  }
  assert.equal(run(observations, { ...contract, artifacts: [] }).valid, false);
  assert.equal(checkRefinement(root, '../reports/refinement.json').valid, false);
});
