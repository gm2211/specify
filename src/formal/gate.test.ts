import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { runGate, writeLock } from './gate.js';
import { definitionText } from './lock.js';
import { linkedTools, scanSpecMarkdown } from './openspec.js';
import { evaluatePolicy } from './policy.js';
import { formatGate } from './report.js';
import { extractCounterexample } from './trace.js';
import { checkVerifyLinks, parseTestReport } from './verify.js';

/** A fake quint: properties named `broken*` have a counterexample unless the module is `Fixed`. */
const fakeQuint = `#!${process.execPath}
const args = process.argv.slice(2);
const property = args[args.findIndex((a) => a === '--invariant' || a === '--temporal') + 1];
const main = args[args.indexOf('--main') + 1];
if (property.startsWith('broken') || main === 'Before') {
  console.log('Error: Invariant q_inv is violated.\\nState 1: <Initial predicate>\\ncount = 0\\n\\nState 2: <undo>\\ncount = -1\\n\\n8 states generated\\n[violation] Found an issue');
  process.exit(1);
}
console.log('[ok] No violation found');
`;

const MODEL = `module Counter {
  var count: int
  // Safety.
  val safe = count >= 0

  val other = true
}
module Before {
  var count: int
  val safe = count >= 0
}
`;

const LINKED = [
  '- Formal: quint formal/Counter.qnt safe main=Counter',
  '- Formal: quint formal/Counter.qnt safe main=Before expect=fails',
  '- Verify: test counter/Never negative',
];

function spec(first: string[], second: string[] = ['- Formal: none (pure output)']): string {
  return [
    '## Requirements',
    '',
    '### Requirement: Never negative',
    'The counter SHALL stay nonnegative.',
    '',
    ...first,
    '',
    '#### Scenario: Increment',
    '- **WHEN** incremented',
    '- **THEN** it is not negative',
    '',
    '### Requirement: Prints',
    'The counter SHALL print.',
    '',
    ...second,
    '',
  ].join('\n');
}

const JUNIT = `<?xml version="1.0"?>
<testsuites>
  <testcase name="counter/Never negative: replays traces" time="0.1" classname="test"/>
  <testcase name="skipped &amp; ignored" classname="test"><skipped/></testcase>
  <testcase name="red one" classname="test"><failure message="boom">x</failure></testcase>
</testsuites>`;

interface Project {
  root: string;
  quint: string;
  write: (file: string, text: string) => void;
  git: (...args: string[]) => void;
}

async function withProject(run: (project: Project) => Promise<void>): Promise<void> {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-gate-'));
  const write = (file: string, text: string): void => {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), text);
  };
  const git = (...args: string[]): void => {
    const result = spawnSync(
      'git',
      [
        '-C',
        root,
        '-c',
        'user.name=t',
        '-c',
        'user.email=t@example.com',
        '-c',
        'commit.gpgsign=false',
        ...args,
      ],
      { encoding: 'utf8' },
    );
    assert.equal(result.status, 0, result.stderr);
  };
  try {
    write('openspec/specs/counter/spec.md', spec(LINKED));
    write('formal/Counter.qnt', MODEL);
    write('formal/specify.json', JSON.stringify({ policy: 'strict', testReports: ['junit.xml'] }));
    write('junit.xml', JUNIT);
    const quint = path.join(root, 'quint-fixture');
    fs.writeFileSync(quint, fakeQuint, { mode: 0o700 });
    await run({ root, quint, write, git });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
}

test('policy: unlinked, waived with links, no before model and no Verify line are findings', () => {
  const scan = scanSpecMarkdown(
    spec(['- Formal: quint formal/Counter.qnt safe', '- Formal: none (why)'], []),
    'counter',
    'spec.md',
  );
  assert.deepEqual(
    evaluatePolicy(scan).map((finding) => [finding.rule, finding.requirementId]),
    [
      ['waived-with-links', 'counter/Never negative'],
      ['no-before', 'counter/Never negative'],
      ['no-verify', 'counter/Never negative'],
      ['unlinked', 'counter/Prints'],
    ],
  );
  assert.deepEqual(evaluatePolicy(scanSpecMarkdown(spec(LINKED), 'counter', 'spec.md')), []);
  const lean = scanSpecMarkdown(
    spec(['- Formal: lean formal/C.lean C.t', '- Verify: test "x"']),
    'counter',
    'spec.md',
  );
  assert.deepEqual(evaluatePolicy(lean), [], 'a Lean theorem needs no before model');
});

test('waivers need a reason, and Verify lines need a test name and a requirement', () => {
  const scan = scanSpecMarkdown(
    spec(['- Formal: none', '- Verify: suite x', '- Verify: test "quoted name"']),
    'counter',
    'spec.md',
  );
  assert.match(scan.references[0].error ?? '', /needs a reason/);
  assert.deepEqual(
    scan.verifies.map((verify) => verify.test ?? verify.error),
    ['Expected "Verify: test <test name>"', 'quoted name'],
  );
  assert.deepEqual(
    scan.waivers.map((waiver) => waiver.reason),
    ['pure output'],
  );
  const stray = scanSpecMarkdown('- Verify: test x\n', 'counter', 'spec.md');
  assert.match(stray.verifies[0].error ?? '', /not under/);
});

test('test reports: JUnit and TAP cases, and how a Verify link is judged', () => {
  const junit = parseTestReport(JUNIT);
  assert.deepEqual(
    junit.map((entry) => entry.status),
    ['passed', 'skipped', 'failed'],
  );
  assert.equal(junit[1].name, 'test skipped & ignored');
  const tap = parseTestReport(
    'TAP version 13\nok 1 - alpha\nnot ok 2 - beta\nok 3 - gamma # SKIP later\n',
  );
  assert.deepEqual(tap, [
    { name: 'alpha', status: 'passed' },
    { name: 'beta', status: 'failed' },
    { name: 'gamma', status: 'skipped' },
  ]);
  const source = { file: 'spec.md', line: 1, text: '' };
  const link = (name: string) => ({ requirementId: 'r', source, test: name });
  const statuses = (cases: ReturnType<typeof parseTestReport> | undefined) =>
    checkVerifyLinks(
      [link('Never negative'), link('ignored'), link('red'), link('absent'), link('e')],
      cases,
    ).map((result) => result.status);
  assert.deepEqual(statuses(junit), ['passed', 'skipped', 'failed', 'missing', 'failed']);
  assert.deepEqual(
    statuses(undefined),
    Array.from({ length: 5 }, () => 'no-report'),
  );
});

test('counterexample traces are extracted from TLC and simulator output', () => {
  const tlc =
    'Error: Invariant q_inv is violated.\nState 1: <Initial predicate>\ncount = 0\n\nState 2: <undo>\ncount = -1\n\n8 states generated, 5 distinct\n[violation] Found an issue';
  assert.equal(
    extractCounterexample(tlc),
    'State 1: <Initial predicate>\ncount = 0\n\nState 2: <undo>\ncount = -1',
  );
  assert.equal(
    extractCounterexample('[State 0] { count: 0 }\n[State 1] { count: -1 }\n[violation] Found'),
    '[State 0] { count: 0 }\n[State 1] { count: -1 }',
  );
  assert.equal(extractCounterexample('[ok] No violation found'), undefined);
});

test('definitionText finds the linked property inside its module', () => {
  const check = {
    tool: 'quint',
    file: 'f.qnt',
    property: 'safe',
    kind: 'invariant',
    mode: 'verify',
    backend: 'tlc',
    expect: 'holds',
  } as const;
  assert.equal(definitionText(MODEL, { ...check, main: 'Before' }), 'val safe = count >= 0');
  assert.equal(definitionText(MODEL, { ...check, property: 'absent' }), undefined);
  const lean = 'theorem t (n : Nat) :\n  n + 0 = n := by simp\n';
  assert.equal(
    definitionText(lean, { tool: 'lean', file: 'C.lean', property: 'C.t', expect: 'holds' }),
    lean,
  );
});

test('strict gate: opens when every link, before model, test and the lock are in place', async () => {
  await withProject(async ({ root, quint }) => {
    const unlocked = await runGate({ root, quintBin: quint });
    assert.equal(unlocked.valid, false);
    assert.match(unlocked.failures.join('\n'), /specify\.lock is missing/);

    assert.equal(writeLock(root).changed, true);
    assert.equal(writeLock(root).changed, false);
    const gate = await runGate({ root, quintBin: quint });
    assert.equal(gate.valid, true, JSON.stringify(gate.failures));
    assert.deepEqual(gate.matrix, [
      { requirementId: 'counter/Never negative', model: '1/1 ✓', before: '1/1 ✓', test: '1/1 ✓' },
      { requirementId: 'counter/Prints', model: 'waived', before: '-', test: '-' },
    ]);
    assert.match(
      formatGate(gate),
      /Gate open: 2\/2 checks as expected, 2 reused from the cache, 1 waived, policy strict/,
    );
  });
});

test('strict gate: closes on policy findings, a red check with its trace, and missing test results', async () => {
  await withProject(async ({ root, quint, write }) => {
    write(
      'openspec/specs/counter/spec.md',
      spec(['- Formal: quint formal/Counter.qnt brokenSafe', '- Verify: test nothing matches'], []),
    );
    writeLock(root);
    const gate = await runGate({ root, quintBin: quint });
    assert.equal(gate.valid, false);
    const text = formatGate(gate);
    assert.match(text, /State 2: <undo>\n\s+count = -1/);
    assert.match(text, /counter\/Prints: no Formal link and no waiver/);
    assert.match(text, /brokenSafe has no expect=fails link/);
    assert.match(text, /test "nothing matches" is missing/);

    const lenient = await runGate({ root, quintBin: quint, policy: 'warn', skipVerify: true });
    assert.deepEqual(lenient.failures.length, 1, 'only the red check fails under warn');
    assert.ok(lenient.warnings.length >= 2);

    fs.rmSync(path.join(root, 'junit.xml'));
    const noReport = await runGate({ root, quintBin: quint });
    assert.match(noReport.failures.join('\n'), /no test report found/);
  });
});

test('warn is the default policy, and a project with requirements but no links still fails', async () => {
  await withProject(async ({ root, quint, write }) => {
    fs.rmSync(path.join(root, 'formal', 'specify.json'));
    const gate = await runGate({ root, quintBin: quint });
    assert.equal(gate.policy, 'warn');
    assert.equal(gate.valid, true);
    assert.match(gate.warnings.join('\n'), /specify\.lock is missing/);

    write('openspec/specs/counter/spec.md', spec([], []));
    const empty = await runGate({ root, quintBin: quint });
    assert.equal(empty.valid, false);
    assert.match(empty.failures.join('\n'), /No Formal lines or waivers/);

    write('formal/specify.json', '{"policy":"loose"}');
    await assert.rejects(runGate({ root }), /policy must be/);
  });
});

test('drift lock: weakening against the base ref fails unless a change proposal names the requirement', async () => {
  await withProject(async ({ root, quint, write, git }) => {
    writeLock(root);
    git('init', '-q');
    git('add', '-A');
    git('commit', '-q', '-m', 'base');

    // Flip the before model's expectation and edit the property, then relock.
    write(
      'openspec/specs/counter/spec.md',
      spec([LINKED[0], '- Formal: quint formal/Counter.qnt safe main=Before', LINKED[2]]),
    );
    write('formal/Counter.qnt', MODEL.replace('val safe = count >= 0\n\n', 'val safe = true\n\n'));
    const stale = await runGate({ root, quintBin: quint });
    assert.equal(stale.lock.status, 'stale');
    writeLock(root);
    const weakened = await runGate({ root, quintBin: quint });
    assert.equal(weakened.lock.status, 'ok');
    assert.deepEqual(
      weakened.lock.weakenings.map((weakening) => [weakening.kind, weakening.covered]),
      [
        ['expect-flipped', false],
        ['definition-changed', false],
      ],
    );
    assert.match(
      weakened.failures.join('\n'),
      /expect-flipped without an OpenSpec change proposal/,
    );

    // Committing does not launder it: CI compares with the base branch.
    git('branch', 'base');
    git('add', '-A');
    git('commit', '-q', '-m', 'weaken');
    const committed = await runGate({ root, quintBin: quint });
    assert.equal(committed.lock.weakenings.length, 0);
    const againstBase = await runGate({ root, quintBin: quint, base: 'base' });
    assert.equal(againstBase.lock.weakenings.length, 2);

    write(
      'openspec/changes/relax/specs/counter/spec.md',
      '## MODIFIED Requirements\n\n### Requirement: Never negative\nThe counter SHALL stay nonnegative.\n\n- Formal: none (relaxed)\n',
    );
    const covered = await runGate({ root, quintBin: quint, base: 'base' });
    assert.ok(covered.lock.weakenings.every((weakening) => weakening.covered));
    assert.doesNotMatch(covered.failures.join('\n'), /change proposal/);

    // Dropping the links for a waiver is also a weakening.
    fs.rmSync(path.join(root, 'openspec', 'changes'), { recursive: true });
    write('openspec/specs/counter/spec.md', spec(['- Formal: none (trust me)']));
    writeLock(root);
    const waived = await runGate({ root, quintBin: quint, base: 'base' });
    assert.deepEqual(
      waived.lock.weakenings.map((weakening) => weakening.kind),
      ['waived'],
    );
  });
});

test('active changes are checked, and --changed runs only links whose spec or model changed', async () => {
  await withProject(async ({ root, quint, write, git }) => {
    writeLock(root);
    git('init', '-q');
    git('add', '-A');
    git('commit', '-q', '-m', 'base');
    const quiet = await runGate({ root, quintBin: quint, changed: true });
    assert.equal(quiet.valid, true, JSON.stringify(quiet.failures));
    assert.deepEqual([quiet.totals.checks, quiet.skippedChecks], [0, 2]);

    write(
      'openspec/changes/add-cap/specs/counter/spec.md',
      '## ADDED Requirements\n\n### Requirement: Capped\nThe counter SHALL stop.\n\n- Formal: quint formal/Counter.qnt brokenCap\n',
    );
    const pending = await runGate({ root, quintBin: quint, changed: true });
    assert.deepEqual(
      pending.results.map((result) => [result.requirementId, result.change, result.ok]),
      [['counter/Capped', 'add-cap', false]],
    );
    assert.equal(pending.skippedChecks, 2);
    assert.match(
      pending.failures.join('\n'),
      /counter\/Capped \(change add-cap\): brokenCap has no/,
    );

    const all = await runGate({ root, quintBin: quint });
    assert.equal(all.totals.checks, 3);
  });
});

test('hooks tolerate a missing tool but nothing else', async () => {
  await withProject(async ({ root }) => {
    writeLock(root);
    const missing = path.join(root, 'no-such-quint');
    const strict = await runGate({ root, quintBin: missing });
    assert.equal(strict.valid, false);
    const hook = await runGate({ root, quintBin: missing, tolerateUnavailable: true });
    assert.equal(hook.valid, true, JSON.stringify(hook.failures));
    assert.equal(hook.warnings.length, 2);
  });
});

test('definitionText takes the whole definition, past blank lines, up to the next declaration', () => {
  const check = {
    tool: 'quint',
    file: 'f.qnt',
    property: 'safe',
    kind: 'invariant',
    mode: 'verify',
    backend: 'tlc',
    expect: 'holds',
  } as const;
  const model = [
    'module M {',
    '  var n: int',
    '  val safe = n >= 0 and',
    '',
    '    // second paragraph',
    '    n < 10',
    '',
    '    and n != 5',
    '',
    '  // about other',
    '  val other = true',
    '  def nested = {',
    '    val inner = 1',
    '',
    '    inner + 1',
    '  }',
    '}',
  ].join('\n');
  assert.equal(
    definitionText(model, check),
    'val safe = n >= 0 and // second paragraph n < 10 and n != 5',
  );
  assert.equal(
    definitionText(model, { ...check, property: 'nested' }),
    'def nested = { val inner = 1 inner + 1 }',
    'a nested val and a blank line inside a block stay part of the definition',
  );
  const edited = model.replace('and n != 5', 'and n != 6');
  assert.notEqual(
    definitionText(edited, check),
    definitionText(model, check),
    'an edit in a later paragraph changes the hash input',
  );
  assert.equal(definitionText(model, { ...check, property: 'other' }), 'val other = true');
});

test('gate cache: reuses passing checks, re-runs after a model edit, honours noCache', async () => {
  await withProject(async ({ root, quint, write, git }) => {
    git('init', '-q');
    const first = await runGate({ root, quintBin: quint, skipVerify: true });
    assert.equal(first.cachedChecks, 0);
    assert.ok(fs.existsSync(path.join(root, '.specify/cache/gate/.gitignore')));

    const second = await runGate({ root, quintBin: quint, skipVerify: true });
    assert.equal(second.cachedChecks, 2);
    assert.ok(second.results.every((result) => result.cached && result.ok));
    assert.deepEqual(
      second.results.map((r) => [r.requirementId, r.ok]),
      first.results.map((r) => [r.requirementId, r.ok]),
    );
    assert.match(formatGate(second), /2 reused from the cache/);

    const bypass = await runGate({ root, quintBin: quint, skipVerify: true, noCache: true });
    assert.equal(bypass.cachedChecks, 0);

    write('formal/Counter.qnt', `${MODEL}\n// edited\n`);
    const edited = await runGate({ root, quintBin: quint, skipVerify: true });
    assert.equal(edited.cachedChecks, 0, 'a changed model file invalidates the cache');

    // A different tool version is a different key.
    const other = path.join(root, 'quint-v2');
    fs.writeFileSync(
      other,
      fakeQuint.replace(
        'const args',
        "if (process.argv[2] === '--version') { console.log('9.9'); process.exit(0); }\nconst args",
      ),
      { mode: 0o700 },
    );
    const upgraded = await runGate({ root, quintBin: other, skipVerify: true });
    assert.equal(upgraded.cachedChecks, 0);
  });
});

test('gate cache: failures are never cached and checks run concurrently in order', async () => {
  await withProject(async ({ root, quint, write }) => {
    write('formal/Counter.qnt', MODEL.replace('val other = true', 'val broken = false'));
    write(
      'openspec/specs/counter/spec.md',
      spec([
        '- Formal: quint formal/Counter.qnt safe main=Counter',
        '- Formal: quint formal/Counter.qnt broken main=Counter',
        '- Formal: quint formal/Counter.qnt safe main=Before expect=fails',
      ]),
    );
    await runGate({ root, quintBin: quint, skipVerify: true });
    const again = await runGate({ root, quintBin: quint, skipVerify: true, jobs: 3 });
    assert.equal(again.cachedChecks, 2, 'the failing check was re-run');
    assert.deepEqual(
      again.results.map((result) => [result.check?.property, result.ok]),
      [
        ['safe', true],
        ['broken', false],
        ['safe', true],
      ],
    );
  });
});

test('language-independent gate discovers only linked tools, including active changes', async () => {
  await withProject(async ({ root, write, quint }) => {
    write('counter.py', 'def increment(n): return n + 1\n');
    write('openspec/specs/counter/spec.md', spec([...LINKED, '~~~', '- Formal: ael .ael', '~~~']));
    writeLock(root);
    assert.deepEqual(linkedTools(root), ['quint']);
    const missing = path.join(root, 'missing');
    const options = { root, quintBin: quint, verusBin: missing, leanBin: missing, aelBin: missing };
    const initial = await runGate(options);
    assert.equal(initial.valid, true);
    write(
      'openspec/changes/archive/old/specs/counter/spec.md',
      spec(['- Formal: lean old.lean X']),
    );
    write(
      'openspec/changes/new/specs/counter/spec.md',
      spec(['- Formal: `ael .ael`', '- Verify: test counter/Never negative']),
    );
    assert.deepEqual(linkedTools(root), ['ael', 'quint']);
    const changed = await runGate(options);
    assert.equal(changed.valid, false);
    assert.equal(changed.results.at(-1)?.outcome.evidence, 'architecture');
    assert.equal(changed.results.at(-1)?.change, 'new');
  });
});

test('code and architecture are gated on every run and locked separately from models', async () => {
  await withProject(async ({ root, write, git }) => {
    write(
      'openspec/specs/counter/spec.md',
      spec([
        '- Formal: verus counter.rs',
        '- Formal: ael .ael',
        '- Verify: test counter/Never negative',
      ]),
    );
    write('counter.rs', 'fn counter() {}');
    write('.ael/kcl.mod', '[package]\nname = "counter"');
    write('.ael/nested/rule.k', 'rule = 1');
    const bin = path.join(root, 'provider');
    const ael = {
      status: 'evaluated',
      strict: true,
      entities: 1,
      diagnostics: [],
      phases: {
        spec_compile: 'ran',
        static_graph: 'ran',
        code_boundaries: 'ran',
        drift_and_pins: 'ran',
      },
    };
    const verus = {
      'verification-results': {
        'encountered-error': false,
        'encountered-vir-error': false,
        success: true,
        verified: 1,
        errors: 0,
        'is-verifying-entire-crate': true,
      },
    };
    write(
      'provider',
      `#!${process.execPath}
console.log(JSON.stringify(process.argv[2] === 'check' ? ${JSON.stringify(ael)} : ${JSON.stringify(verus)}));`,
    );
    fs.chmodSync(bin, 0o700);
    const options = { root, verusBin: bin, aelBin: bin, changed: true };
    writeLock(root);
    git('init', '-q');
    git('add', '.');
    git('commit', '-qm', 'base');
    write('.ael/.gen/internal.k', 'generated = 1');
    for (let n = 0; n < 2; n++) {
      const summary = await runGate(options);
      assert.equal(summary.valid, true, formatGate(summary));
      assert.equal(summary.scope, 'linked-checks-only');
      assert.equal(summary.cachedChecks, 0);
      assert.deepEqual(
        summary.results.map((r) => r.outcome.evidence),
        ['rust-verification', 'architecture'],
      );
      assert.equal(summary.matrix[0].model, '-');
      assert.match(formatGate(summary), /Verus \(Rust\).*AEL \(architecture\)/);
    }
    write('counter.rs', 'fn counter() -> bool { false }');
    write('.ael/nested/rule.k', 'rule = 2');
    const stale = await runGate(options);
    assert.equal(stale.lock.status, 'stale');
    writeLock(root);
    const relocked = await runGate(options);
    assert.equal(relocked.valid, false);
    assert.deepEqual(
      relocked.lock.weakenings.map((w) => w.detail),
      ['ael .ael: the property text changed', 'verus counter.rs: the property text changed'],
    );
  });
});

test('test reports alone gate a project without implying model verification', async () => {
  await withProject(async ({ root, write }) => {
    write(
      'openspec/specs/counter/spec.md',
      spec(['- Formal: none (Python output)', '- Verify: test counter/Never negative']),
    );
    writeLock(root);
    const gate = await runGate({ root });
    assert.equal(gate.valid, true);
    assert.equal(gate.scope, 'test-reports-only');
    assert.match(formatGate(gate), /No model, Rust or architecture check ran/);
    write('junit.xml', '<testcase name="counter/Never negative"><failure/></testcase>');
    const failed = await runGate({ root });
    assert.equal(failed.valid, false);
  });
});

test('formal-check/Approved theorem comparison locks meaning and checks the separate witness', async () => {
  await withProject(async ({ root, write }) => {
    const link = '- Formal: lean Proof.lean V.correct';
    const requirements = (line: string) =>
      write(
        'openspec/specs/counter/spec.md',
        spec([line, '- Verify: test counter/Never negative']),
      );
    const good = 'def valid : Prop := True\ntheorem V.correct : valid → True := fun _ => trivial\n';
    const vacuous = good.replace(':= True', ':= False');
    requirements(link);
    write('Proof.lean', good);
    writeLock(root);
    write('Proof.lean', vacuous);
    assert.equal(writeLock(root).changed, true, 'theorem unchanged but predicate edited');
    requirements(link + ' challenge=Approved.lean witness=V.example');
    write('lean-toolchain', 'leanprover/lean4:v4.35.0');
    write('lakefile.lean', 'this project file must not be copied');
    write('Approved.lean', good);
    write('Proof.lean', good);
    writeLock(root);
    write(
      'lake',
      '#!' +
        process.execPath +
        `
 const fs=require('node:fs');
 if(fs.existsSync('lakefile.lean')||fs.readFileSync('lean-toolchain','utf8')!=='leanprover/lean4:v4.35.0') process.exit(4);
 const config=JSON.parse(fs.readFileSync('comparator.json','utf8'));
 if(process.argv[2]!=='comparator'||config.theorem_names.join(',')!=='V.correct,V.example') process.exit(2);
 if(fs.existsSync('Challenge.lean')||fs.existsSync('Solution.lean'))process.exit(5);
 if(!fs.readFileSync(config.challenge_module+'.lean','utf8').includes('True'))process.exit(3);
 if(fs.readFileSync(config.solution_module+'.lean','utf8').includes('False'))process.exit(1);
 console.log('Your solution is okay!');`,
    );
    fs.chmodSync(path.join(root, 'lake'), 0o700);
    const options = { root, lakeBin: './lake' };
    const accepted = await runGate(options);
    assert.equal(accepted.valid, true, formatGate(accepted));
    write('Proof.lean', vacuous);
    const drift = await runGate(options);
    assert.equal(drift.valid, false);
    assert.equal(drift.cachedChecks, 0);
    assert.equal(drift.results[0].outcome.evidence, 'lean-comparison');
    assert.equal(
      writeLock(root).changed,
      false,
      'candidate is checked against the locked challenge',
    );
    write('Approved.lean', vacuous);
    assert.equal(writeLock(root).changed, true);
  });
});

test('formal-check/Mutation controls reject broken baselines, stale edits, invalid code and surviving mutants', async () => {
  await withProject(async ({ root, write }) => {
    write(
      'openspec/specs/counter/spec.md',
      spec([
        '- Formal: verus src.rs mutation=recipe.json',
        '- Verify: test counter/Never negative',
      ]),
    );
    write(
      'verus',
      '#!' +
        process.execPath +
        `
 const source=require('node:fs').readFileSync(process.argv[2],'utf8');
 if(source==='invalid')process.exit(1);
 const failed=source.includes('broken');
 console.log(JSON.stringify({'verification-results':{success:!failed,verified:failed?0:1,errors:failed?1:0,'encountered-error':failed,'encountered-vir-error':false,'is-verifying-entire-crate':true}}));
 process.exitCode=failed?1:0;`,
    );
    const bin = path.join(root, 'verus');
    fs.chmodSync(bin, 0o700);
    for (const [source, to, status] of [
      ['guard', 'broken', 'fails'],
      ['guard', 'ok', 'holds'],
      ['guard', 'invalid', 'error'],
      ['broken guard', 'broken', 'error'],
      ['guard guard', 'broken', 'error'],
      ['absent', 'broken', 'error'],
      ['guard', 'guard', 'error'],
    ]) {
      write('src.rs', source);
      write('recipe.json', JSON.stringify({ from: 'guard', to }));
      writeLock(root);
      const gate = await runGate({ root, verusBin: bin });
      assert.equal(gate.results[0].outcome.status, status, source + ' -> ' + to);
      assert.equal(gate.valid, status === 'fails');
      assert.equal(fs.readFileSync(path.join(root, 'src.rs'), 'utf8'), source);
    }
  });
});
