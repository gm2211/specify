import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { writeLock } from '../formal/gate.js';
import { template } from '../formal/capture.js';
import { BACKENDS, COMMANDS } from './commands-manifest.js';
import { checkExample, checkRegistry, checkSkill } from './guidance-docs.js';
import { WORKFLOWS } from './guidance.js';

const cli = fileURLToPath(new URL('./index.js', import.meta.url));

function run(cwd: string, example: string, status = 0) {
  const args = example.split(' ').slice(1);
  const result = spawnSync(process.execPath, [cli, ...args], {
    cwd,
    env: { ...process.env, PATH: cwd + delimiter + process.env.PATH },
    encoding: 'utf8',
    timeout: 15_000,
  });
  assert.equal(result.status, status, example + '\n' + result.stderr + result.stdout);
  return JSON.parse(result.stdout);
}

function fixture(root: string, command: string) {
  mkdirSync(join(root, 'openspec/specs/queue'), { recursive: true });
  mkdirSync(join(root, 'src'));
  writeFileSync(join(root, 'src/queue.py'), 'def deliver(message): pass\n');
  let links = '- Formal: none (I/O)\n- Verify: test duplicate delivery';
  if (command === 'formal check') {
    // A missing source must be reported, even on a machine without Lean installed.
    links = BACKENDS.lean.examples[0] + '\n' + BACKENDS.quint.examples[0];
  }
  if (command === 'trace export') {
    links = BACKENDS.quint.examples[0];
    writeFileSync(
      join(root, 'quint'),
      '#!' +
        process.execPath +
        '\n' +
        "const path = process.argv[process.argv.indexOf('--out-itf') + 1];\n" +
        "require('node:fs').writeFileSync(path.replace('{seq}', '1'), '{}');\n",
      { mode: 0o700 },
    );
  }
  writeFileSync(
    join(root, 'openspec/specs/queue/spec.md'),
    '## Requirements\n\n### Requirement: Delivery\nThe queue SHALL suppress duplicates.\n- Implementation: src/queue.py\n' +
      links +
      '\n',
  );
  if (command === 'gate' || command === 'verify') {
    writeLock(root);
    writeFileSync(
      join(root, 'formal/specify.json'),
      JSON.stringify({ policy: 'strict', testReports: ['queue.tap'] }),
    );
    writeFileSync(join(root, 'queue.tap'), 'TAP version 13\nok 1 - duplicate delivery\n1..1\n');
  }
  if (command === 'doctor' || command === 'upgrade') {
    run(root, 'specify init');
  }
  if (command === 'capture') {
    writeFileSync(join(root, 'src/test_queue.py'), 'def test_duplicate(): pass\n');
    writeFileSync(
      join(root, 'finding.json'),
      JSON.stringify({
        ...run(root, 'specify guide --format json --fields template'),
        implementation: ['src/queue.py'],
        tests: ['src/test_queue.py'],
        formal: ['none (covered by native regression)'],
      }),
    );
  }
}

test('the guide rejects stale options, commands and topics', () => {
  checkRegistry();
  assert.throws(() => checkExample('specify gate --removed'), /Unknown option/);
  assert.throws(() => checkExample('specify gate --skip-openspec'), /Unknown option/);
  assert.throws(() => checkExample('specify old'), /Unknown or incorrect command/);
  assert.throws(() => checkExample('specify guide old'), /Unknown guide topic/);
  assert.throws(() => checkSkill('Run `upgrade --removed`'), /Unknown option/);
  assert.throws(() => checkSkill('Run `guide`'), /Missing skill instruction/);
});

test('guide topics work without a project and reject misspellings', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'specify-guide-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const overview = run(root, 'specify guide --root .');
  assert.equal(overview.topic, 'general');
  assert.equal(overview.project.maturity, 'empty');
  assert.deepEqual(overview.template, template);
  for (const { topic } of WORKFLOWS) {
    const output = run(root, 'specify guide ' + topic);
    assert.equal(output.topic, topic);
    assert.ok(output.steps.length);
    if (topic === 'verify') {
      assert.deepEqual(output.backends, BACKENDS);
    }
  }
  assert.match(run(root, 'specify guide old', 10).message, /Unknown guide topic/);
  assert.equal(existsSync(join(root, 'formal')), false);
});

for (const { name, examples } of COMMANDS) {
  test('documented CLI example works — ' + name, (t) => {
    const root = mkdtempSync(join(tmpdir(), 'specify-example-'));
    t.after(() => rmSync(root, { recursive: true, force: true }));
    fixture(root, name);
    const report = run(root, examples[0], name === 'formal check' ? 1 : 0);
    switch (name) {
      case 'init':
        assert.ok(existsSync(join(root, 'formal/specify.json')));
        break;
      case 'audit':
        assert.equal(report.mode, 'advisory');
        break;
      case 'formal check':
        assert.equal(report.results.length, 1);
        assert.equal(report.results[0].check.tool, 'lean');
        assert.match(report.results[0].outcome.message, /source file not found/);
        break;
      case 'gate':
      case 'verify':
        assert.equal(report.valid, true);
        assert.equal(report.verify[0].ok, true);
        break;
      case 'trace export':
        assert.deepEqual(report.models[0].traces, ['formal/traces/Queue/trace-1.itf.json']);
        break;
      case 'lock':
        assert.equal(report.requirements, 1);
        assert.ok(existsSync(join(root, 'formal/specify.lock')));
        break;
      case 'baseline':
        assert.ok(existsSync(join(root, 'formal/specify.baseline.json')));
        break;
      case 'guide':
        assert.equal(report.topic, 'discover');
        break;
      case 'capabilities':
        assert.deepEqual(report, run(root, 'specify'));
        assert.deepEqual(report.commands, COMMANDS);
        assert.deepEqual(report.backends, BACKENDS);
        break;
      case 'doctor':
      case 'upgrade':
        assert.equal(report.ok, true);
        assert.equal(report.applied, false);
        break;
      case 'status':
        assert.equal(report.requirements[0].id, 'queue/Delivery');
        assert.equal(report.requirements[0].observed, 'unknown');
        assert.equal(report.formalExecution, 'not run');
        break;
      case 'drift':
        assert.equal(report.status, 'unknown');
        assert.equal(report.adoption.requirements[0].id, 'queue/Delivery');
        assert.equal(report.formalExecution, 'not run');
        break;
      case 'impact':
        assert.deepEqual(report.requirements[0].affected, ['src/queue.py']);
        break;
      case 'discover':
        assert.ok(report.inventory.sources.includes('src/queue.py'));
        assert.equal(existsSync(join(root, 'formal')), false);
        break;
      case 'investigate':
        assert.equal(report.requirements[0].requirementId, 'queue/Delivery');
        assert.ok(report.requirements[0].action);
        break;
      case 'capture':
        assert.equal(report.written, false);
        assert.ok(report.delta.includes(template.statement));
        assert.equal(existsSync(join(root, 'openspec/changes')), false);
        break;
      default:
        assert.fail('Add a behavioral assertion for ' + name);
    }
  });
}
