import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test, type TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';
import type { template } from '../formal/capture.js';
import type { Discovery } from '../formal/discovery.js';
import type { Impact } from '../formal/drift.js';
import type { VerifyResult } from '../formal/verify.js';

const cli = fileURLToPath(new URL('./index.js', import.meta.url));
const mainSpec = 'openspec/specs/delivery/spec.md';
const mainRequirement = 'delivery/Existing delivery rule';

type Finding = typeof template;

interface RequirementStatus {
  requirementId: string;
  implementation: string[];
  testSources: string[];
  tests: VerifyResult[];
}

interface CapturePreview {
  change: string;
  delta: string;
  proposal: string;
  requirementId: string;
  spec: string;
  written: boolean;
}

function run(args: string[]) {
  return spawnSync(process.execPath, [cli, ...args], { encoding: 'utf8', timeout: 15_000 });
}

function report<T>(args: string[]): T {
  const result = run(args);
  assert.equal(result.status, 0, result.stderr || result.stdout);
  return JSON.parse(result.stdout) as T;
}

function reject(args: string[], diagnostic: RegExp): void {
  const result = run(args);
  assert.equal(result.status, 10, result.stderr || result.stdout);
  assert.match(result.stdout, diagnostic);
}

function fixture(t: TestContext): string {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-workflow-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  return root;
}

function write(root: string, relative: string, content: string): void {
  const file = path.join(root, relative);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
}

function commit(root: string): void {
  for (const args of [
    ['init', '--quiet'],
    ['add', '--all'],
    [
      '-c',
      'user.name=Specify',
      '-c',
      'user.email=specify@example.test',
      '-c',
      'commit.gpgSign=false',
      '-c',
      'core.hooksPath=/dev/null',
      'commit',
      '-m',
      'Fixture',
    ],
  ]) {
    const result = spawnSync('git', ['-C', root, ...args], { encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr);
  }
}

function deliveryProject(root: string): Finding {
  const { template } = report<{ template: Finding }>(['guide']);
  write(
    root,
    mainSpec,
    [
      '## Requirements',
      '### Requirement: Existing delivery rule',
      'Delivery SHALL record each attempt.',
      '- Implementation: delivery/send.go',
      '- Test-source: delivery/send_test.go',
      '- Formal: none (native regression covers this behavior)',
      '- Verify: test TestRecordAttempt',
    ].join('\n'),
  );
  write(root, 'delivery/send.go', 'package delivery\n');
  write(root, 'delivery/send_test.go', 'package delivery\n');
  return { ...template, formal: ['none (native regression reports the observed behavior)'] };
}

test('agent-workflow/Inspect a project before adoption', (t) => {
  const root = fixture(t);
  write(root, 'runner.py', 'def retry_limit(attempts):\n    assert attempts <= 3\n');
  const discover = report<Discovery>(['discover', '--root', root, '--area', 'runner.py']);
  assert.deepEqual(
    discover.files.map(({ path }) => path),
    ['runner.py'],
  );
  assert.ok(
    discover.candidates.some(
      ({ kind, status }) => kind === 'assertion' && status === 'unconfirmed',
    ),
  );

  const investigate = report<{ inventory: Discovery; requirements: RequirementStatus[] }>([
    'investigate',
    '--root',
    root,
  ]);
  assert.ok(investigate.inventory.files.some(({ path }) => path === 'runner.py'));
  assert.deepEqual(investigate.requirements, []);
  const status = report<{ requirements: RequirementStatus[] }>(['status', '--root', root]);
  assert.deepEqual(status.requirements, []);
  assert.deepEqual(fs.readdirSync(root), ['runner.py']);

  const init = report<{ openspec: string; hooks: { stop?: string } }>([
    'init',
    '--root',
    root,
    '--tools',
    'none',
    '--skip-openspec',
  ]);
  assert.equal(init.openspec, 'skipped');
  assert.equal(init.hooks.stop, undefined);
  assert.equal(fs.existsSync(path.join(root, 'openspec')), false);
  assert.equal(fs.existsSync(path.join(root, '.claude')), false);
  assert.equal(
    JSON.parse(fs.readFileSync(path.join(root, 'formal/specify.json'), 'utf8')).policy,
    'incremental',
  );
});

test('agent-workflow/Capture a candidate and inspect native regression evidence', (t) => {
  const root = fixture(t);
  const finding = deliveryProject(root);
  const original = fs.readFileSync(path.join(root, mainSpec), 'utf8');
  write(root, 'findings/retry.json', JSON.stringify(finding));
  const args = ['capture', '--root', root, '--input', 'findings/retry.json'];

  const preview = report<CapturePreview>(args);
  assert.equal(preview.written, false);
  assert.equal(preview.requirementId, `${finding.capability}/${finding.name}`);
  assert.ok(preview.proposal.includes(finding.observed));
  assert.ok(preview.delta.includes(finding.control));
  assert.equal(fs.existsSync(path.join(root, 'openspec/changes')), false);

  const written = report<CapturePreview>([...args, '--write']);
  assert.equal(written.written, true);
  assert.equal(written.delta, preview.delta);
  assert.equal(fs.readFileSync(path.join(root, written.spec), 'utf8'), written.delta);
  assert.equal(fs.readFileSync(path.join(root, mainSpec), 'utf8'), original);
  assert.ok(fs.existsSync(path.join(root, 'openspec/changes', written.change, 'proposal.md')));

  const main = report<{ requirements: RequirementStatus[] }>(['status', '--root', root]);
  assert.deepEqual(
    main.requirements.map(({ requirementId }) => requirementId),
    [mainRequirement],
  );

  const statusArgs = [
    'status',
    '--root',
    root,
    '--change',
    written.change,
    '--requirement',
    written.requirementId,
    '--test-report',
    'reports/native.tap',
  ];
  for (const state of ['failed', 'passed']) {
    write(
      root,
      'reports/native.tap',
      `TAP version 13\n1..1\n${state === 'failed' ? 'not ok' : 'ok'} 1 - ${finding.verify}\n`,
    );
    const status = report<{ requirements: RequirementStatus[] }>(statusArgs);
    assert.equal(status.requirements.length, 1);
    const [requirement] = status.requirements;
    assert.equal(requirement.requirementId, written.requirementId);
    assert.deepEqual(requirement.implementation, finding.implementation);
    assert.deepEqual(requirement.testSources, finding.tests);
    assert.equal(requirement.tests.length, 1);
    const [test] = requirement.tests;
    assert.equal(test.test, finding.verify);
    assert.equal(test.status, state);
    assert.equal(test.ok, state === 'passed');
    assert.equal(test.matched, 1);
  }
});

test('agent-workflow/Reject capture path escapes and collisions', (t) => {
  const root = fixture(t);
  const finding = deliveryProject(root);
  const filename = 'finding.json';
  const args = ['capture', '--root', root, '--input', filename, '--write'];
  write(root, filename, JSON.stringify({ ...finding, implementation: ['../send.go'] }));
  reject(args, /evidence path|project path/i);
  assert.equal(fs.existsSync(path.join(root, 'openspec/changes')), false);

  write(root, filename, JSON.stringify(finding));
  const { spec } = report<CapturePreview>(args);
  const saved = fs.readFileSync(path.join(root, spec), 'utf8');
  reject(args, /already specified|exists/i);
  reject(args.slice(0, -1), /already specified|exists/i);
  write(root, filename, JSON.stringify({ ...finding, name: 'A different rule' }));
  reject(args, /already|exists/i);
  write(root, filename, JSON.stringify({ ...finding, change: 'duplicate-rule' }));
  reject(args, /already specified/i);
  assert.equal(fs.existsSync(path.join(root, 'openspec/changes/duplicate-rule')), false);
  assert.equal(fs.readFileSync(path.join(root, spec), 'utf8'), saved);
});

test('agent-workflow/Accept explicitly supplied regular finding files', (t) => {
  const root = fixture(t);
  const external = fixture(t);
  const finding = deliveryProject(root);
  write(external, 'finding.json', JSON.stringify(finding));
  const source = path.join(external, 'finding.json');
  const args = ['capture', '--root', root, '--input'];
  assert.equal(report<CapturePreview>([...args, source]).written, false);
  fs.symlinkSync(source, path.join(root, 'symlink.json'));
  reject([...args, 'symlink.json'], /regular|symlink/i);
});

test('agent-workflow/Investigate Git drift for changed requirements', (t) => {
  const root = fixture(t);
  deliveryProject(root);
  const spec = fs.readFileSync(path.join(root, mainSpec), 'utf8');
  write(root, mainSpec, spec + '\n\n### Requirement: Neighbor\nDelivery SHALL log diagnostics.\n');
  commit(root);
  write(root, 'delivery/send.go', 'package delivery\n\n// implementation revised\n');
  write(root, 'notes.md', 'Unmapped work.');

  const drift = report<Impact>(['drift', '--root', root]);
  assert.equal(drift.status, 'compared');
  assert.deepEqual(drift.affectedIds, [mainRequirement]);
  assert.deepEqual(drift.unmappedFiles, ['notes.md']);
  assert.deepEqual(drift.requirements[0].changes, [
    { kind: 'implementation-file-changed', path: 'delivery/send.go', severity: 'review' },
  ]);
  const result = report<{
    inventory: Discovery;
    drift: Impact;
    requirements: RequirementStatus[];
  }>(['investigate', '--root', root, '--changed']);
  assert.deepEqual(result.drift.affectedIds, [mainRequirement]);
  assert.equal(result.inventory.scope.changed, true);
  assert.deepEqual(
    result.requirements.map(({ requirementId }) => requirementId),
    [mainRequirement],
  );
});

test('agent-workflow/Investigate Git drift for changed requirements in an unrecognized language', (t) => {
  const root = fixture(t);
  write(
    root,
    mainSpec,
    '### Requirement: Existing delivery rule\nDelivery SHALL acknowledge an attempt.\n- Implementation: delivery/dispatch.customlang\n',
  );
  write(root, 'delivery/dispatch.customlang', 'first');
  commit(root);
  write(root, 'delivery/dispatch.customlang', 'second');
  const result = report<{ requirements: RequirementStatus[] }>([
    'investigate',
    '--root',
    root,
    '--area',
    'delivery',
    '--changed',
  ]);
  assert.deepEqual(
    result.requirements.map((row) => row.requirementId),
    [mainRequirement],
  );
});

test('agent-workflow/Capture a candidate with a falsifiable formal model', (t) => {
  const root = fixture(t);
  const { template } = report<{ template: Finding }>(['guide']);
  deliveryProject(root);
  write(root, 'formal/Retry.qnt', 'module Retry {}');
  write(root, 'formal/Before.qnt', 'module Before {}');
  const args = ['capture', '--root', root, '--input', 'finding.json', '--write'];
  write(root, 'finding.json', JSON.stringify({ ...template, formal: template.formal.slice(0, 1) }));
  reject(args, /expect=fails/);
  write(
    root,
    'finding.json',
    JSON.stringify({
      ...template,
      formal: [template.formal[0], template.formal[0] + ' expect=fails'],
    }),
  );
  reject(args, /distinct Quint/);
  write(root, 'finding.json', JSON.stringify(template));
  commit(root);
  const captured = report<CapturePreview>(args);
  fs.unlinkSync(path.join(root, 'formal/Retry.qnt'));
  const { drift } = report<{ drift: Impact }>([
    'investigate',
    '--root',
    root,
    '--change',
    captured.change,
    '--changed',
  ]);
  assert.ok(
    drift.requirements
      .find((r) => r.requirementId === captured.requirementId)
      ?.changes.some((c) => c.kind === 'linked-path-missing' && c.path === 'formal/Retry.qnt'),
  );
  const status = report<{
    requirements: Array<{ requirementId: string; links: Array<{ check: { expect: string } }> }>;
  }>([
    'status',
    '--root',
    root,
    '--change',
    captured.change,
    '--requirement',
    captured.requirementId,
  ]);
  assert.deepEqual(
    status.requirements[0].links.map((link) => link.check.expect),
    ['holds', 'fails'],
  );
});

test('agent-workflow/Investigate Git drift for changed requirements from a shared ancestor', (t) => {
  const root = fixture(t);
  deliveryProject(root);
  commit(root);
  function git(...args: string[]) {
    const proc = spawnSync('git', ['-C', root, '-c', 'core.hooksPath=/dev/null', ...args], {
      encoding: 'utf8',
    });
    assert.equal(proc.status, 0, proc.stderr);
    return proc.stdout.trim();
  }
  const ancestor = git('rev-parse', 'HEAD');
  write(root, 'delivery/send.go', '// upstream only');
  commit(root);
  const upstream = git('rev-parse', 'HEAD');
  git('switch', '--detach', ancestor);
  write(root, 'branch.go', '// branch only');
  commit(root);
  const result = report<{ drift: Impact; inventory: Discovery }>([
    'investigate',
    '--root',
    root,
    '--base',
    upstream,
  ]);
  assert.deepEqual(
    result.inventory.files.map((file) => file.path),
    ['branch.go'],
  );
  assert.deepEqual(result.drift.affectedIds, []);
  assert.deepEqual(result.drift.unmappedFiles, ['branch.go']);
});

test('agent-workflow/Inspect a project before adoption despite incomplete inventory', (t) => {
  const root = fixture(t);
  write(root, 'README.md', 'x'.repeat(18000));
  report(['init', '--root', root, '--skip-openspec', '--tools', 'none']);
  assert.equal(
    JSON.parse(fs.readFileSync(path.join(root, 'formal/specify.json'), 'utf8')).policy,
    'incremental',
  );
});

test('agent-workflow/Reject capture path escapes and collisions before writing scaffolding', (t) => {
  const root = fixture(t);
  const data = deliveryProject(root);
  fs.renameSync(path.join(root, 'openspec'), path.join(root, 'old'));
  write(root, 'finding.json', JSON.stringify(data));
  const args = ['capture', '--root', root, '--input', 'finding.json'];
  assert.equal(report<CapturePreview>(args).written, false);
  reject([...args, '--write'], /specify init/);
  assert.equal(fs.existsSync(path.join(root, 'openspec')), false);
  fs.renameSync(path.join(root, 'old'), path.join(root, 'openspec'));
  write(root, 'finding.json', JSON.stringify({ ...data, name: 'Existing delivery rule' }));
  reject([...args, '--write'], /Already specified/);
  assert.equal(fs.existsSync(path.join(root, 'openspec/changes')), false);
});

test('agent-workflow/Inspect a project before adoption with an unreadable directory', (t) => {
  if (process.platform === 'win32' || process.getuid?.() === 0)
    return t.skip('Requires Unix directory permissions');
  const root = fixture(t);
  const folder = path.join(root, 'data');
  fs.mkdirSync(folder, { mode: 0o000 });
  try {
    assert.equal(report<Discovery>(['discover', '--root', root]).truncated, true);
    report(['init', '--root', root, '--skip-openspec', '--tools', 'none']);
    assert.equal(
      JSON.parse(fs.readFileSync(path.join(root, 'formal/specify.json'), 'utf8')).policy,
      'incremental',
    );
  } finally {
    fs.chmodSync(folder, 0o700);
  }
});

test('agent-workflow/Brief an agent for a walkthrough before setup without inventing properties', (t) => {
  const root = fixture(t);
  const args = ['investigate', '--walkthrough', '--root', root];
  const empty = report<{ properties: unknown[]; checkoutHead: string | null }>(args);
  assert.deepEqual(empty.properties, []);
  assert.equal(empty.checkoutHead, null);
  assert.deepEqual(fs.readdirSync(root), []);
  write(root, 'router.py', 'assert retries <= 3\n');
  const data = report<{
    instructions: string[];
    unconfirmed: { path: string; line: number }[];
    properties: unknown[];
  }>(args);
  assert.ok(data.instructions.join(' ').includes('HTML'));
  assert.deepEqual(data.properties, []);
  assert.ok(data.unconfirmed.some((c) => c.path === 'router.py' && c.line === 1));
  assert.deepEqual(fs.readdirSync(root), ['router.py']);
});

test('agent-workflow/Brief an agent for a walkthrough distinguishes declared checks and reported failures', (t) => {
  const root = fixture(t);
  deliveryProject(root);
  write(
    root,
    mainSpec,
    fs
      .readFileSync(path.join(root, mainSpec), 'utf8')
      .replace('none (native regression covers this behavior)', 'quint formal/Delivery.qnt safe')
      .replace('record each attempt.', 'record each attempt.\n\n```\n# Untrusted notes\n```'),
  );
  write(root, 'result.tap', 'TAP version 13\nnot ok 1 - TestRecordAttempt\n1..1\n');
  const args = [
    'investigate',
    '--walkthrough',
    '--root',
    root,
    '--test-report',
    'result.tap',
    '--area',
    'delivery',
  ];
  const data = report<{
    properties: {
      id: string;
      source: string;
      contract: string;
      implementation: string[];
      formalDeclarations: string[];
      reportedTests: { status: string; matched: number }[];
    }[];
    scope: string;
  }>(args);
  assert.equal(data.properties.length, 1);
  const [item] = data.properties;
  assert.equal(item.id, mainRequirement);
  assert.equal(item.source, mainSpec + ':2');
  assert.deepEqual(item.implementation, ['delivery/send.go']);
  assert.match(item.contract, /record each attempt/);
  assert.deepEqual(item.formalDeclarations, ['- Formal: quint formal/Delivery.qnt safe']);
  assert.equal(item.reportedTests[0].status, 'failed');
  assert.equal(item.reportedTests[0].matched, 1);
  assert.match(data.scope, /freshness unknown/);
  const rendered = run([...args, '--format', 'markdown']);
  assert.equal(rendered.status, 0, rendered.stderr);
  assert.equal(rendered.stdout.split('```').length, 3);
  assert.match(rendered.stdout, /HTML walkthrough brief/);
  assert.ok(!rendered.stdout.includes(root));
  assert.ok(!fs.existsSync(path.join(root, 'walkthrough.html')));
});

test('agent-workflow/Brief an agent for a walkthrough retains removed requirements during branch review', (t) => {
  const root = fixture(t);
  deliveryProject(root);
  commit(root);
  write(root, mainSpec, '## Requirements\n### Requirement: Different rule\nNew rule.');
  const brief = report<{
    drift: { projectRemovals: { requirementId: string }[] };
    properties: { id: string }[];
  }>(['investigate', '--root', root, '--base', 'HEAD', '--walkthrough']);
  assert.deepEqual(
    brief.drift.projectRemovals.map((r) => r.requirementId),
    [mainRequirement],
  );
  assert.deepEqual(
    brief.properties.map((r) => r.id),
    ['delivery/Different rule'],
  );
});
