import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test, { type TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { allowCoverageGap } from '../formal/debt-policy.js';

const cli = fileURLToPath(new URL('./index.js', import.meta.url));
const spec = 'openspec/specs/queue/spec.md';
const baseline = 'formal/specify.baseline.json';
const legacy = '### Requirement: Retry\n\nThe queue SHALL retry once.\n';
const waiver = '- Formal: none (native boundary)\n';
const bind = '- Implementation: src/queue.py\n';

function project(t: TestContext) {
  const root = fs.mkdtempSync(path.join(tmpdir(), 'specify-adopt-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const read = (file: string) => fs.readFileSync(path.join(root, file), 'utf8');
  const put = (file: string, text: string) => {
    const target = path.join(root, file);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, text);
  };
  const git = (...args: string[]) =>
    execFileSync(
      'git',
      ['-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', ...args],
      { cwd: root },
    );
  const save = () => {
    git('add', '.');
    git('commit', '-qm', 'Snapshot');
  };
  function run(expected: number, ...args: string[]) {
    const result = spawnSync(process.execPath, [cli, ...args, '--json'], {
      cwd: root,
      encoding: 'utf8',
    });
    assert.equal(
      result.status,
      expected,
      args.join(' ') + '\n' + result.stderr + result.stdout.slice(0, 1000),
    );
    return JSON.parse(result.stdout);
  }
  const init = () => run(0, 'init', '--skip-openspec', '--tools', 'none');
  return { root, put, read, git, save, run, init };
}

test('adoption/Incremental coverage permits only unchanged legacy gaps and enforces active proposals', (t) => {
  for (const incremental of [false, true])
    for (const recorded of [false, true])
      for (const proposal of [false, true]) {
        assert.equal(
          allowCoverageGap(incremental, recorded, proposal),
          Number(incremental) + Number(recorded) - Number(proposal) === 2,
        );
      }
  const { put, read, run, init } = project(t);
  put(spec, legacy);
  put('src/queue.py', 'def retry(): pass');
  assert.equal(init().adoption.gaps, 1);
  const initial = read(baseline);
  const report = run(0, 'verify');
  assert.equal(report.policy, 'incremental');
  assert.match(report.warnings.join(' '), /Baseline gap/);
  run(1, 'gate', '--policy', 'strict');
  put(spec, legacy + '#### Scenario: New case\n\n- WHEN retrying\n');
  init();
  assert.equal(read(baseline), initial);
  run(1, 'gate');
  run(10, 'baseline', '--refresh');
  put(spec, legacy);
  const change = 'openspec/changes/retry/specs/queue/spec.md';
  put(change, '## MODIFIED Requirements\n' + legacy);
  assert.match(run(1, 'gate').failures.join(' '), /change retry/);
  put(change, '## MODIFIED Requirements\n' + legacy + waiver + bind);
  put('src/queue.py', 'def retry(): return 1');
  const draft = run(0, 'impact', '--file', 'src/queue.py');
  assert.deepEqual(draft.affectedRequirements, ['queue/Retry']);
  assert.equal(draft.proposals[0].change, 'retry');
  run(0, 'gate');
  put(change, '');
  run(1, 'gate');
  put(spec, legacy + waiver + bind);
  run(0, 'lock');
  assert.match(run(1, 'gate').failures.join(' '), /--refresh/);
  const reduced = run(0, 'baseline', '--refresh');
  assert.deepEqual(reduced.sources, {});
  assert.deepEqual(reduced.findings, {});
  run(0, 'gate');
  put(spec, legacy);
  run(1, 'gate');
});

test('adoption/Source budget catches changed files, new code and edited baselines against a Git base', (t) => {
  const { git, save, put, read, init, run } = project(t);
  git('init', '-q');
  put('app.xyz', 'old');
  save();
  init();
  save();
  const old = read(baseline);
  assert.equal(run(0, 'gate').policy, 'incremental');
  put('app.xyz', 'new');
  run(1, 'gate', '--changed');
  run(10, 'baseline', '--refresh');
  const forged = JSON.parse(old);
  forged.sources['app.xyz'] = createHash('sha256').update('new').digest('hex');
  put(baseline, JSON.stringify(forged));
  save();
  assert.match(run(1, 'gate', '--base', 'HEAD^').failures.join(' '), /app\.xyz/);
  put('other.rb', 'puts 1');
  assert.match(run(1, 'gate').failures.join(' '), /other\.rb/);
  run(10, 'impact', '--base', 'bogus');
  run(10, 'baseline');
});

test('adoption/Greenfield starts strict, upgrades preserve custom settings and new code requires a binding', (t) => {
  const { root, init, read, put, run } = project(t);
  assert.equal(run(0, 'status').initialized, false);
  assert.deepEqual(fs.readdirSync(root), []);
  init();
  put('bun.lockb', 'lock');
  put('assets/logo.webp', 'image');
  assert.equal(run(0, 'gate').policy, 'strict');
  assert.equal(run(0, 'doctor').ok, true);
  const record = 'formal/specify.install.json';
  const settings = JSON.parse(read(record));
  assert.deepEqual(settings.tools, ['none']);
  put(record, JSON.stringify({ ...settings, cliVersion: '0.1.0' }));
  run(1, 'doctor');
  const unchanged = read(record);
  assert.equal(run(0, 'upgrade', '--dry-run').applied, false);
  assert.equal(read(record), unchanged);
  run(0, 'upgrade');
  run(0, 'doctor');
  put('src/queue.py', 'def retry(): return True');
  run(1, 'gate');
  put(spec, legacy + waiver + bind);
  run(0, 'lock');
  run(0, 'gate');
  put('formal/specify.json', '{"schemaVersion":999}');
  run(1, 'doctor');
  run(2, 'upgrade');
  assert.equal(read('formal/specify.json'), '{"schemaVersion":999}');
});

test('adoption/Impact follows callers, missing decisions, removed Verify links and contradictory test results', (t) => {
  const { git, save, put, run, init } = project(t);
  git('init', '-q');
  put('src/q.ts', 'export const retry=()=>true;');
  put('src/caller.ts', "import {retry} from './q.js';\nretry();\n");
  put('adr/1.md', 'Retry once');
  const content = legacy + waiver + '- Implementation: src/q.ts\n- Decision: adr/1.md\n';
  put(spec, content + '- Verify: test retry\n');
  put('queue.tap', 'TAP version 13\nnot ok 1 - retry\n1..1\n');
  init();
  put('formal/specify.json', '{"policy":"incremental","testReports":["queue.tap"]}');
  run(0, 'lock');
  save();
  const impact = run(0, 'impact', '--file', 'src/caller.ts', '--requirement', 'queue/Retry');
  assert.deepEqual(impact.requirements[0].affected, ['src/caller.ts']);
  assert.equal(impact.requirements[0].observed, 'contradicted');
  assert.equal(impact.reportRevision, 'unverified');
  assert.deepEqual(run(0, 'impact', '--file', './src/q.ts').affectedRequirements, ['queue/Retry']);
  run(10, 'impact', '--file', '../outside.ts');
  run(1, 'verify');
  put('queue.tap', 'TAP version 13\nok 1 - retry\n1..1\n');
  run(0, 'gate');
  git('rm', '-q', 'adr/1.md');
  assert.deepEqual(run(0, 'drift').requirements[0].missing, ['adr/1.md']);
  put('adr/1.md', 'Retry once');
  put(spec, content);
  run(0, 'lock');
  assert.equal(run(0, 'drift').deltas[0].weakened, true);
  assert.match(run(1, 'gate').failures.join(' '), /without an OpenSpec change/);
  put(
    'openspec/changes/archive/review/specs/queue/spec.md',
    '## MODIFIED Requirements\n' + content,
  );
  run(0, 'gate');
  put(spec, content + '- Caller: ../outside\n');
  assert.match(run(1, 'gate').failures.join(' '), /invalid Caller/);
});

test('adoption/Incremental coverage refuses an inherited gap after a bound implementation edit', (t) => {
  const { put, init, run } = project(t);
  put('src/queue.py', 'def retry(): return False');
  put(spec, legacy + bind);
  init();
  run(0, 'gate');
  put('src/queue.py', 'def retry(): return True');
  assert.match(run(1, 'gate').failures.join(' '), /coverage gap/);
  run(10, 'baseline', '--refresh');
  const proposal = 'openspec/changes/close-gap/specs/queue/spec.md';
  put(proposal, '## MODIFIED Requirements\n' + legacy + bind);
  run(1, 'gate');
  put(proposal, '## MODIFIED Requirements\n' + legacy + bind + waiver);
  run(0, 'gate');
  put(proposal, '');
  run(1, 'gate');
});

test('adoption/Source budget distinguishes confidential file exclusions from production code', (t) => {
  const { put, run, init, git } = project(t);
  init();
  const paths = [
    'src/math/min.ts',
    'src/spec/parser.ts',
    'src/coverage/policy.ts',
    'src/auth/token.ts',
    'src/env.ts',
    'src/build/deps/target/password.rb',
  ];
  for (const file of paths) put(file, '// Data never printed');
  for (const inGit of [false, true]) {
    if (inGit) git('init', '-q');
    const result = run(1, 'gate');
    for (const file of paths) assert.ok(result.failures.some((s: string) => s.includes(file)));
  }
});

test('adoption/Impact tolerates preexisting decision prose and repairs invalid historical bindings', (t) => {
  const { put, run, init, git, save } = project(t);
  git('init', '-q');
  const prose =
    '## Purpose\nDependency: Redis\n\n' +
    legacy +
    waiver +
    '- Decision: use a queue: FIFO\n- Decision: use SQLite\n- Implementation: ./src/queue.py\n- Dependency: Node.js\n- Dependency: Express.js\n- Decision: v2.0\n- Decision: https://example.com/adr/7\n';
  put('src/queue.py', 'def retry(): pass');
  put(spec, prose);
  init();
  run(0, 'gate');
  put(spec, prose + '- Caller: ../invalid.ts\n');
  save();
  assert.match(run(1, 'gate').failures.join(' '), /invalid Caller/);
  put(spec, prose);
  run(0, 'gate', '--base', 'HEAD');
});
