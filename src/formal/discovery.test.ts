import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import { discover } from './discovery.js';

function fixture(t: TestContext): string {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-discover-'));
  t.after(() => fs.rmSync(root, { force: true, recursive: true }));
  return root;
}

function put(root: string, filename: string, content: string): void {
  const absolute = path.join(root, filename);
  fs.mkdirSync(path.dirname(absolute), { recursive: true });
  fs.writeFileSync(absolute, content);
}

function git(root: string, ...args: string[]): string {
  return execFileSync('git', ['-C', root, '-c', 'core.hooksPath=/dev/null', ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  }).trim();
}

test('discovery inventories an unfamiliar project and identifies unconfirmed leads without executing it', (t) => {
  const root = fixture(t);
  put(root, 'package.json', '{"scripts":{"test":"touch executed"}}');
  put(root, '.github/workflows/ci.yaml', 'name: test');
  put(root, 'README.md', 'Project documentation');
  put(root, 'src/check.py', 'def verify(x):\n    assert x != "DO_NOT_COPY_ASSERTION_OPERAND"\n');
  put(root, 'src/check_test.go', 'package check\nfunc TestDuplicateIsIgnored(t *testing.T) {}\n');
  put(root, 'spec/grove.spec/areas/queue.yaml', 'behaviors:\n  - id: every-job-finishes\n');
  put(root, 'openspec/specs/queue/spec.md', '### Requirement: A job finishes once\n');
  put(root, 'proofs/Queue.lean', 'theorem once : True := by trivial');
  put(root, 'vendor/copied_test.go', 'func TestVendor(t *testing.T) {}');
  put(root, 'dist/generated.js', 'assert(false);');
  put(root, '.env/private_test.py', 'def test_private(): pass');
  put(root, 'credentials.json', 'DO_NOT_COPY_CREDENTIAL_FILE');
  fs.symlinkSync(path.join(root, 'src'), path.join(root, 'linked-src'), 'dir');

  const result = discover(root);
  assert.deepEqual(Object.fromEntries(result.files.map((file) => [file.path, file.kind])), {
    '.github/workflows/ci.yaml': 'ci',
    'README.md': 'doc',
    'openspec/specs/queue/spec.md': 'spec',
    'package.json': 'manifest',
    'proofs/Queue.lean': 'formal',
    'spec/grove.spec/areas/queue.yaml': 'spec',
    'src/check.py': 'source',
    'src/check_test.go': 'test',
  });
  assert.deepEqual(result.languages, [
    { name: 'Go', files: 1 },
    { name: 'Lean', files: 1 },
    { name: 'Python', files: 1 },
  ]);
  assert.deepEqual(
    result.candidates.map(({ line, kind, evidence }) => [line, kind, evidence]),
    [
      [1, 'requirement', 'A job finishes once'],
      [2, 'requirement', 'every-job-finishes'],
      [1, 'formal', 'once'],
      [2, 'test', 'TestDuplicateIsIgnored'],
      [2, 'assertion', 'assert'],
    ],
  );
  assert.ok(result.candidates.every((item) => item.status === 'unconfirmed' && item.falsification));
  assert.doesNotMatch(JSON.stringify(result), /DO_NOT_COPY/);
  assert.equal(fs.existsSync(path.join(root, 'executed')), false);
  assert.deepEqual(discover(root), result);
});

test('discovery accepts empty non-Git projects and scopes to existing files or directories', (t) => {
  const root = fixture(t);
  assert.deepEqual(discover(root).files, []);
  assert.deepEqual(discover(root).candidates, []);
  assert.throws(() => discover(root, { changed: true }), /requires a Git worktree/);
  put(root, 'left/current.rs', 'assert!(record.is_valid());');
  put(root, 'left-over/other.rs', 'assert!(other.is_valid());');
  fs.symlinkSync(path.join(root, 'left'), path.join(root, 'linked'), 'dir');
  assert.deepEqual(
    discover(root, { area: 'left' }).files.map((file) => file.path),
    ['left/current.rs'],
  );
  assert.deepEqual(
    discover(root, { area: 'left/current.rs' }).files.map((file) => file.path),
    ['left/current.rs'],
  );
  assert.throws(() => discover(root, { area: '../' }), /within the eligible repository paths/);
  assert.throws(() => discover(root, { area: 'linked/current.rs' }), /eligible file or directory/);
  assert.throws(() => discover(root, { area: 'absent' }), /eligible file or directory/);
});

test('changed discovery includes working, staged and untracked paths, deletions and commits since base', (t) => {
  const root = fixture(t);
  git(root, 'init', '-q', '--template=');
  put(root, 'area/current.py', 'assert True\n');
  assert.deepEqual(
    discover(root, { changed: true }).files.map((file) => file.path),
    ['area/current.py'],
  );
  put(root, 'area/deleted.py', 'assert True\n');
  put(root, 'area/untouched.py', 'assert True\n');
  put(root, '.gitignore', 'ignored.py\n');
  put(root, '.gitattributes', '*.py filter=discover-fixture\n');
  git(root, 'add', '.');
  git(
    root,
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.org',
    'commit',
    '-qm',
    'Base',
    '--no-gpg-sign',
  );
  const base = git(root, 'rev-parse', 'HEAD');
  put(root, 'committed.py', 'assert True\n');
  git(root, 'add', 'committed.py');
  git(
    root,
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.org',
    'commit',
    '-qm',
    'Change',
    '--no-gpg-sign',
  );
  put(root, 'area/current.py', 'assert False\n');
  git(root, 'add', 'area/current.py');
  git(root, 'config', 'filter.discover-fixture.clean', 'touch filter-executed; cat');
  put(root, 'area/current.py', 'assert bool(1)\n');
  fs.unlinkSync(path.join(root, 'area/deleted.py'));
  put(root, 'area/untracked with spaces.py', 'assert True\n');
  put(root, 'area/ignored.py', 'assert False\n');
  fs.symlinkSync(path.join(root, 'area/current.py'), path.join(root, 'area/symlink.py'));

  assert.deepEqual(
    discover(root, { changed: true }).files.map((file) => file.path),
    ['area/current.py', 'area/untracked with spaces.py'],
  );
  const based = discover(root, { base });
  assert.deepEqual(
    based.files.map((file) => file.path),
    ['area/current.py', 'area/untracked with spaces.py', 'committed.py'],
  );
  assert.deepEqual(based.deleted, ['area/deleted.py']);
  assert.deepEqual(discover(root, { changed: true, area: 'area/deleted.py' }).deleted, [
    'area/deleted.py',
  ]);
  assert.throws(() => discover(root, { base: '--not-a-ref' }), /must resolve to a Git commit/);
  assert.equal(fs.existsSync(path.join(root, 'filter-executed')), false);
});

test('deep discovery raises the bounded evidence budget and reports partial scans', (t) => {
  const root = fixture(t);
  put(root, 'test_delayed.py', '# padding\n'.repeat(2100) + 'def test_delayed_check(): pass\n');
  const shallow = discover(root);
  assert.equal(shallow.truncated, true);
  assert.deepEqual(shallow.candidates, []);
  const deep = discover(root, { deep: true });
  assert.equal(deep.truncated, false);
  assert.deepEqual(
    deep.candidates.map((item) => [item.line, item.evidence]),
    [[2101, 'test_delayed_check']],
  );
});

test('long test names keep a lead without revealing token-like labels', (t) => {
  const root = fixture(t);
  put(root, 'retry_test.go', 'func TestRetryLimitStopsAfterThreeAttempts(t *testing.T) {}\n');
  assert.deepEqual(
    discover(root).candidates.map((c) => [c.kind, c.line, c.evidence]),
    [['test', 1, '[redacted test name]']],
  );
});

test('changed discovery declines filters with ambiguous override keys', (t) => {
  const root = fixture(t);
  git(root, 'init', '--quiet');
  git(root, 'config', 'filter.a=b.clean', 'touch filter-executed; cat');
  put(root, '.gitattributes', '*.py filter=a=b\n');
  put(root, 'check.py', 'print(1)');
  assert.throws(() => discover(root, { changed: true }), /could not enumerate/);
  assert.equal(fs.existsSync(path.join(root, 'filter-executed')), false);
});
