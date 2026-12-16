import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const snapshots = JSON.parse(readFileSync('docs/images/snooze.json', 'utf8'));
for (const name of ['open', 'closed']) {
  const args = name === 'open' ? [] : ['--bug'];
  const demo = spawnSync(process.execPath, ['examples/snooze/demo.mjs', ...args], {
    encoding: 'utf8',
    env: { ...process.env, FORCE_COLOR: '0' },
  });
  if (demo.error) throw demo.error;
  console.log(demo.stdout);
  assert.equal(demo.status, name === 'open' ? 0 : 1, demo.stderr || demo.stdout);
  assert.deepEqual(demo.stdout.trimEnd().split('\n'), snapshots[name].lines);
}
