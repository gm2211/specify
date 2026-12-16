import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { createAudit } from '../../formal/audit.js';

const requirement = 'clamp/Clamp preserves the range';
const claim = 'The result SHALL be between zero and ten.';
const scenario = '#### Scenario: Above the ceiling\n\n- **THEN** the result is ten.';
const specPath = 'openspec/specs/clamp/spec.md';
const source = 'src/clamp.ts';
const model = 'formal/Clamp.lean';
const challenge = 'formal/Approved.lean';
const mutation = 'formal/Mutation.json';
const dafnyFile = 'formal/Clamp.dfy';

function fixture(t: test.TestContext) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-test-audit-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const files = {
    [specPath]: `# Clamp

## Requirements

### Requirement: Clamp preserves the range

${claim}

- Formal: lean ${model} Clamp.range challenge=${challenge}
- Formal: quint formal/Before.qnt range expect=fails
- Formal: verus formal/Clamp.rs mutation=${mutation}
- Verify: test clamp/limits

${scenario}

\`\`\`markdown
### Requirement: This is a fenced example
\`\`\`

### Requirement: Unlinked behavior

An unlinked requirement remains visible.

## Other section

This belongs outside the requirement.
`,
    [source]: 'export const clamp = (x: number) => Math.max(0, x);\n',
    [model]: 'theorem Clamp.range (x : Nat) : 0 ≤ x := Nat.zero_le x\n',
    [challenge]: 'theorem approved (x : Nat) : 0 ≤ x := Nat.zero_le x\n',
    [mutation]: '{ "source": "formal/Clamp.rs" }\n',
    [dafnyFile]: 'lemma LowerBound(x: int)\n  ensures 0 <= (if x < 0 then 0 else x)\n{\n}\n',
  };
  for (const [relative, text] of Object.entries(files)) {
    const filename = path.join(root, relative);
    fs.mkdirSync(path.dirname(filename), { recursive: true });
    fs.writeFileSync(filename, text);
  }
  return { root, files };
}

test('agent-audit/Advisory handoff grounds the code-proof brief and ClaimCheck mapping', (t) => {
  const { root, files } = fixture(t);
  const report = createAudit({ root, requirement, file: source, lane: 'breeze', semantics: 'wp' });
  const [selected] = report.requirements;
  assert.equal(report.mode, 'advisory');
  assert.equal(selected.requirementId, requirement);
  assert.equal(selected.source.file, specPath);
  assert.equal(selected.source.line, 5);
  assert.ok(selected.text.startsWith(claim));
  assert.ok(selected.text.includes(scenario));
  assert.ok(selected.text.includes('This is a fenced example'));
  assert.ok(!selected.text.includes('Formal: lean'));
  assert.ok(!selected.text.includes('Verify: test'));
  assert.ok(!selected.text.includes('An unlinked requirement'));
  assert.equal(selected.formal[0].check?.property, 'Clamp.range');
  assert.deepEqual(selected.formal[0].artifact, {
    file: model,
    status: 'file',
    sha256: createHash('sha256').update(files[model]).digest('hex'),
  });
  assert.deepEqual(selected.formal[1].artifact, {
    file: 'formal/Before.qnt',
    status: 'unreadable',
  });
  assert.deepEqual(selected.formal[0].challenge, {
    file: challenge,
    status: 'file',
    sha256: createHash('sha256').update(files[challenge]).digest('hex'),
  });
  assert.deepEqual(selected.formal[2].mutation, {
    file: mutation,
    status: 'file',
    sha256: createHash('sha256').update(files[mutation]).digest('hex'),
  });
  assert.equal(selected.tests[0].test, 'clamp/limits');

  assert.deepEqual(report.source, {
    file: source,
    status: 'file',
    sha256: createHash('sha256').update(files[source]).digest('hex'),
  });
  assert.equal(report.codeProof.status, 'prepared');
  assert.deepEqual(report.codeProof.preflightArgv, [
    'bash',
    'scripts/preflight.sh',
    '--lane',
    'breeze',
    '--semantics',
    'wp',
    path.join(fs.realpathSync(root), source),
  ]);
  assert.match(report.codeProof.prompt, /INPUT\.md.*LEDGER\.md/);
  assert.match(report.codeProof.prompt, /expected failure, negative control/);
  assert.match(report.codeProof.prompt, /authorized isolated harness on unchanged original code/);
  assert.match(report.codeProof.prompt, /observed violation/);
  assert.match(report.englishAudit[0], /Withhold the English requirement/);

  const claimcheck = createAudit({
    root,
    requirement,
    file: dafnyFile,
    lemma: 'LowerBound',
  }).claimcheck;
  assert.equal(claimcheck.status, 'prepared');
  if (claimcheck.status === 'prepared') {
    assert.deepEqual(claimcheck.mapping, [{ requirement: selected.text, lemmaName: 'LowerBound' }]);
    assert.deepEqual(claimcheck.argv, [
      'claimcheck',
      '--mapping',
      'claimcheck-mapping.json',
      '--dfy',
      dafnyFile,
      '--json',
    ]);
  }
});

test('agent-audit keeps unlinked requirements and needs explicit choices before preflight', (t) => {
  const { root } = fixture(t);
  const report = createAudit({ root });
  assert.equal(report.claimcheck.status, 'input-needed');
  assert.equal(report.codeProof.status, 'choose-lane');
  assert.equal(report.codeProof.preflightArgv, undefined);
  assert.deepEqual(
    report.requirements.map((item) => item.requirementId),
    [requirement, 'clamp/Unlinked behavior'],
  );
  assert.equal(report.requirements[1].text, 'An unlinked requirement remains visible.');
  assert.equal(
    createAudit({ root, file: source, lane: 'breeze' }).codeProof.status,
    'choose-semantics',
  );
  const flight = createAudit({ root, file: source, lane: 'flight' }).codeProof;
  assert.equal(flight.status, 'prepared');
  assert.match(flight.prompt, /property-approval/);
  assert.deepEqual(flight.preflightArgv?.slice(0, 4), [
    'bash',
    'scripts/preflight.sh',
    '--lane',
    'flight',
  ]);
});

test('agent-audit rejects missing requirements, wrong adapter inputs, and files outside the root', (t) => {
  const { root } = fixture(t);
  assert.throws(() => createAudit({ root, requirement: 'No such claim' }), /Unknown OpenSpec/);
  assert.throws(
    () => createAudit({ root, file: source, lane: 'flight', semantics: 'wp' }),
    /requires --lane breeze/,
  );
  assert.throws(
    () => createAudit({ root, requirement, file: source, lemma: 'LowerBound' }),
    /\.dfy --file/,
  );
  assert.throws(
    () => createAudit({ root, requirement, file: dafnyFile, lemma: 'Missing' }),
    /No Dafny lemma or method/,
  );
  assert.throws(() => createAudit({ root, file: '../unrelated.ts' }), /project-relative file/);
  const outside = fixture(t);
  fs.symlinkSync(outside.root, path.join(root, 'outside'), 'dir');
  assert.throws(() => createAudit({ root, file: `outside/${source}` }), /project-relative file/);
});
