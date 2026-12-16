import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import { evidencePaths, impact } from './drift.js';

const SPEC = 'openspec/specs/counter/spec.md';
const TITLE = 'counter/Counter remains safe';
const MODEL = 'formal/Counter.qnt';
const REQUIREMENT = [
  '### Requirement: Counter remains safe',
  'The counter SHALL stay nonnegative.',
  '#### Scenario: Increment',
  '- **WHEN** incrementing',
  '- **THEN** the counter SHALL increase',
  '- Formal: quint formal/Counter.qnt safe backend=apalache max-steps=10',
  '- Formal: lean formal/Proof.lean Counter.safe challenge=formal/Challenge.lean witness=Counter.basic',
  '- Formal: verus src/lib.rs mutation=formal/mutation.json',
  '- Formal: ael .ael',
  '- Verify: test "increment replay"',
  '- Implementation: src/counter.ts',
  '- Test-source: tests/counter.test.ts',
].join('\n');

function fixture(t: TestContext): string {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-impact-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  return root;
}

test('reads canonical test source links and compatible test file links', () => {
  assert.deepEqual(
    evidencePaths(
      [
        '- Test-source: tests/replay.test.ts',
        '- Test-file: tests/other.test.ts',
        '- Implementation: `src/runner.ts`',
        '- Implementation: ../../elsewhere.ts',
        '```md',
        '- Test-source: not-a-link.test.ts',
        '```',
      ].join('\n'),
    ),
    { implementation: ['src/runner.ts'], tests: ['tests/other.test.ts', 'tests/replay.test.ts'] },
  );
});

function git(root: string, ...args: string[]): string {
  return execFileSync('git', ['-C', root, ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  }).trim();
}

function write(root: string, file: string, contents: string): void {
  const full = path.join(root, file);
  fs.mkdirSync(path.dirname(full), { recursive: true });
  fs.writeFileSync(full, contents);
}

function commit(root: string): void {
  git(root, 'add', '--all');
  git(
    root,
    '-c',
    'user.email=specify@example.test',
    '-c',
    'user.name=Specify',
    '-c',
    'commit.gpgSign=false',
    '-c',
    'core.hooksPath=/dev/null',
    'commit',
    '-m',
    'Fixture',
  );
}

function project(t: TestContext): string {
  const root = fixture(t);
  git(root, 'init', '--quiet');
  write(root, SPEC, REQUIREMENT);
  for (const file of [
    MODEL,
    'formal/Proof.lean',
    'formal/Challenge.lean',
    'formal/mutation.json',
    'src/lib.rs',
    'src/counter.ts',
    'tests/counter.test.ts',
    '.ael/rules.yml',
  ])
    write(root, file, 'original');
  commit(root);
  return root;
}

test('reports requirement, scenario, bound and selector edits without tainting an adjacent requirement', (t) => {
  const root = project(t);
  const unchanged = '\n\n### Requirement: Neighbor\nThe neighbor SHALL remain stable.\n';
  write(root, SPEC, REQUIREMENT + unchanged);
  commit(root);
  write(
    root,
    SPEC,
    REQUIREMENT.replace('stay nonnegative', 'stay positive')
      .replace('Scenario: Increment', 'Scenario: Increment from zero')
      .replace('max-steps=10', 'max-steps=20')
      .replace('increment replay', 'increment replay v2')
      .replace('src/counter.ts', 'src/replacement.ts') + unchanged,
  );
  write(root, 'src/replacement.ts', 'implementation');
  const result = impact(root);
  assert.equal(result.status, 'compared');
  assert.deepEqual(result.affectedIds, [TITLE]);
  assert.deepEqual(result.requirements[0].changes, [
    { kind: 'requirement-text-changed', path: SPEC, severity: 'review' },
    { kind: 'formal-changed', path: SPEC, severity: 'review' },
    { kind: 'verify-changed', path: SPEC, severity: 'review' },
    { kind: 'implementation-link-changed', path: SPEC, severity: 'review' },
    { kind: 'implementation-file-changed', path: 'src/replacement.ts', severity: 'review' },
  ]);
});

test('uses whole evidence files, classifies missing paths, and lists unrelated paths', (t) => {
  const root = project(t);
  for (const file of [
    MODEL,
    'formal/Proof.lean',
    'formal/Challenge.lean',
    'formal/mutation.json',
    'src/counter.ts',
  ])
    write(root, file, 'new helper text');
  write(root, '.ael/other.yml', 'new architecture rule');
  fs.unlinkSync(path.join(root, 'tests/counter.test.ts'));
  write(root, 'unmapped\tfile.txt', 'unrelated');
  const result = impact(root);
  const signals = result.requirements[0].changes;
  assert.deepEqual(
    new Set(signals.filter(({ kind }) => kind === 'formal-file-changed').map(({ path }) => path)),
    new Set([
      MODEL,
      'formal/Proof.lean',
      'formal/Challenge.lean',
      'formal/mutation.json',
      '.ael/other.yml',
    ]),
  );
  assert.ok(
    signals.some(
      ({ kind, path }) => kind === 'implementation-file-changed' && path === 'src/counter.ts',
    ),
  );
  assert.ok(
    signals.some(
      ({ kind, path }) => kind === 'test-file-changed' && path === 'tests/counter.test.ts',
    ),
  );
  assert.deepEqual(
    signals.filter(({ severity }) => severity === 'mismatch'),
    [{ kind: 'linked-path-missing', path: 'tests/counter.test.ts', severity: 'mismatch' }],
  );
  assert.deepEqual(result.unmappedFiles, ['unmapped\tfile.txt']);
});

test('reports removed requirements and new untracked specs from a nested Git root', (t) => {
  const repo = fixture(t);
  git(repo, 'init', '--quiet');
  const root = path.join(repo, 'nested');
  write(root, SPEC, '### Requirement: Old\nThe counter SHALL stay safe.\n');
  commit(repo);
  fs.unlinkSync(path.join(root, SPEC));
  const newSpec = 'openspec/specs/checker/spec.md';
  write(root, newSpec, '### Requirement: New\nThe checker SHALL report a result.\n');
  write(repo, 'outside.md', 'unrelated');
  assert.deepEqual(impact(root), {
    status: 'compared',
    base: 'HEAD',
    affectedIds: ['checker/New', 'counter/Old'],
    requirements: [
      {
        requirementId: 'checker/New',
        changes: [{ kind: 'requirement-added', severity: 'review', path: newSpec }],
      },
      {
        requirementId: 'counter/Old',
        changes: [{ kind: 'requirement-removed', severity: 'review', path: SPEC }],
      },
    ],
    unmappedFiles: [],
  });
});

test('compares the final working tree with the chosen base and rejects invalid references', (t) => {
  const root = project(t);
  const base = git(root, 'rev-parse', 'HEAD');
  write(root, MODEL, 'changed at HEAD');
  commit(root);
  write(root, MODEL, 'original');
  assert.deepEqual(impact(root).affectedIds, [TITLE]);
  assert.deepEqual(impact(root, base).affectedIds, []);
  assert.throws(() => impact(root, 'missing-base'), /Invalid Git base ref/);
  assert.throws(() => impact(root, '--help'), /Invalid Git base ref/);
});

test('returns unknown when Git or OpenSpec evidence is unavailable', (t) => {
  const root = fixture(t);
  assert.equal(impact(root).status, 'unknown');
  git(root, 'init', '--quiet');
  assert.equal(impact(root).status, 'unknown');
  write(root, 'unrelated.md', 'tracked');
  commit(root);
  assert.equal(impact(root).status, 'unknown');
});

test('ignores fenced directives and flags invalid, symlinked, and escaping paths', (t) => {
  const root = project(t);
  const outside = fixture(t);
  write(outside, 'test.ts', 'outside');
  fs.symlinkSync(path.join(outside, 'test.ts'), path.join(root, 'tests/external.ts'));
  write(
    root,
    SPEC,
    [
      REQUIREMENT,
      '```md',
      '- Implementation: does-not-exist',
      '```',
      '- Test-file: tests/external.ts',
      '- Implementation: ../external.ts',
      '- Formal: lean /outside.lean External.thm',
      '- Formal: invalid',
      '- Verify: invalid',
    ].join('\n'),
  );
  assert.deepEqual(
    impact(root).requirements[0].changes.filter(({ severity }) => severity === 'mismatch'),
    [
      { kind: 'formal-invalid', path: SPEC, severity: 'mismatch' },
      { kind: 'verify-invalid', path: SPEC, severity: 'mismatch' },
      { kind: 'linked-path-invalid', path: SPEC, severity: 'mismatch' },
      { kind: 'linked-path-invalid', path: 'tests/external.ts', severity: 'mismatch' },
    ],
  );
});

test('tracks evidence links, plans, reports and dependencies through edits and removals', (t) => {
  const root = project(t);
  const links = ['- Dependency: assertions.csv', '- Evidence: conform rules.json events.jsonl'];
  const spec = (lines: string[]) => write(root, SPEC, [REQUIREMENT, ...lines].join('\n'));
  spec([...links, links[0]]);
  const files = ['assertions.csv', 'rules.json', 'events.jsonl'];
  for (const file of files) write(root, file, 'original');
  commit(root);
  spec(links);
  assert.deepEqual(impact(root).affectedIds, [], 'duplicate links have no effect');
  for (const file of files) write(root, file, 'modified');
  const changes = () =>
    impact(root).requirements.find((r) => r.requirementId === TITLE)?.changes ?? [];
  assert.deepEqual(
    changes()
      .map((c) => c.path)
      .sort(),
    files.sort(),
  );
  for (const file of files) write(root, file, 'original');
  for (const link of links) {
    spec([link]);
    assert.ok(changes().some((c) => c.kind === 'evidence-link-changed'));
    spec([link + ' extra']);
    assert.ok(changes().some((c) => c.kind === 'evidence-invalid' && c.severity === 'mismatch'));
  }
});
