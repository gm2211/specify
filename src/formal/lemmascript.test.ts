import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, readdir, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { runLemmaScript } from './lemmascript.js';
import { verifyFailureBlocksGate } from './policy-strictness.js';

const source =
  '// This module documents a class of policies.\n//@ ensures \\result === value\nexport function check(value: boolean): boolean { return value; }\n';
const omittedFunction = `//@ verify
${source}
//@ ensures \\result === false
export function allow(): boolean { return true; }
`;
const omittedMethod = `${source}
export class /* a feature gate */ Permission {
  //@ ensures \\result === false
  allow(): boolean { return true; }
}
`;
const escapedMethod = omittedMethod.replace('export class', String.raw`export cl\u0061ss`);
const summary = (verified: number, errors: number) =>
  JSON.stringify({
    type: 'status',
    value: `\nDafny program verifier finished with ${verified} verified, ${errors} errors\n`,
  });
const rejected = JSON.stringify({
  type: 'diagnostic',
  value: {
    severity: 1,
    source: 'Verifier',
    defaultFormatMessage: 'a postcondition could not be proved',
  },
});

async function fixture(t: TestContext) {
  const workspace = await mkdtemp(join(tmpdir(), 'specify-lemmascript-test-'));
  t.after(() => rm(workspace, { recursive: true, force: true }));
  const root = join(workspace, 'project');
  await mkdir(root);
  const file = join(root, 'proof.ts');
  const sourceFile = 'proof.ts';
  await writeFile(file, source);
  const binary = join(workspace, 'lsc-fixture');

  const response = async (
    stdout: string,
    exit = 0,
    details: { info?: unknown; stderr?: string } = {},
  ) => {
    await writeFile(
      binary,
      `#!${process.execPath}
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const [command, ...args] = process.argv.slice(2);
const snapshot = args.at(-1);
const configPath = args.at(-2).slice('--config='.length);
assert.equal(process.cwd(), fs.realpathSync(path.dirname(snapshot)));
assert.deepEqual(JSON.parse(fs.readFileSync(configPath, 'utf8')), {
  'run-log': false,
  'unread-annotations': 'error',
});
assert.equal(process.env.LSC_RUN_LOG, 'false');
assert.equal(fs.readFileSync(snapshot, 'utf8'), ${JSON.stringify(source)});
assert.equal(fs.existsSync(path.join(path.dirname(snapshot), 'proof.dfy')), false);
if (command === 'info') {
  assert.deepEqual(args.slice(0, 2), ['--typed', '--axioms']);
  console.log(JSON.stringify({
    schema: 1,
    file: snapshot,
    options: { 'unread-annotations': 'error' },
    functions: [{ ensures: [{}] }],
    classes: [],
    externs: [],
    dafny: { axioms: [], unprobedAxioms: [] },
    ...${JSON.stringify(details.info ?? {})},
  }));
} else {
  assert.equal(command, 'check');
  assert.deepEqual(args.slice(0, 2), ['--backend=dafny', '--extra-flags=--json-output']);
  console.log(${JSON.stringify(stdout)});
  process.stderr.write(${JSON.stringify(details.stderr ?? '')});
  process.exitCode = ${exit};
}
`,
      { mode: 0o700 },
    );
  };
  const run = () => runLemmaScript(root, sourceFile, binary, 5000);
  const status = async () => {
    const result = await run();
    return result.status;
  };
  const message = async () => {
    const result = await run();
    return result.message ?? '';
  };
  return { root, file, workspace, run, status, message, response };
}

test('LemmaScript requires strict typed contract metadata and completed positive Dafny verification', async (t) => {
  const f = await fixture(t);
  await writeFile(join(f.root, 'proof.dfy'), 'handwritten proof');
  await f.response(summary(1, 0));
  const outcome = await f.run();
  assert.equal(outcome.status, 'holds', outcome.stderr);
  assert.equal(outcome.evidence, 'typescript-verification');
  const remainingFiles = await readdir(f.root);
  assert.deepEqual(remainingFiles.sort(), ['proof.dfy', 'proof.ts']);

  await f.response(summary(0, 0));
  assert.match(await f.message(), /verified no declarations/u);
  await f.response('Skipped: proof.ts (//@ backend lean, current: dafny)');
  assert.equal(await f.status(), 'error');
  await f.response(summary(1, 0), 0, { info: { functions: [{ ensures: [] }] } });
  assert.match(await f.message(), /no declaration with a postcondition/u);
  await f.response(summary(1, 0), 0, {
    info: { dafny: { axioms: [], unprobedAxioms: [{}] } },
  });
  assert.match(await f.message(), /Dafny axioms/u);
});

test('LemmaScript distinguishes rejected postconditions from tool errors', async (t) => {
  const f = await fixture(t);
  await f.response(`${rejected}\n${summary(0, 1)}`, 1);
  assert.equal(await f.status(), 'fails');

  await f.response(summary(0, 1), 1);
  assert.equal(await f.status(), 'error');

  await f.response(`${rejected}\n${summary(1, 0)}`);
  assert.equal(await f.status(), 'error');

  await f.response('', 1, { stderr: 'ERROR: `dafny` not found on PATH' });
  assert.equal(await f.status(), 'unavailable');
  const missingLsc = await runLemmaScript(f.root, 'proof.ts', join(f.root, 'missing-lsc'), 5000);
  assert.equal(missingLsc.status, 'unavailable');
});

test('LemmaScript rejects explicit assumptions and files outside the project', async (t) => {
  const f = await fixture(t);
  await f.response(summary(1, 0));
  for (const directive of ['assume false', 'extern', 'skip', 'type value string']) {
    await writeFile(f.file, `//@ ${directive}\n${source}`);
    const outcome = await f.run();
    assert.equal(outcome.status, 'error');
    assert.match(outcome.message ?? '', /source declares/u);
    assert.equal(outcome.exitCode, null);
  }
  const external = join(f.workspace, 'outside.ts');
  await writeFile(external, source);
  await symlink(external, f.file + '.ts');
  for (const file of [external, '../outside.ts', 'proof.ts.ts']) {
    const outcome = await runLemmaScript(f.root, file, 'lsc', 5000);
    assert.equal(outcome.status, 'error');
    assert.equal(outcome.exitCode, null);
  }
});

test('LemmaScript rejects source patterns that silently omit contracts from the proof', async (t) => {
  const f = await fixture(t);
  await f.response(summary(1, 0));
  for (const [input, diagnostic] of [
    [omittedFunction, /selective \/\/@ verify/u],
    [omittedFunction.replace('//@ verify', '//@ verify:'), /selective \/\/@ verify/u],
    [omittedMethod, /class declarations/u],
    [escapedMethod, /class declarations/u],
    [omittedMethod.replace('export class', String.raw`export \u{63}lass`), /class declarations/u],
  ] as const) {
    await writeFile(f.file, input);
    const outcome = await f.run();
    assert.equal(outcome.status, 'error');
    assert.equal(outcome.exitCode, null);
    assert.match(outcome.message ?? '', diagnostic);
  }
});

test(
  'real LemmaScript and Dafny verify production contracts and reject mutations or omissions',
  { skip: process.env.SPECIFY_REAL_LEMMASCRIPT !== '1' },
  async (t) => {
    const root = await mkdtemp(join(tmpdir(), 'specify-lemmascript-real-'));
    t.after(() => rm(root, { recursive: true, force: true }));
    const productionFile = 'src/formal/policy-strictness.ts';
    const production = await readFile(productionFile, 'utf8');
    const mutated = production.replace(
      'return invalid || (strict && !skipVerify);',
      'return strict;',
    );
    assert.notEqual(mutated, production);
    const uncontracted = production
      .split('\n')
      .filter((line) => !line.startsWith('//@'))
      .join('\n');
    const cases = [
      ['production', production, 'holds', undefined],
      ['mutation', mutated, 'fails', /failed verification conditions/u],
      ['uncontracted', uncontracted, 'error', /no declaration with a postcondition/u],
      ['selective', omittedFunction, 'error', /selective \/\/@ verify/u],
      ['class', omittedMethod, 'error', /class declarations/u],
      ['escaped-keyword', escapedMethod, 'error', /class declarations/u],
    ] as const;
    for (const [name, input, status, diagnostic] of cases) {
      const file = `${name}.ts`;
      await writeFile(join(root, file), input);
      const result = await runLemmaScript(root, file, 'lsc', 60_000);
      assert.equal(result.status, status, `${name}: ${result.message ?? ''}\n${result.stderr}`);
      if (diagnostic) assert.match(result.message ?? '', diagnostic);
    }
  },
);

test('Policy strictness puts invalid Verify links and strict required failures in the gate verdict', () => {
  for (const strict of [false, true]) {
    for (const skipVerify of [false, true]) {
      assert.equal(verifyFailureBlocksGate(strict, true, skipVerify), true);
    }
    assert.equal(verifyFailureBlocksGate(strict, false, true), false);
    assert.equal(verifyFailureBlocksGate(strict, false, false), strict);
  }
});
