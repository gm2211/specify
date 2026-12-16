import assert from 'node:assert/strict';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { runAel } from './ael.js';
import type { FormalStatus } from './types.js';

const report = {
  status: 'evaluated',
  strict: true,
  entities: 2,
  phases: {
    spec_compile: 'ran',
    static_graph: 'ran',
    code_boundaries: 'ran',
    drift_and_pins: 'ran',
  },
  diagnostics: [],
};

async function fixture(run: (directory: string, executable: string) => Promise<void>) {
  const directory = await mkdtemp(join(tmpdir(), 'specify-ael-test-'));
  try {
    await run(directory, join(directory, 'ael-fixture'));
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

async function writeManifest(directory: string, contents = '[package]\nname = "fixture"\n') {
  const model = join(directory, '.ael');
  await mkdir(model, { recursive: true });
  await writeFile(join(model, 'kcl.mod'), contents);
}

async function writeExecutable(executable: string, source: string) {
  await writeFile(executable, `#!${process.execPath}\n${source}`, { mode: 0o700 });
}

async function assertStatus(directory: string, executable: string, expected: FormalStatus) {
  const outcome = await runAel(directory, executable, 5000);
  assert.equal(outcome.status, expected);
}

test('formal-check/Architecture checks require completed static checks and report violations', async () => {
  await fixture(async (directory, executable) => {
    await writeManifest(directory);
    await writeExecutable(
      executable,
      `const assert = require('node:assert/strict');
assert.deepEqual(process.argv.slice(2), [
  'check', '--root', '.', '--no-daemon', '--strict', '--json', '--allow-spec-edit'
]);
console.log(${JSON.stringify(JSON.stringify(report))});`,
    );
    const conforming = await runAel(directory, executable, 5000);
    assert.equal(conforming.status, 'holds');
    assert.equal(conforming.evidence, 'architecture');

    const violation = {
      ...report,
      diagnostics: [
        { severity: 'error', rule: 'arch/forbidden-dep', message: 'Core imports CLI.' },
      ],
    };
    await writeExecutable(
      executable,
      `console.log(${JSON.stringify(JSON.stringify(violation))}); process.exitCode = 1;`,
    );
    const blocked = await runAel(directory, executable, 5000);
    assert.equal(blocked.status, 'fails');
    assert.match(blocked.message!, /arch\/forbidden-dep/);
  });
});

test('AEL rejects absent, empty, and unevaluated models and inconsistent reports', async () => {
  await fixture(async (directory, executable) => {
    await writeExecutable(executable, `console.log(${JSON.stringify(JSON.stringify(report))});`);
    await assertStatus(directory, executable, 'error');
    await writeManifest(directory, '');
    await assertStatus(directory, executable, 'error');
    await writeManifest(directory);
    for (const invalid of [
      undefined,
      {},
      { ...report, entities: 0 },
      { ...report, strict: false },
      { ...report, phases: { ...report.phases, code_boundaries: 'inapplicable' } },
      { ...report, diagnostics: [{ severity: 'warning', rule: 'ael/rule', message: 'warning' }] },
    ]) {
      const output = JSON.stringify(invalid);
      await writeExecutable(executable, output ? `console.log(${JSON.stringify(output)});` : '');
      const outcome = await runAel(directory, executable, 5000);
      assert.equal(outcome.status, 'error', output);
    }
  });
});

test('AEL distinguishes an unavailable executable and timeout', async () => {
  await fixture(async (directory, executable) => {
    await writeManifest(directory);
    await assertStatus(directory, executable, 'unavailable');
    await writeExecutable(executable, 'setTimeout(() => {}, 5000);');
    const outcome = await runAel(directory, executable, 200);
    assert.equal(outcome.status, 'timeout');
  });
});
