import assert from 'node:assert/strict';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { runMutation, runVerus } from './verus.js';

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

test('Verus rejects explicit trust or exclusion annotations outside Rust literals', async (t) => {
  const f = await fixture(t);
  await f.setSummary(verified);
  for (const source of [
    '#[verifier /* comment */ ::external] fn omitted() {}',
    '#[verus::trusted] fn omitted() {}',
    '#!/bin/*\n#[verifier::external] fn omitted() {}\n// */',
    '#! /* unstable opt-in */ [verifier(external)]',
    '#[verifier(external_body)] fn omitted() {}',
    '#[cfg_attr(test, verifier(opaque, external))] fn omitted() {}',
    'const S: &str = "/*"; #[verifier::external] fn omitted() {} // */',
    'const S: &str = r##"/*"#"##; #[verifier::r#external] fn omitted() {} // */',
    "fn change<'a>(x: &'a str) {} #[verifier::external] fn omitted() {}",
  ]) {
    await writeFile(f.file, source);
    const outcome = await f.run();
    assert.equal(outcome.status, 'error', source);
    assert.equal(outcome.exitCode, null, source);
    assert.match(outcome.message ?? '', /source declares/u);
  }
});

test('Verus rejects explicit external source and data inputs before invoking the tool', async (t) => {
  const f = await fixture(t);
  await f.setSummary(verified);
  for (const source of [
    'mod elsewhere;',
    '#!/usr/bin/env rust-script /*\nmod elsewhere;\n// */',
    '// bare carriage return\r/*\nmod elsewhere;\n// */',
    'pub(crate) mod /* comment /* nested */ end */ r#type;',
    'mod 内 { mod 子; }',
    '#[path = "elsewhere.rs"] mod elsewhere;',
    '#[cfg_attr(test, path = "elsewhere.rs")] mod elsewhere;',
    'include!{"elsewhere.rs"}',
    'const S: &str = core::include_str!["outside.txt"];',
    'const B: &[u8] = include_bytes!("outside.bin");',
    'use core::{include as pull}; pull!("elsewhere.rs");',
  ]) {
    await writeFile(f.file, source);
    const outcome = await f.run();
    assert.equal(outcome.status, 'error', source);
    assert.equal(outcome.exitCode, null, source);
    assert.match(outcome.message ?? '', /standalone Rust source/u);
  }
});

test('Verus permits inline modules and ignores exclusions in Rust comments and literals', async (t) => {
  const f = await fixture(t);
  await f.setSummary(verified);
  await writeFile(
    f.file,
    String.raw`
/* Outer /* nested */ #[verifier::external] */
mod inline {
  // #[path = "outside.rs"] mod elsewhere;
  const NORMAL: &str = "/* \\\" include!(\"elsewhere.rs\");";
  const RAW: &str = r##" "# // #[verifier(external)] mod elsewhere;"##;
  const RAW_BYTES: &[u8] = br#"#[verifier::external] mod elsewhere;"#;
  const RAW_C: &core::ffi::CStr = cr#"include_bytes!();"#;
  const CHAR: char = '"';
  const BYTE: u8 = b'/';
  fn lifetimes<'a>(arg: &'a str) -> &'a str { 'done: { break 'done arg; } }
}
`,
  );
  assert.equal(await f.status(), 'holds');
});

test('Verus mutations apply the standalone source guard to the baseline and mutant', async (t) => {
  const f = await fixture(t);
  const recipe = join(f.root, 'recipe.json');
  const bin = join(f.root, 'verus-mutation-fixture');
  await writeFile(
    bin,
    `#!${process.execPath}\nprocess.stdout.write(${JSON.stringify(
      JSON.stringify({ 'verification-results': verified }),
    )});\n`,
    { mode: 0o700 },
  );

  const guard = 'fn keep() {}';
  const outside = 'mod elsewhere;';
  for (const [source, from, to] of [
    [outside, outside, guard],
    [guard, guard, outside],
    [guard, guard, '#[verifier(external)] fn keep() {}'],
  ]) {
    await writeFile(f.file, source);
    await writeFile(recipe, JSON.stringify({ from, to }));
    const outcome = await runMutation(f.root, f.file, recipe, bin, 5000);
    assert.equal(outcome.evidence, 'mutation');
    assert.equal(outcome.status, 'error');
    assert.equal(outcome.exitCode, null);
    assert.match(outcome.message ?? '', /standalone Rust source|source declares/u);
  }
});
