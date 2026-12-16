import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { guide } from './guide.js';

test('feature-design/Agent guidance inventories safely and explains design workflow', (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'specify-guide-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.mkdirSync(path.join(root, 'src'), { recursive: true });
  fs.mkdirSync(path.join(root, 'node_modules', 'pkg'), { recursive: true });
  fs.writeFileSync(path.join(root, 'src', 'main.ts'), '');
  fs.writeFileSync(path.join(root, 'package.json'), '{}');
  fs.writeFileSync(path.join(root, 'node_modules', 'pkg', 'package.json'), '{}');
  fs.symlinkSync(os.tmpdir(), path.join(root, 'external'), 'dir');
  let output = '';
  const write = process.stdout.write;
  process.stdout.write = ((chunk: string | Uint8Array) => {
    output += chunk.toString();
    return true;
  }) as typeof process.stdout.write;
  try {
    assert.equal(guide({ root, workflow: 'design' }, { outputFormat: 'text', quiet: false }), 0);
  } finally {
    process.stdout.write = write;
  }
  assert.match(output, /specify design --area/);
  assert.match(output, /explicit decisions distinct/);
  assert.match(output, /src\/main.ts/);
  assert.doesNotMatch(output, /node_modules|external/);
});

test('feature-design/Agent guidance provides machine readable workflows and unknown root state', () => {
  let output = '';
  const write = process.stdout.write;
  process.stdout.write = ((chunk: string | Uint8Array) => {
    output += chunk.toString();
    return true;
  }) as typeof process.stdout.write;
  try {
    guide(
      { root: path.join(os.tmpdir(), 'missing-specify-guide'), workflow: 'investigate' },
      { outputFormat: 'json', quiet: false },
    );
  } finally {
    process.stdout.write = write;
  }
  const report = JSON.parse(output);
  assert.equal(report.inventoryStatus, 'unknown: root is unavailable');
  assert.ok(report.workflows.includes('reconcile'));
  assert.match(report.guidance[0], /Reproduce/);
});
