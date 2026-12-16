import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { runVerus } from './verus.js';

const verified = {
  'encountered-error': false,
  'encountered-vir-error': false,
  success: true,
  verified: 1,
  errors: 0,
  'is-verifying-entire-crate': true,
};

async function fixture(t: TestContext) {
  const root = await mkdtemp(join(tmpdir(), 'specify-verus-test-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const file = join(root, 'Proof.rs');
  const executable = join(root, 'verus-fixture');
  await writeFile(file, 'use vstd::prelude::*;\nverus! { proof fn check() {} }\n');

  const setResponse = async (stdout: string, exitCode = 0) => {
    await writeFile(
      executable,
      `#!${process.execPath}
const assert = require('node:assert/strict');
assert.deepEqual(process.argv.slice(2), ${JSON.stringify([
        file,
        '--crate-type=lib',
        '--no-cheating',
        '--output-json',
      ])});
process.stdout.write(${JSON.stringify(stdout)});
process.exitCode = ${exitCode};
`,
      { mode: 0o700 },
    );
  };

  const setSummary = (summary: Record<string, unknown>, exitCode = 0) =>
    setResponse(JSON.stringify({ 'verification-results': summary }), exitCode);
  const run = () => runVerus(root, file, executable, 5000);
  const status = async () => {
    const outcome = await run();
    return outcome.status;
  };

  return { root, file, run, status, setResponse, setSummary };
}

test('Verus requires a successful whole-crate result with a positive verified count', async (t) => {
  const f = await fixture(t);
  await f.setSummary(verified);
  const passed = await f.run();
  assert.equal(passed.status, 'holds');
  assert.equal(passed.evidence, 'rust-verification');

  for (const incomplete of [
    { verified: 0 },
    { verified: '1' },
    { 'is-verifying-entire-crate': false },
    { 'encountered-vir-error': true },
    { 'encountered-error': true },
    { errors: 1 },
  ]) {
    await f.setSummary({ ...verified, ...incomplete });
    assert.equal(await f.status(), 'error', JSON.stringify(incomplete));
  }
  await f.setResponse('verification results:: 100 verified, 0 errors');
  assert.equal(await f.status(), 'error');
  await f.setSummary(verified, 1);
  assert.equal(await f.status(), 'error');
});

test('Verus distinguishes failed obligations from tool and setup errors', async (t) => {
  const f = await fixture(t);
  const failed = { ...verified, verified: 0, errors: 1, success: false, 'encountered-error': true };
  await f.setSummary(failed, 1);
  assert.equal(await f.status(), 'fails');
  await f.setSummary(failed);
  assert.equal(await f.status(), 'error');
  await f.setSummary({ ...failed, 'encountered-vir-error': true }, 1);
  assert.equal(await f.status(), 'error');
  const missing = await runVerus(f.root, f.file, join(f.root, 'absent'), 5000);
  assert.equal(missing.status, 'unavailable');
});

test('Verus rejects a linked source with explicit trust or exclusion annotations', async (t) => {
  const f = await fixture(t);
  await f.setSummary(verified);
  for (const attribute of ['#[verifier /* comment */ ::external]', '#[verus::trusted]']) {
    await writeFile(f.file, `verus! { ${attribute} proof fn omitted() {} }\n`);
    const outcome = await f.run();
    assert.equal(outcome.status, 'error');
    assert.equal(outcome.exitCode, null);
  }
});
