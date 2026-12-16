import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { checkConformance, discoverProperties } from './observations.js';

const subject = { requirement: 'cache/Lookup', operation: 'get' };
const hit = {
  ...subject,
  when: { 'input.hit': true },
  expect: { 'output.status': 'value' },
  same: { 'output.key': 'input.key' },
};
const miss = { ...subject, when: { 'input.hit': false }, forbid: { 'output.status': 'value' } };
function lookup(key: string, found: boolean) {
  return {
    ...subject,
    input: { key, hit: found },
    output: { key, status: found ? 'value' : 'missing' },
  };
}
const a = lookup('a', true);
const b = lookup('b', true);
const c = lookup('c', false);

function project(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'specify-events-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const write = (file: string, text: string) => writeFileSync(join(root, file), text);
  const events = (rows: unknown[]) =>
    write('events.jsonl', rows.map((row) => JSON.stringify(row)).join('\n'));
  const rules = (claims: unknown[]) => write('rules.json', JSON.stringify(claims));
  const check = (id?: string) => checkConformance(root, 'events.jsonl', 'rules.json', id);
  const discover = (id?: string) => discoverProperties(root, 'events.jsonl', id);
  rules([hit, miss]);
  return { events, rules, check, discover, write };
}

test('observations/Candidate discovery proposes varying equalities and repeatable implications', (t) => {
  const p = project(t);
  p.events([a, b, c, { ...a, operation: 'other', output: { status: 'missing' } }]);
  const report = p.discover();
  assert.equal(report.scope, 'advisory');
  assert.deepEqual(report.candidates, [
    {
      ...subject,
      when: { 'input.hit': true },
      expect: { 'output.status': 'value' },
      support: 2,
      total: 3,
    },
    { ...subject, same: { 'output.key': 'input.key' }, support: 3, total: 3 },
  ]);
  p.events([a, a, c]);
  assert.equal(
    p.discover().candidates.some((item) => item.expect),
    false,
    'duplicates cannot establish an implication',
  );
  p.events([a, a]);
  assert.deepEqual(p.discover().candidates, []);
  p.events([a, b, c, { ...a, output: { status: 'missing' } }]);
  assert.deepEqual(
    p.discover().candidates,
    [],
    'a counterexample and a missing key refute both candidates',
  );
});

test('observations/Observed conformance checks allowed and forbidden outcomes and witnesses', (t) => {
  const p = project(t);
  p.events([a, b, c]);
  assert.equal(p.check().valid, true);
  assert.deepEqual(p.check().witnesses, [2, 1]);
  p.events([a, b]);
  assert.match(p.check().failures[0].message, /No witness/);
  p.events([a, c, { ...b, operation: 'unknown' }]);
  assert.match(p.check().failures[0].message, /No applicable rule/);
  p.events([a, { ...b, output: a.output }, { ...c, output: a.output }]);
  assert.deepEqual(
    p.check().failures.map(({ line, rule }) => [line, rule]),
    [
      [2, 1],
      [3, 2],
    ],
  );
  assert.equal(p.check('wrong').valid, false);
  p.events([]);
  p.rules([]);
  assert.equal(p.check().valid, false);
});

test('observations/Observed conformance never accepts absent fields as a negative result', (t) => {
  const p = project(t);
  p.rules([hit, miss, { ...subject, same: { 'output.key': 'input.key' } }]);
  p.events([a, c, { ...a, input: { key: 'a' } }, { ...c, output: { key: 'c' } }]);
  const report = p.check();
  assert.equal(report.valid, false);
  assert.ok(report.failures.some((f) => f.line === 3 && f.message.includes('Missing premise')));
  assert.ok(
    report.failures.some((f) => f.line === 4 && f.message.includes('Missing output.status')),
  );
});

test('observations/Observed conformance follows interleaved traces and identifies the broken step', (t) => {
  const p = project(t);
  const first = { ...a, trace: 'one', before: { cached: 2 }, after: { cached: 3 } };
  const interleaved = { ...first, trace: 'two' };
  const next = { ...first, before: first.after };
  p.events([first, interleaved, next, c]);
  assert.equal(p.check().valid, true);
  p.write(
    'events.jsonl',
    [
      JSON.stringify(first),
      '',
      JSON.stringify(interleaved),
      JSON.stringify(first),
      JSON.stringify(c),
    ].join('\n'),
  );
  const [failure] = p.check().failures;
  assert.equal(failure.line, 4);
  assert.match(failure.message, /predecessor on line 1/);
  assert.deepEqual(p.discover().discontinuities, [failure]);
});

test('observation parser rejects malformed data, ambiguous rule fields and executable syntax', (t) => {
  const p = project(t);
  p.write('events.jsonl', '\n{');
  assert.throws(() => p.check(), /events.jsonl:2/);
  for (const invalid of [
    { ...a, trace: 'missing' },
    { ...a, input: { count: 1e24 } },
    { ...a, output: { nested: {} } },
  ]) {
    p.events([invalid]);
    assert.throws(() => p.check(), /events.jsonl:1/);
  }
  p.events([a, c]);
  for (const invalid of [
    { ...subject },
    { ...hit, when: { 'output.key': 'a' } },
    { ...hit, same: { 'output.key': 'output.key' } },
    { ...hit, eval: 'doThings()' },
  ]) {
    p.rules([invalid]);
    assert.throws(() => p.check(), /rules.json rule 1/);
  }
});
