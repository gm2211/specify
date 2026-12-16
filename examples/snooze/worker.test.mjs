import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { tick } from './worker.mjs';

// The rows humans review are the test inputs and expected results.
const contract = readFileSync(new URL('./openspec/specs/worker/spec.md', import.meta.url), 'utf8');
const rows = [...contract.matchAll(/^\| *(Awake|Snoozed) *\| *(Empty|Ready) *\| *([01]) *\| *$/gm)];

test('worker/Start a job', (t) => {
  assert.equal(rows.length, 4, 'expected four rows');
  assert.equal(new Set(rows.map(([, worker, queue]) => worker + queue)).size, 4, 'missing case');
  for (const [, worker, queue, expected] of rows) {
    let starts = 0;
    tick({ queued: queue === 'Ready', snoozed: worker === 'Snoozed' }, () => {
      starts++;
    });
    if (starts !== Number(expected)) {
      t.diagnostic(`${worker} / ${queue}: expected ${expected} starts, got ${starts}`);
    }
    assert.equal(starts, Number(expected), worker + ' / ' + queue);
  }
});
