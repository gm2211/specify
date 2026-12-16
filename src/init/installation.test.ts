import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import * as fs from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';

import { INSTALL_FILE, planInstallation } from './installation.js';
import { UPDATE_WORKFLOW } from './updater.js';

function fixture(t: TestContext) {
  const root = fs.mkdtempSync(join(tmpdir(), 'specify installation '));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const file = (name: string) => join(root, name);
  const read = (name: string) => fs.readFileSync(file(name), 'utf8');
  const write = (name: string, content: string) => {
    fs.mkdirSync(join(file(name), '..'), { recursive: true });
    fs.writeFileSync(file(name), content);
  };
  return { root, file, read, write };
}

const skill = 'skills/specify-sdd/SKILL.md';
const workflow = '.github/workflows/specify.yml';
const settings = '.claude/settings.json';
const wrapper = 'formal/specify';

test('init/Portable bootstrap: preserve project commands, custom hooks and prose while adopting both agents', (t) => {
  const { root, file, read, write } = fixture(t);
  write('specify', 'project CLI');
  write('AGENTS.md', 'My instructions\n');
  write('.git/hooks/pre-push', '#!/bin/sh\ncustom gate --hook pre-push\n');
  const custom = { type: 'command', command: 'custom gate --hook stop --more' };
  const legacy = { type: 'command', command: 'specify gate --hook stop --changed --skip-verify' };
  write(
    settings,
    JSON.stringify({
      env: { important: 'setting' },
      hooks: { Stop: [{ hooks: [custom, legacy] }] },
    }),
  );
  const plan = planInstallation(root, '1.0.0');
  assert.equal(plan.command, './formal/specify');
  assert.equal(plan.hooks.prePush, 'skipped-existing-hook');
  plan.apply();
  assert.equal(read('specify'), 'project CLI');
  assert.equal(read('.git/hooks/pre-push'), '#!/bin/sh\ncustom gate --hook pre-push\n');
  assert.deepEqual(JSON.parse(read(settings)), {
    env: { important: 'setting' },
    hooks: {
      Stop: [
        {
          hooks: [
            custom,
            {
              type: 'command',
              command: './formal/specify gate --hook stop --changed --skip-verify',
            },
          ],
        },
      ],
    },
  });
  assert.match(read('AGENTS.md'), /^My instructions\n[\s\S]*\.\/formal\/specify guide/);
  assert.equal(read('.claude/' + skill), read('.agents/' + skill));
  assert.match(read('.agents/' + skill), /name: specify-sdd/);
  assert.ok(!fs.existsSync(file(workflow)));
  assert.deepEqual(planInstallation(root, '1.0.0').changes, []);
});

test('init/Installation drift: detect stale copies and CI pins, preview and update only managed files', (t) => {
  const { root, file, read, write } = fixture(t);
  planInstallation(root, '1.0.0', { ci: true }).apply();
  const updater = read(UPDATE_WORKFLOW);
  assert.match(updater, /cron:/);
  assert.match(updater, /github.event.repository.fork == false/);
  assert.ok(updater.indexOf('sha256sum --check') < updater.indexOf('node "$cli" upgrade'));
  const [preview, publication] = updater.split('  propose:');
  assert.doesNotMatch(preview, /secrets\.|git push/);
  assert.match(publication, /gh pr create/);
  assert.doesNotMatch(publication, /node |gh pr merge/);
  const record = JSON.parse(read(INSTALL_FILE));
  const oldSkill = 'previously installed bootstrap';
  write('.claude/' + skill, oldSkill);
  record.skillSha256 = createHash('sha256').update(oldSkill).digest('hex');
  write(INSTALL_FILE, JSON.stringify(record));
  write('.github/workflows/other.yml', read(workflow));
  fs.chmodSync(file(wrapper), 0o644);
  const plan = planInstallation(root, '1.1.0');
  assert.ok(plan.changes.includes('.claude/' + skill));
  assert.ok(plan.changes.includes(workflow));
  assert.match(plan.findings.join('\n'), /other.yml/);
  assert.match(read(workflow), /specify-ref: v1\.0\.0/);
  assert.equal(read('.claude/' + skill), oldSkill);
  plan.apply();
  assert.equal(read('.claude/' + skill), read('.agents/' + skill));
  assert.match(read(workflow), /formal.yml@v1\.1\.0/);
  assert.match(read(workflow), /specify-ref: v1\.1\.0/);
  assert.match(read('.github/workflows/other.yml'), /specify-ref: v1\.0\.0/);
  fs.accessSync(file(wrapper), fs.constants.X_OK);
  assert.deepEqual(planInstallation(root, '1.1.0').changes, []);
});

test('init/Upgrade safety: reject escape paths, user edits and unsupported migrations before writing', (t) => {
  const { root, read, write, file } = fixture(t);
  assert.throws(
    () => planInstallation(root, '1.0.0', { agents: '../AGENTS.md' }),
    /inside project/,
  );
  fs.symlinkSync(file('elsewhere'), file('.agents'));
  assert.throws(() => planInstallation(root, '1.0.0'), /linked/);
  assert.ok(!fs.existsSync(file(wrapper)));
  fs.unlinkSync(file('.agents'));
  planInstallation(root, '1.0.0').apply();
  assert.throws(() => planInstallation(root, '2.0.0'), /allow-breaking/);
  assert.throws(() => planInstallation(root, '0.9.9', { allowBreaking: true }), /downgrade/);
  assert.ok(planInstallation(root, '2.0.0', { allowBreaking: true }).changes.includes(wrapper));
  write('.claude/' + skill, 'user text');
  assert.throws(() => planInstallation(root, '1.1.0'), /customized/);
  assert.equal(read('.claude/' + skill), 'user text');
  assert.match(read(wrapper), /version=1\.0\.0/);
  write(INSTALL_FILE, JSON.stringify({ schemaVersion: 999 }));
  assert.throws(() => planInstallation(root, '1.1.0', { allowBreaking: true }), /Unsupported/);
});

test('init/Release integrity: reject bad checksums, run a verified release and reuse it offline', (t) => {
  const { root, read, write, file } = fixture(t);
  planInstallation(root, '1.2.3', { tools: 'none' }).apply();
  write('curl', '#!/bin/sh\ncp "${4##*/}" "$6"\n');
  fs.chmodSync(file('curl'), 0o755);
  write(
    'package/dist/src/cli/index.js',
    "console.log(process.argv[2] === '--version' ? '1.2.3' : process.argv.slice(2).join('|'))\n",
  );
  const archive = 'specify-1.2.3.tgz';
  execFileSync('tar', ['-czf', archive, 'package'], { cwd: root });
  const expected = createHash('sha256')
    .update(fs.readFileSync(file(archive)))
    .digest('hex');
  const options = {
    cwd: root,
    encoding: 'utf8' as const,
    env: { ...process.env, XDG_CACHE_HOME: file('cache'), PATH: root + ':' + process.env.PATH },
  };
  write('SHA256SUMS', 'invalid  ' + archive + '\n');
  const failure = spawnSync(file(wrapper), ['--version'], options);
  assert.equal(failure.status, 1);
  assert.match(failure.stderr, /checksum mismatch/);
  write('SHA256SUMS', expected + '  ' + archive + '\n');
  assert.equal(
    execFileSync(file(wrapper), ['discover', 'two words'], options),
    'discover|two words\n',
  );
  write('curl', '#!/bin/sh\nexit 1\n');
  assert.equal(execFileSync(file(wrapper), ['--version'], options), '1.2.3\n');
  assert.match(read(wrapper), /github.com\/gm2211\/specify\/releases\/download/);
});

test('init/Installation drift: migrate the shipped 0.13.1 Claude skill and preserve custom edits', (t) => {
  const { root, file, read, write } = fixture(t);
  const legacy = '.claude/skills/specify-formal-properties/SKILL.md';
  const shipped = fs.readFileSync('src/init/fixtures/legacy-0.13.1.txt', 'utf8');
  write(legacy, shipped + 'custom');
  assert.throws(() => planInstallation(root, '0.13.2', { tools: 'claude' }), /customized/);
  assert.equal(read(legacy), shipped + 'custom');
  write(legacy, shipped);
  planInstallation(root, '0.13.2', { tools: 'claude' }).apply();
  assert.ok(!fs.existsSync(file(legacy)));
  assert.equal(read('.claude/' + skill), fs.readFileSync(skill, 'utf8'));
});
