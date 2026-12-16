import assert from 'node:assert/strict';
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { checkReceipt, createReceipt } from './receipt.js';

const reports = ['reports/results.tap'];
const config = { receipt: 'reports/receipt.json', testReports: reports };
const main = 'openspec/specs/orders/spec.md';
const delta = 'openspec/changes/refund/specs/orders/spec.md';

function setup(t: TestContext) {
  const temp = mkdtempSync(join(tmpdir(), 'specify-receipt-'));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'project');
  const write = (file: string, text: string) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  };
  write('formal/specify.json', JSON.stringify(config));
  write('formal/specify.lock', '{}');
  write(main, '### Requirement: Submit\n- Implementation: submit.py\n- Test-source: test.py\n');
  write(
    delta,
    '## MODIFIED Requirements\n### Requirement: Submit\n- Dependency: rules.csv\n- Evidence: refine contract.json reports/observed.json\n',
  );
  write(
    'openspec/changes/archive/old/specs/orders/spec.md',
    '### Requirement: Old\n- Implementation: missing.py',
  );
  for (const file of [
    'submit.py',
    'test.py',
    'rules.csv',
    'contract.json',
    'reports/observed.json',
    ...reports,
  ])
    write(file, 'original');
  return { root, write };
}

test('gate/Evidence receipt binds reports, specs and declared files across active changes', (t) => {
  const { root, write } = setup(t);
  assert.match(checkReceipt(root, reports) ?? '', /receipt.json/);
  const receipt = createReceipt(root);
  write(config.receipt, JSON.stringify(receipt));
  assert.equal(checkReceipt(root, reports), undefined);
  assert.match(checkReceipt(root, []) ?? '', /reports\/results.tap/);
  for (const file of [
    'formal/specify.json',
    'formal/specify.lock',
    main,
    delta,
    'submit.py',
    'test.py',
    'rules.csv',
    'contract.json',
    'reports/observed.json',
    ...reports,
  ]) {
    const before = readFileSync(join(root, file), 'utf8');
    write(file, before + ' ');
    assert.ok(checkReceipt(root, reports)?.includes(file), file);
    write(file, before);
  }
  write(
    'openspec/changes/remove/specs/orders/spec.md',
    '## REMOVED Requirements\n### Requirement: Submit',
  );
  assert.match(checkReceipt(root, reports) ?? '', /changes\/remove/);
  write('formal/specify.json', '{}');
  assert.equal(checkReceipt(root, reports), undefined);
});

test('gate/Evidence receipt rejects malformed data and paths outside the project', (t) => {
  const { root, write } = setup(t);
  const receipt = createReceipt(root);
  for (const text of [
    '{',
    'null',
    '{}',
    JSON.stringify({ ...receipt, version: 2 }),
    JSON.stringify({ ...receipt, files: {} }),
  ]) {
    write(config.receipt, text);
    assert.ok(checkReceipt(root, reports));
  }
  write(config.receipt, JSON.stringify(receipt));
  for (const path of ['../outside', '/outside', 'C:\\outside', '']) {
    write('formal/specify.json', JSON.stringify({ ...config, receipt: path }));
    assert.match(checkReceipt(root, reports) ?? '', /project-relative/);
  }
  write('formal/specify.json', JSON.stringify(config));
  const outside = join(dirname(root), 'outside');
  writeFileSync(outside, 'original');
  unlinkSync(join(root, 'submit.py'));
  symlinkSync(outside, join(root, 'submit.py'));
  assert.match(checkReceipt(root, reports) ?? '', /outside the project/);
  assert.throws(() => createReceipt(root), /outside the project/);
});
