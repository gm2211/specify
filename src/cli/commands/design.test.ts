import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test, { type TestContext } from 'node:test';
import { fileURLToPath } from 'node:url';
import { listActiveChanges, scanOpenSpec } from '../../formal/openspec.js';

const cli = fileURLToPath(new URL('../index.js', import.meta.url));
const rule = `### Requirement: Mention during snooze

A direct mention SHALL wake a snoozed thread.

#### Scenario: Mention in a reply

- **GIVEN** a snoozed thread
- **WHEN** a teammate mentions me
- **THEN** the thread returns to my inbox`;
const revised =
  rule.replace('A direct mention', 'Only a teammate mention') +
  `

#### Scenario: Outside sender

- **WHEN** a guest mentions me
- **THEN** the thread stays snoozed`;
function project(t: TestContext) {
  const root = fs.mkdtempSync(path.join(tmpdir(), 'design-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const run = (args: string[], input = '', error?: RegExp) => {
    const result = spawnSync(
      process.execPath,
      [cli, 'design', '--area', 'inbox', '--change', 'wake', ...args],
      { cwd: root, input, encoding: 'utf8', timeout: 10000 },
    );
    if (error) {
      assert.notEqual(result.status, 0);
      assert.match(result.stderr, error);
      return;
    }
    assert.equal(result.status, 0, result.stderr);
    return args.includes('text') ? result.stdout : JSON.parse(result.stdout);
  };
  const main = path.join(root, 'openspec/specs/inbox/spec.md');
  const delta = path.join(root, 'openspec/changes/wake/specs/inbox/spec.md');
  return { root, run, main, delta };
}
test('feature-design/Design iterations preserve history and evidence through acceptance', (t) => {
  const { root, run, main, delta } = project(t);
  fs.mkdirSync(path.dirname(main), { recursive: true });
  const original =
    '## Requirements\n' +
    rule.replace('direct mention', 'reply') +
    '\n\n- Verify: test inbox integration\n- Formal: lean formal/Wake.lean Wake.valid\n- Implementation: inbox.go\n- Test-source: inbox_test.go\n- Dependency: go.mod\n- Evidence: mutate plan.json report.json\n\n### Requirement: Unrelated\nKeep this.';
  fs.writeFileSync(main, original);
  const first = run(['--save'], '## Open questions\nWho counts?\n' + rule);
  assert.equal(first.stage, 'exploring');
  assert.deepEqual(listActiveChanges(root), []);
  const proposal = run(['--save', '--propose'], '## Intent\nReduce noise\n' + revised);
  assert.match(proposal.previous[0].previous, /direct mention/);
  assert.equal(proposal.behaviors[0].examples.length, 2);
  assert.equal(run([]).revision, proposal.revision);
  assert.doesNotMatch(run(['--format', 'text']), /Verify:|Formal:/);
  assert.deepEqual(listActiveChanges(root), []);
  const args = ['--accept', proposal.revision, '--decision', 'Teammates only.'];
  const accepted = run([...args, '--history', '--details']);
  assert.equal(accepted.stage, 'accepted');
  assert.equal(accepted.iterations.length, 2);
  assert.equal(accepted.evidence.length, 6);
  assert.equal(run([]).decision, 'Teammates only.');
  assert.equal(fs.readFileSync(main, 'utf8'), original);
  assert.match(fs.readFileSync(delta, 'utf8'), /^## MODIFIED Requirements/);
  const effective = scanOpenSpec(root, 'wake');
  assert.deepEqual(
    effective.requirements.find((r) => r.requirementId === 'inbox/Mention during snooze')?.bindings,
    scanOpenSpec(root).requirements[0].bindings,
  );
  assert.equal(effective.verifies.length, 1);
  assert.equal(effective.references[0].check?.tool, 'lean');
  assert.ok(effective.requirementIds.includes('inbox/Unrelated'));
  run(args, '', /already has a delta/);
  fs.appendFileSync(delta, '\n- Verify: test other\n');
  assert.equal(run([]).stage, 'accepted');
  fs.writeFileSync(delta, fs.readFileSync(delta, 'utf8').replace('teammate', 'guest'));
  assert.equal(run([]).stage, 'active');
});
test('feature-design/Acceptance guards reject unresolved or stale proposals', (t) => {
  const { run, main, delta } = project(t);
  run(['--save', '--propose'], '## Open questions\nWho?\n' + rule, /Resolve open questions/);
  run(['--save', '--propose'], rule + '\n' + rule, /Duplicate/);
  run(['--save', '--propose'], rule + '\n- Formal: none (skip)', /Keep Formal/);
  const first = run(['--save', '--propose'], rule);
  const next = run(['--save', '--propose'], revised);
  const accept = (revision: string) =>
    run(['--accept', revision, '--decision', 'Yes'], '', /Review and propose/);
  accept(first.revision);
  fs.mkdirSync(path.dirname(main), { recursive: true });
  fs.writeFileSync(main, rule);
  assert.equal(run([]).stale, true);
  accept(next.revision);
  assert.equal(fs.existsSync(delta), false);
  const fresh = run(['--propose']);
  assert.equal(run(['--accept', fresh.revision, '--decision', 'Yes']).stage, 'accepted');
});
test('design supports first capability and blocks overlapping active changes', (t) => {
  const { root, run, delta } = project(t);
  const p = run(['--save', '--propose'], rule);
  const other = delta.replace('/wake/', '/other/');
  fs.mkdirSync(path.dirname(other), { recursive: true });
  fs.writeFileSync(other, '## ADDED Requirements\n' + rule);
  const args = ['--accept', p.revision, '--decision', 'Reviewed in #22'];
  run(args, '', /Overlapping/);
  fs.writeFileSync(
    other,
    '## RENAMED Requirements\n- FROM: ### Requirement: Mention during snooze\n- TO: ### Requirement: New name',
  );
  run(args, '', /Overlapping/);
  for (const heading of ['## RENAMED Requirements\n- FROM: ', '## REMOVED Requirements\n- ']) {
    fs.writeFileSync(other, heading + '`### Requirement: Mention during snooze`');
    run(args, '', /Overlapping/);
  }
  fs.unlinkSync(other);
  run(args);
  assert.equal(scanOpenSpec(root, 'wake').requirementIds[0], 'inbox/Mention during snooze');
  assert.match(fs.readFileSync(delta, 'utf8'), /^## ADDED Requirements/);
});
test('design rejects symlink writes', (t) => {
  const { root, run } = project(t);
  fs.symlinkSync(tmpdir(), path.join(root, 'openspec'), 'dir');
  run(['--save'], rule, /Symlink/);
});

test('design preserves terminal hashes and changes to literal whitespace', (t) => {
  const { main, run, delta } = project(t);
  fs.mkdirSync(path.dirname(main), { recursive: true });
  const source = rule.replace('Mention during snooze', 'C#').replace('a snoozed thread', '`a b`');
  fs.writeFileSync(main, '## Requirements\n' + source);
  run(['--save', '--propose'], source + '\n###Requirement: Hidden\nOops', /Use only/);
  const p = run(['--save', '--propose'], source.replace('a b', 'a  b'));
  run(['--accept', p.revision, '--decision', 'Two spaces']);
  assert.match(
    fs.readFileSync(delta, 'utf8'),
    /^## MODIFIED Requirements\n\n### Requirement: C#\n\n.*`a {2}b`/,
  );
});

test('published proposals can be reviewed again without overwriting evidence', (t) => {
  const { run, main, delta } = project(t);
  const p = run(['--save', '--propose'], rule);
  run(['--accept', p.revision, '--decision', 'Approved']);
  fs.appendFileSync(delta, '\n- Verify: test inbox\n');
  const content = fs.readFileSync(delta, 'utf8');
  fs.mkdirSync(path.dirname(main), { recursive: true });
  fs.writeFileSync(main, '## Requirements\n### Requirement: Other\nKeep this.');
  const stale = run([]);
  assert.equal(stale.stale, true);
  assert.equal(stale.previousDecision, 'Approved');
  assert.notEqual(stale.revision, p.revision);
  const refreshed = run(['--accept', stale.revision, '--decision', 'Reviewed together']);
  assert.equal(refreshed.stage, 'accepted');
  assert.equal(refreshed.decision, 'Reviewed together');
  assert.equal(fs.readFileSync(delta, 'utf8'), content);
});

test('design preserves original code blocks and diagnoses abandoned locks', (t) => {
  const { run, root, main } = project(t);
  fs.mkdirSync(path.dirname(main), { recursive: true });
  const block = '\n\n```sh\n# run it\n# TODO: rotate\ncat src/todo.ts\n```';
  fs.writeFileSync(main, rule + block);
  const lock = path.join(root, 'openspec', '.specify-design.lock');
  fs.writeFileSync(lock, '');
  run(['--save'], rule, /Check PID/);
  fs.unlinkSync(lock);
  run(['--save', '--propose'], revised, /Preserve existing code/);
  assert.equal(run(['--save', '--propose'], revised + block).stage, 'proposed');
});
