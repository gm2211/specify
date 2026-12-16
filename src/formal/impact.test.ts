import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { impactReport } from './impact.js';
import { runGate, writeLock } from './gate.js';
import { createReceipt } from './receipt.js';

const spec = 'openspec/specs/cart/spec.md';
const heading = '### Requirement: Reserve\n';
function fixture() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'impact-'));
  function write(file: string, content: string) {
    const full = path.join(root, file);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, content);
  }
  const git = (...args: string[]) => execFileSync('git', ['-C', root, ...args], { stdio: 'pipe' });
  git('init', '-q');
  write('formal/specify.json', '{"policy":"strict"}');
  write('src/cart.go', 'package cart');
  return {
    root,
    write,
    git,
    commit() {
      writeLock(root);
      git('add', '.');
      git('-c', 'user.name=Test', '-c', 'user.email=test@example.org', 'commit', '-qm', 'base');
    },
  };
}

test('impact detects relocked intent, selectors, bounds, model helpers and declared dependencies', (t) => {
  const { root, write, commit } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const original =
    heading +
    'Stock must stay positive.\n- Implementation: src/cart.go\n- Dependency: helper.lib\n- Formal: quint C.qnt safe backend=apalache max-steps=3\n- Verify: test stock\n';
  const delta = 'openspec/changes/cart/specs/cart/spec.md';
  write(delta, heading);
  write(spec, original);
  write('helper.lib', 'old');
  write('C.qnt', 'val guard = count > 0\nval safe = guard');
  commit();
  write('src/cart.go', 'package cart // updated');
  write('src/unmapped.go', 'package cart');
  const impact = impactReport(root);
  assert.deepEqual(impact.affected, [
    { requirementId: 'cart/Reserve', reasons: ['Implementation src/cart.go'], tests: ['stock'] },
  ]);
  assert.deepEqual(impact.unmapped, ['src/unmapped.go']);
  assert.equal(impact.lockStatus, 'ok');
  assert.throws(() => impactReport(root, 'unknown-ref'), /Git base/);
  write(
    spec,
    original
      .replace('positive', 'negative')
      .replace('test stock', 'test other')
      .replace('steps=3', 'steps=1'),
  );
  write('helper.lib', 'new');
  write('C.qnt', 'val guard = true\nval safe = guard');
  writeLock(root);
  const result = impactReport(root);
  assert.equal(result.lockStatus, 'ok');
  assert.deepEqual(
    result.drift.map((d) => d.kind),
    ['intent-changed', 'tests-changed', 'bindings-changed', 'bounds-changed', 'model-changed'],
  );
  assert.ok(
    result.drift.every((d) => !d.covered),
    'preexisting delta cannot authorize new drift',
  );
  write(delta, '## MODIFIED Requirements\n' + heading + 'Stock must stay negative.');
  assert.ok(impactReport(root).drift.every((d) => d.covered));
});

test('gate checks bound evidence for this requirement and rejects stale inputs', async (t) => {
  const { root, write, commit } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const text =
    heading +
    '- Formal: none (native behavior)\n- Implementation: src/cart.go\n- Evidence: conform rules.json run.jsonl\n';
  write(spec, text);
  write('formal/specify.json', '{"policy":"strict","receipt":"receipt.json"}');
  const rule = {
    requirement: 'cart/Reserve',
    operation: 'reserve',
    expect: { 'output.ok': false },
  };
  write('rules.json', JSON.stringify([rule]));
  const observe = (ok: boolean) =>
    write(
      'run.jsonl',
      JSON.stringify({
        requirement: rule.requirement,
        operation: rule.operation,
        input: { stock: 0 },
        output: { ok },
      }),
    );
  const capture = () => write('receipt.json', JSON.stringify(createReceipt(root)));
  commit();
  const missing = await runGate({ root });
  assert.equal(missing.valid, false);
  const hook = await runGate({ root, skipVerify: true });
  assert.equal(hook.valid, true);
  observe(false);
  capture();
  const passed = await runGate({ root });
  assert.equal(passed.valid, true);
  write('src/cart.go', 'package changed');
  const stale = await runGate({ root });
  assert.match(stale.failures.join(' '), /Stale evidence receipt for src\/cart\.go/);
  observe(true);
  capture();
  const failed = await runGate({ root });
  assert.match(failed.failures.join(' '), /cart\/Reserve: conform/);
  write(spec, text.replace('src/cart.go', 'missing.go'));
  const absent = await runGate({ root, skipVerify: true });
  assert.match(absent.failures.join(' '), /missing.go/);
  write(spec, text.replace('src/cart.go', '../cart.go'));
  const invalid = await runGate({ root });
  assert.match(invalid.failures.join(' '), /project-relative/);
});

test('impact detects removal deltas and ignores proposal examples as drift approval', async (t) => {
  const { root, write, commit } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const original = heading + 'Must deny.\n- Formal: none (native behavior)\n- Verify: test stock\n';
  write(spec, original);
  commit();
  const delta = 'openspec/changes/undo/specs/cart/spec.md';
  write(delta, '## REMOVED Requirements\n' + heading);
  const pending = impactReport(root);
  assert.deepEqual(pending.affected, [
    { requirementId: 'cart/Reserve', reasons: ['spec ' + delta], tests: ['stock'] },
  ]);
  fs.unlinkSync(path.join(root, delta));
  write('openspec/changes/undo/examples/specs/cart/spec.md', heading);
  write(spec, original.replace('deny', 'allow'));
  writeLock(root);
  const gate = await runGate({ root, skipVerify: true });
  assert.match(gate.failures.join(' '), /intent-changed without an OpenSpec change/);
  write(
    'openspec/changes/archive/2026-12-16-undo/specs/cart/spec.md',
    '## MODIFIED Requirements\n' + heading + 'Must allow.',
  );
  const archived = await runGate({ root, skipVerify: true });
  assert.deepEqual(archived.failures, []);
});

test('impact detects normalized model paths and --changed runs their checks', async (t) => {
  const { root, write, commit } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  write(spec, heading + '- Formal: lean ./formal/Proof.lean Reserve.ok\n- Verify: test stock\n');
  write('formal/Proof.lean', 'theorem Reserve.ok : True := trivial');
  commit();
  write('formal/Proof.lean', 'invalid');
  writeLock(root);
  write('openspec/changes/archive/2026-12-16-fix/specs/cart/spec.md', heading);
  const impact = impactReport(root);
  assert.ok(impact.affected[0].reasons.includes('lean formal/Proof.lean'));
  const gate = await runGate({
    root,
    changed: true,
    skipVerify: true,
    leanBin: path.join(root, 'absent'),
  });
  assert.equal(gate.skippedChecks, 0);
  assert.equal(gate.results[0].outcome.status, 'unavailable');
  assert.equal(gate.valid, false);
});

test('impact detects stale branch deltas that were already archived upstream', (t) => {
  const { root, write, git, commit } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const delta = 'openspec/changes/old/specs/cart/spec.md';
  const text = heading + 'Must deny.\n- Formal: none (native behavior)\n';
  write(spec, text);
  write(delta, text);
  commit();
  git('branch', 'stale');
  fs.unlinkSync(path.join(root, delta));
  write('openspec/changes/archive/old/specs/cart/spec.md', text);
  commit();
  git('branch', 'upstream');
  git('switch', 'stale');
  write(spec, text.replace('deny', 'allow'));
  writeLock(root);
  assert.equal(impactReport(root, 'upstream').drift[0].covered, false);
});

test('gate checks bound evidence in bold lists and reports malformed directives without parsing prose', async (t) => {
  const { root, write } = fixture();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const prose =
    'Evidence: introduction\n- Dependency: Redis 7\n' +
    heading +
    'Dependency: behavior described in prose.\n- Formal: none (native)\n';
  write(
    spec,
    prose + '- **Evidence:** conform absent.json report.jsonl\n- Dependency: ../unsafe\n',
  );
  writeLock(root);
  const strict = await runGate({ root });
  assert.match(strict.failures.join(' '), /absent.json/);
  assert.match(strict.failures.join(' '), /spec.md:7: invalid Dependency/);
  const warn = await runGate({ root, policy: 'warn' });
  assert.equal(warn.valid, true);
  assert.equal(warn.warnings.length, 2);
});
