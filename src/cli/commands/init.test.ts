import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';

import { PRE_PUSH } from '../../init/hooks.js';
import { planInstallation } from '../../init/installation.js';
import { version } from '../../version.js';
import { doctor, init, upgrade } from './init.js';

const quiet = { quiet: true, outputFormat: 'json' as const };

function project(t: TestContext) {
  const root = fs.mkdtempSync(join(tmpdir(), 'specify-doctor-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  return root;
}

test('init/Installation drift: project CI pins block doctor but allow a managed upgrade', (t) => {
  const root = project(t);
  const starter = join(root, '.github/workflows/specify.yml');
  planInstallation(root, '0.0.1', { ci: true }).apply();
  fs.writeFileSync(join(root, 'formal/specify.json'), '{}');
  const original = fs.readFileSync(starter, 'utf8');
  const customized = original + '      test-reports-artifact: native-results\n';
  fs.writeFileSync(starter, customized);
  assert.throws(() => planInstallation(root, version), /Remove its first/);
  const owned = customized.slice(customized.indexOf('\n') + 1);
  fs.writeFileSync(starter, owned);
  const plan = planInstallation(root, version);
  assert.match(plan.findings.join('\n'), /specify.yml/);
  assert.ok(!plan.changes.includes('.github/workflows/specify.yml'));
  assert.equal(upgrade({ root, dryRun: true }, quiet), 0);
  assert.equal(planInstallation(root, version).from, '0.0.1');
  assert.equal(upgrade({ root }, quiet), 0);
  assert.equal(planInstallation(root, version).from, version);
  assert.equal(fs.readFileSync(starter, 'utf8'), owned);
  assert.equal(doctor({ root }, quiet), 1);
  fs.writeFileSync(starter, owned.replaceAll('v0.0.1', 'v' + version));
  assert.equal(doctor({ root }, quiet), 0);
});

test('init/Installation drift: a missing local pre-push hook on a fresh clone is advisory', (t) => {
  const root = project(t);
  assert.equal(init({ root, skipOpenspec: true }, quiet), 0);
  execFileSync('git', ['init', '-q'], { cwd: root });
  const plan = planInstallation(root, version);
  assert.deepEqual(plan.changes, []);
  assert.deepEqual(plan.localSetup, [PRE_PUSH]);
  assert.equal(doctor({ root }, quiet), 0);
  assert.equal(fs.existsSync(join(root, PRE_PUSH)), false);
  assert.equal(init({ root, skipOpenspec: true }, quiet), 0);
  assert.deepEqual(planInstallation(root, version).localSetup, []);
  assert.match(fs.readFileSync(join(root, PRE_PUSH), 'utf8'), /gate --hook pre-push/);
});

test('init/Portable bootstrap: recommend the internal instructions target and preserve its symlink', (t) => {
  const root = project(t);
  const target = join(root, 'CLAUDE.md');
  const link = join(root, 'AGENTS.md');
  fs.writeFileSync(target, 'Team instructions\n');
  fs.symlinkSync('CLAUDE.md', link);
  assert.throws(() => init({ root, skipOpenspec: true }, quiet), /init --agents CLAUDE.md/);
  assert.equal(fs.readFileSync(target, 'utf8'), 'Team instructions\n');
  assert.equal(init({ root, agents: 'CLAUDE.md', skipOpenspec: true }, quiet), 0);
  assert.equal(doctor({ root }, quiet), 0);
  assert.equal(fs.readlinkSync(link), 'CLAUDE.md');
  assert.match(
    fs.readFileSync(link, 'utf8'),
    /^Team instructions[\s\S]+specify:begin:formal-workflow/,
  );
});
