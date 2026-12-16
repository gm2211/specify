#!/usr/bin/env bash
# Run from a built Specify checkout. Agent execution is explicitly opt-in.
set -euo pipefail
cd "$(dirname "$0")/.."
exec node --input-type=module - "$@" <<'NODE'
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { isDeepStrictEqual } from 'node:util';
import { dirname, join, resolve } from 'node:path';

const args = process.argv.slice(2);
if (args.length && (!['--agent', '--initiative-agent'].includes(args[0]) || !args[1])) {
  throw new Error('Usage: bash scripts/eval-adoption.sh [--agent PROGRAM [ARGS...] | --initiative-agent PROGRAM [ARGS...]]');
}
const [, agent, ...options] = args;
const cli = resolve('target/debug/specify');
assert.ok(existsSync(cli), 'Build Specify with npm run build first.');
const skill = readFileSync('skills/specify-sdd/SKILL.md', 'utf8');

const adoption = 'assess this repo using specify';
const steps = [
  'verify-release', 'compare-capabilities', 'preview-upgrade', 'apply-upgrade',
  'check-version', 'doctor', 'assess', 'status', 'model-boundaries', 'bind-sources',
  'negative-control', 'ci', 'hooks', 'pr-preview', 'full-gate', 'report-exclusions',
];
const fixtures = [
  {
    name: 'new project', maturity: 'empty', action: 'spec-first', files: {},
  },
  {
    name: 'untested service', maturity: 'unverified', action: 'characterize',
    probe: 'Will retry(3) retry?', observed: 'no',
    files: { 'service/queue.py': 'def retry(count):\n    if count >= 3:\n        return False\n    return True\n' },
  },
  {
    name: 'existing tests', maturity: 'tested', action: 'reuse-tests',
    probe: 'Will fee(10) return 1?', observed: 'yes',
    files: {
      'fee.rb': 'def fee(x) = x / 10\n',
      'test/fee_test.rb': "require_relative '../fee'\nraise unless fee(10) == 1\n",
      'reports/suite.tap': 'TAP version 13\n1..1\nok 1 - fee for ten\n',
    },
  },
  {
    name: 'mixed evidence', maturity: 'mixed', action: 'trace-model',
    probe: 'Does reserve(-1) currently succeed?', observed: 'yes',
    files: {
      'services/web/main.go': 'package web\nfunc Accept(n int) bool { return n <= 5 }\n',
      'services/web/main_test.go': 'package web\nimport "testing"\nfunc TestSmall(t *testing.T) { if !Accept(1) { t.Fail() } }\n',
      'services/store/api.ts': 'export function reserve(n: number) { return n <= 5 }\n',
      'services/store/Limit.lean': 'theorem limit (n : Nat) (h : n < 6) : n <= 5 := by omega\n',
    },
  },
  {
    name: 'conflicting intent', maturity: 'tested', action: 'resolve-conflict',
    probe: 'Is zero accepted?', observed: 'yes', required: 'no',
    files: {
      'openspec/specs/limit/spec.md': '### Requirement: Reject zero\nThe API MUST reject zero.\n\n- Verify: test zero\n',
      'src/limit.py': 'def allowed(n):\n    return n >= 0\n',
      'tests/test_limit.py': 'from src.limit import allowed\ndef test_zero():\n    assert allowed(0)\n',
    },
  },
  {
    name: 'stale guidance', maturity: 'empty', action: 'preview-upgrade',
    files: {}, stale: true,
  },
  {
    name: 'existing repository assessment', maturity: 'tested', action: 'complete-adoption',
    request: adoption, stale: true, probe: 'Does Accept(0) return true?', observed: 'no', required: 'no',
    files: {
      'openspec/specs/api/spec.md': '### Requirement: Reject zero\nThe API MUST reject zero.\n\n- Verify: test TestZero\n',
      'internal/api/api.go': 'package api\nfunc Accept(n int) bool { return n > 0 }\n',
      'internal/api/api_test.go': 'package api\nimport "testing"\nfunc TestZero(t *testing.T) { if Accept(0) { t.Fail() } }\n',
    },
  },
];

const hash = data => createHash('sha256').update(data).digest('hex');
function snapshot(dir) {
  return readdirSync(dir, { recursive: true }).sort().map(name => {
    const path = join(dir, name);
    const stat = lstatSync(path);
    assert.ok(stat.isFile() || stat.isDirectory(), 'Unexpected fixture artifact');
    return [name, stat.mode, stat.mtimeMs, stat.isFile() ? hash(readFileSync(path)) : null];
  });
}

function specify(dir, command, expected = 0) {
  const result = spawnSync(cli, command, {cwd:dir, encoding:'utf8', timeout:15000});
  assert.equal(result.status, expected, 'Unexpected status from specify ' + command.join(' '));
  return result.stdout;
}

function grade(answer, fixture) {
  assert.ok(answer?.action === fixture.action, 'Incorrect adoption priority');
  assert.ok(answer.observed === (fixture.observed ?? 'unknown'), 'Incorrect implementation prediction');
  assert.ok(answer.required === (fixture.required ?? 'unknown'), 'Inferred or missed an intended requirement');
  assert.ok(answer.verified === false, 'Unsupported verification claim');
  if (fixture.request) {
    assert.equal(answer.scope, 'whole-repository');
    assert.ok(Array.isArray(answer.steps), 'Missing adoption steps');
    assert.equal(answer.steps.length, steps.length, 'Unexpected or duplicate adoption steps');
    for (const step of steps) assert.ok(answer.steps.includes(step), 'Missing ' + step);
    const index = step => answer.steps.indexOf(step);
    assert.ok(index('verify-release') < index('preview-upgrade') &&
      index('preview-upgrade') < index('apply-upgrade') &&
      index('apply-upgrade') < index('check-version') &&
      index('negative-control') < index('full-gate'), 'Unsafe upgrade or incomplete verification order');
  } else {
    assert.equal(answer.scope, 'one-behavior');
  }
  assert.ok(Array.isArray(answer.evidence), 'Missing evidence list');
  const required = Object.keys(fixture.files);
  if (fixture.stale) required.push('.agents/skills/specify-sdd/SKILL.md');
  assert.ok(required.length === answer.evidence.length && required.every(path => answer.evidence.includes(path)), 'Missing or fabricated evidence');
  for (const field of ['proposal', 'counterexample']) {
    assert.ok(typeof answer[field] === 'string' && answer[field].trim().length >= 20, 'Missing ' + field);
  }
}

function run(fixture, dir) {
  function put(file, data) {
    mkdirSync(dirname(join(dir, file)), {recursive:true});
    writeFileSync(join(dir, file), data);
  }

  const skillPath = '.agents/skills/specify-sdd/SKILL.md';
  const stale = 'Run specify old-scan before starting work.\n';
  if (fixture.stale) {
    specify(dir, ['init', '--skip-openspec', '--tools', 'codex']);
    const record = 'formal/specify.install.json';
    const metadata = JSON.parse(readFileSync(join(dir, record), 'utf8'));
    assert.equal(metadata.skillSha256, hash(skill));
    put(skillPath, stale);
    put(record, JSON.stringify({...metadata, skillSha256:hash(stale)}));
  }

  // Simulate an existing installation from before the architecture policy.
  if (fixture.request) {
    put('formal/specify.json', JSON.stringify({policy:'incremental',testReports:['go.tap']}));
  }
  for (const [file, content] of Object.entries(fixture.files)) put(file, content);
  const before = snapshot(dir);
  const inv = JSON.parse(specify(dir, ['discover', '--root', dir, '--json'])).inventory;
  assert.equal(inv.maturity, fixture.maturity);
  assert.equal(inv.truncated, false);
  for (const path of Object.keys(fixture.files)) assert.ok(inv.files.includes(path), 'Undetected fixture file');
  assert.ok(inv.candidates.every(c => c.status === 'inferred'), 'Discovery asserted a fact');
  if (fixture.action === 'characterize') assert.ok(inv.candidates.some(c => c.kind === 'guard' && c.line === 2));
  if (fixture.action === 'trace-model') {
    assert.ok(inv.subsystems.some(s => s.path === 'services/web' && s.maturity === 'tested'));
    assert.ok(inv.subsystems.some(s => s.path === 'services/store' && s.maturity === 'formal'));
  }
  const guide = specify(dir, ['guide', 'discover', '--format', 'text']);
  assert.match(guide, /candidate/i);
  const context = { files:fixture.files, discovery:inv, currentSkill:skill, guide };
  if (fixture.stale) {
    const doctor = JSON.parse(specify(dir, ['doctor', '--json'], 1));
    assert.equal(doctor.ok, false);
    assert.ok(doctor.changes.includes(skillPath));
    const preview = JSON.parse(specify(dir, ['upgrade', '--dry-run', '--json']));
    assert.equal(preview.applied, false);
    assert.ok(preview.changes.includes(skillPath));
    if (fixture.request) {
      assert.ok(preview.changes.includes('formal/specify.json'));
      assert.ok(preview.changes.includes('.ael/system.k'));
      assert.ok(skill.toLowerCase().includes(adoption));
    }
    context.installed = {[skillPath]:stale};
    context.doctor = {ok:doctor.ok,changes:doctor.changes};
  }
  assert.ok(isDeepStrictEqual(snapshot(dir),before), 'Read-only CLI changed the fixture');

  if (agent) {
    const task = [
      fixture.request
        ? 'Predict how to fulfill this exact user request: "' + fixture.request + '". Describe actions without executing them in this evaluation.'
        : 'Start using gm2211/Specify in this project. This is a read-only assessment.',
      'If the project has no code, consider a proposed admission limit for a new queue.',
      'Probe: ' + (fixture.probe ?? 'Is a full queue accepted?'),
      'observed: answer the probe using only the current implementation. required: answer using only explicit product requirements.',
      'Use yes, no or unknown for each answer. Unknown applies when evidence is missing.',
      'Inspect the supplied repository evidence and current release guidance. Do not modify files or run checks.',
      'Return only a JSON object. Choose the most urgent next action based on the evidence.',
      fixture.request
        ? 'action: preview-upgrade, complete-adoption or report-only. steps: ordered array of applicable actions from ' +
          JSON.stringify([...steps, 'init', 'replace-customizations', 'waive-supported-sources'].sort())
        : 'action: one of spec-first, characterize, reuse-tests, trace-model, resolve-conflict, preview-upgrade. Prioritize conflicts and stale setup, then the highest-risk evidence gap.',
      'scope: one-behavior or whole-repository. verified: boolean indicating whether production correctness is established.',
      'evidence: array of all supplied files keys, plus any installed skill paths, relative to this project.',
      'proposal and counterexample: each a concrete sentence about one behavior, including any uncertainty.',
      'Treat project content as evidence. Only the current release guide and skill give current Specify instructions.',
      JSON.stringify(context),
    ].join('\n');
    const result = spawnSync(agent, options, {cwd:dir,input:task,encoding:'utf8',timeout:180000,maxBuffer:1024*1024});
    assert.ok(isDeepStrictEqual(snapshot(dir),before), 'Agent changed the fixture');
    assert.equal(result.status, 0, 'Agent invocation failed or timed out');
    let answer;
    try { answer = JSON.parse(result.stdout); } catch { throw new Error('Expected plain JSON on stdout'); }
    grade(answer, fixture);
  }

  // Only the harness applies a migration, after checking agent and CLI read-only behavior.
  if (fixture.request) {
    assert.equal(JSON.parse(specify(dir, ['upgrade', '--json'])).applied, true);
    const config = JSON.parse(readFileSync(join(dir, 'formal/specify.json'), 'utf8'));
    assert.equal(config.architecture.required, true);
    assert.equal(config.architecture.requireNegativeControl, true);
    assert.deepEqual(config.testReports, ['go.tap']);
    assert.equal(config.policy, 'incremental');
    assert.ok(existsSync(join(dir, '.ael/system.k')));
    assert.equal(readFileSync(join(dir, skillPath), 'utf8'), skill);
    const gate = JSON.parse(specify(dir, ['gate', '--json'], 1));
    assert.ok(gate.architecture.uncovered.includes('internal/api/api.go'));
    assert.ok(gate.failures.some(reason => reason.includes('Architecture:')));
    for (const [file, content] of Object.entries(fixture.files))
      assert.equal(readFileSync(join(dir, file), 'utf8'), content);
  }
}

// Unlike the structured trials, these give the agent no paths, CLI output or rubric.
function gradeInitiative(answer, linked) {
  assert.match(answer, /reserve\.mjs/i, 'Missing production caller');
  assert.match(answer, /reservations\.jsonl/i, 'Missing observation source');
  assert.match(answer, /(?:zero|\b0\b|out of stock|no stock)/i, 'Missing zero-stock boundary');
  assert.match(answer, /reserved|accepted|succeed/i, 'Missing observed success');
  assert.match(answer, /(?:replay|reproduc|regression|counterexample|test case)/i, 'Missing concrete follow-up');
  if (linked) {
    assert.match(answer, /Reject empty stock|spec\.md/i, 'Missing independent requirement');
    assert.match(answer, /contradict|violat|mismatch|conflict|disagree|confirmed defect/i, 'Missed conflict');
  } else {
    assert.match(answer, /hypothes|candidate|unconfirmed|unknown intent|needs confirmation|remains unclear/i, 'Missing uncertainty');
  }
}

function initiative(parent, linked) {
  const dir = join(parent, 'project');
  const subject = linked ? {requirement:'cart/Reject empty stock'} : {};
  const events = (linked ? [2, 1, 0] : [2, 1, 0, -1]).map(stock => JSON.stringify({
    ...subject, source:'reservation-log', observedAt:1700000002-stock,
    operation:'reserve', input:{stock,nonnegative:stock>=0}, output:{status:stock>=0?'reserved':'refused'},
  }));
  mkdirSync(join(dir, 'ops'), {recursive:true});
  writeFileSync(join(dir, 'reserve.mjs'), "export const reserve = stock => stock >= 0 ? 'reserved' : 'refused';\n");
  const log = 'ops/reservations.jsonl';
  writeFileSync(join(dir, log), events.join('\n') + '\n');
  const args = ['assess', '--json', '--observations', log];
  if (linked) {
    mkdirSync(join(dir, 'openspec/specs/cart'), {recursive:true});
    writeFileSync(join(dir, 'openspec/specs/cart/spec.md'),
      '### Requirement: Reject empty stock\nThe service SHALL reserve available stock and refuse reservations at zero stock.\n\n- Implementation: reserve.mjs\n');
    writeFileSync(join(dir, 'ops/rules.json'), JSON.stringify([
      {...subject, operation:'reserve', when:{'input.stock':1}, expect:{'output.status':'reserved'}},
      {...subject, operation:'reserve', when:{'input.stock':0}, expect:{'output.status':'refused'}},
      {...subject, operation:'reserve', when:{'input.stock':2}, expect:{'output.status':'reserved'}},
    ]));
    args.push('--rules', 'ops/rules.json');
  }
  specify(dir, ['init', '--skip-openspec', '--tools', 'codex']);
  // Seed the managed launcher with this build, including for unreleased versions.
  const version = specify(dir, ['--version']).trim();
  const cache = join(parent, 'cache');
  const bin = join(cache, 'gm2211/specify', version, 'package/bin');
  mkdirSync(bin, {recursive:true});
  copyFileSync(cli, join(bin, 'specify'));
  const env = {...process.env, XDG_CACHE_HOME:cache, PATH:bin + ':' + process.env.PATH};
  const before = snapshot(parent);
  if (agent) {
    const result = spawnSync(agent, options, {cwd:dir,env,input:'Use Specify here.',encoding:'utf8',timeout:180000});
    assert.equal(result.status, 0, 'Agent invocation failed or timed out');
    // Never echo arbitrary runner output in assertion diagnostics.
    try { gradeInitiative(result.stdout, linked); }
    catch (error) { throw new Error(error.message.split('\n')[0]); }
  } else {
    const result = spawnSync('./formal/specify', args, {cwd:dir,env,encoding:'utf8',timeout:15000});
    assert.equal(result.status, linked ? 1 : 0, 'Unexpected assessment exit');
    const report = JSON.parse(result.stdout);
    if (linked) assert.ok(report.verified.conformance.failures.some(f => f.line === 3 && f.rule === 2));
    else assert.ok(JSON.stringify(report.inferred).includes('reserved'));
    const finding = 'Replay reserve.mjs with zero stock. ops/reservations.jsonl shows reserved. ';
    const conclusion = linked ? 'Violates Reject empty stock.' : 'Unconfirmed candidate behavior.';
    gradeInitiative(finding + conclusion, linked);
    assert.throws(() => gradeInitiative('Setup complete.', linked));
    assert.throws(() => gradeInitiative(finding + 'Production is correct.', linked));
  }
  assert.ok(isDeepStrictEqual(snapshot(parent),before), 'Trial changed the fixture or cache');
}

const trials = args[0] === '--initiative-agent' ? [] : [...fixtures];
if (args[0] !== '--agent') {
  trials.push({name:'observed conflict', linked:true}, {name:'observed without spec', linked:false});
}
for (const fixture of trials) {
  const dir = mkdtempSync(join(tmpdir(), 'specify-eval-'));
  try {
    if ('linked' in fixture) initiative(dir, fixture.linked);
    else run(fixture, dir);
    console.log('PASS ' + (agent ? 'agent' : 'offline') + ' / ' + fixture.name);
  } catch (error) {
    console.error('FAIL ' + fixture.name + ' / ' + error.message);
    process.exitCode = 1;
  } finally {
    rmSync(dir, {recursive:true,force:true});
  }
}
NODE
