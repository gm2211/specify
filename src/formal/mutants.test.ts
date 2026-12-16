import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test, type TestContext } from 'node:test';
import { isValidRun, matchesExpectation } from './check.js';
import { checkMutations } from './mutants.js';

function directory(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'specify-mutations-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

test('formal-check/Expected outcomes covers every status and expectation through the production Wasm adapter', () => {
  for (const status of ['holds', 'fails', 'timeout', 'error', 'unavailable'] as const) {
    for (const expected of ['holds', 'fails'] as const) {
      assert.equal(
        matchesExpectation(status, expected),
        status === expected,
        status + '/' + expected,
      );
    }
  }
});

test('formal-check/Report and exit status enumerates all 15 flag sequences in the Verdict model', () => {
  for (let length = 0; length <= 3; length++) {
    for (let bits = 0; bits < 2 ** length; bits++) {
      const flags = Array.from({ length }, (_, index) => (bits & (1 << index)) !== 0);
      assert.equal(
        isValidRun(flags),
        length !== 0 && !flags.includes(false),
        JSON.stringify(flags),
      );
    }
  }
});

test('formal-check/Report and exit status propagates a nonempty failed run and a successful control to the process', (t) => {
  const root = directory(t);
  const specs = join(root, 'openspec/specs/example');
  mkdirSync(specs, { recursive: true });
  writeFileSync(
    join(specs, 'spec.md'),
    '### Requirement: Verdict\n- Formal: quint policy.qnt safe\n',
  );
  writeFileSync(join(root, 'policy.qnt'), 'module policy { val safe = true }');
  const binary = join(root, 'quint-fixture');
  const cli = resolve('dist/src/cli/index.js');
  for (const success of [false, true]) {
    if (success)
      writeFileSync(binary, '#!/usr/bin/env node\nconsole.log("[ok] No violation found");\n', {
        mode: 0o700,
      });
    const result = spawnSync(
      process.execPath,
      [cli, 'formal', 'check', '--quint-bin', binary, '--root', root, '--format', 'json'],
      { encoding: 'utf8', timeout: 15000 },
    );
    assert.ifError(result.error);
    const report = JSON.parse(result.stdout);
    assert.equal(report.results.length, 1);
    assert.equal(report.results[0].outcome.status, success ? 'holds' : 'unavailable');
    assert.equal(report.results[0].ok, success);
    assert.equal(report.valid, success);
    assert.equal(result.status, success ? 0 : 1, result.stderr);
  }
});

function fixture(t: TestContext) {
  const root = directory(t);
  const plan = 'plan.json';
  const report = 'report.json';
  const source = 'def policy(): return False';
  const expected = { allow: false };
  const violation = { allow: true };
  const single = { id: 'ignore', requirement: 'rules/Reject', case: 'deny', expected, violation };
  const inventory = {
    version: 1,
    inputs: ['policy.py'],
    mutants: [single, { ...single, id: 'invert', requirement: 'rules/Invert' }],
  };
  const hash = (text: string) => createHash('sha256').update(text).digest('hex');
  const result = {
    id: single.id,
    case: single.case,
    baseline: { status: 'completed', value: expected },
    mutant: { status: 'completed', value: violation },
  };
  const other = { ...result, id: 'invert' };
  const document = {
    version: 1,
    planSha256: hash(JSON.stringify(inventory)),
    inputs: { 'policy.py': hash(source) },
    results: [result, other],
  };
  const run = (results: unknown[], requirement?: string) => {
    writeFileSync(join(root, report), JSON.stringify({ ...document, results }));
    return checkMutations(root, report, plan, requirement);
  };
  writeFileSync(join(root, plan), JSON.stringify(inventory));
  writeFileSync(join(root, 'policy.py'), source);
  return { root, run, result, other, document, inventory };
}

test('mutation/Caller mutation evidence distinguishes survivors from broken baselines and unrelated failures', (t) => {
  const { run, result, other } = fixture(t);
  assert.equal(run([result, other]).valid, true);
  const survived = run([{ ...result, mutant: result.baseline }, other]);
  assert.equal(survived.valid, false);
  assert.equal(survived.results[0].status, 'survived');
  for (const change of [
    { baseline: result.mutant },
    { mutant: { status: 'timeout', value: result.mutant.value } },
    { mutant: { status: 'completed', value: { error: 'crash' } } },
    { mutant: { ...result.mutant, error: 'killed by signal' } },
    { mutant: null },
    { case: 'other input' },
  ]) {
    const check = run([{ ...result, ...change }, other]);
    assert.equal(check.valid, false);
    assert.equal(check.results[0].status, 'inconclusive');
  }
});

test('mutation/Caller mutation evidence pins the plan, input bytes, unique IDs and selected inventory', (t) => {
  const { root, run, result, other, document, inventory } = fixture(t);
  for (const rows of [
    [],
    [result],
    [result, result, other],
    [result, other, { ...result, id: 'unexpected' }],
  ])
    assert.equal(run(rows).valid, false);
  assert.equal(run([result], 'rules/Reject').valid, true);
  assert.equal(run([result], 'rules/Invert').valid, false);
  assert.equal(run(document.results, 'rules/Unknown').valid, false);
  writeFileSync(join(root, 'policy.py'), 'def policy(): return True');
  assert.match(run(document.results).message ?? '', /digest mismatch/);
  writeFileSync(join(root, 'policy.py'), 'def policy(): return False');
  writeFileSync(
    join(root, 'plan.json'),
    JSON.stringify({ ...inventory, mutants: [inventory.mutants[0]] }),
  );
  assert.match(run([result]).message ?? '', /digest mismatch/);
});
