import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { parseFixes } from './inventory-candidates.js';
import { formatInventory, inventory, isProductionSource } from './inventory.js';

function fixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'specify-discovery-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  function put(file: string, content = '') {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), content);
  }
  return { root, put };
}

test('discovery leaves new and scaffold-only projects empty', (t) => {
  const { root, put } = fixture(t);
  const empty = inventory(root);
  assert.equal(empty.maturity, 'empty');
  assert.deepEqual(readdirSync(root), []);
  assert.match(formatInventory(empty), /intended behavior/);
  put('specify', '#!/bin/sh');
  put('AGENTS.md');
  put('.agents/skills/specify/SKILL.md');
  put('.github/workflows/specify.yml');
  put('formal/specify.json');
  put('formal/specify.lock');
  const fresh = inventory(root);
  assert.equal(fresh.existing, false);
  assert.deepEqual(fresh.ci, ['.github/workflows/specify.yml']);
});

test('discovery ranks inferred properties and distinguishes evidence across subsystems', (t) => {
  const { root, put } = fixture(t);
  put('internal/billing/calc/pyproject.toml');
  put('internal/billing/calc/main.py', 'def add(rows):\n    if len(rows) == 0:\n        return 0');
  put('internal/billing/calc/tests/unit/test_total.py', 'def test_total():\n    assert 1 == 1');
  put('internal/billing/calc/reports/junit.xml', '<testsuite/>');
  put('internal/billing/calc/docs/adr/003-currency.md');
  put('internal/billing/calc/openapi.yaml');
  put('services/bank/Cargo.toml');
  put('services/bank/src/lib.rs', 'verus! {\n  requires n >= 0\n}');
  put('services/bank/model/Before.tla');
  put('packages/web/src/extra.xyzlang', 'if x != null');
  put('.github/workflows/test.yaml');
  put('openspec/specs/money/spec.md');
  const before = readdirSync(root, { recursive: true });
  const inv = inventory(root);
  assert.deepEqual(inventory(root), inv);
  assert.deepEqual(readdirSync(root, { recursive: true }), before);
  assert.equal(inv.existing, true);
  assert.equal(inv.maturity, 'mixed');
  assert.deepEqual(inv.languages, ['Python', 'Rust', 'TLA+', 'xyzlang']);
  assert.deepEqual(inv.entryPoints, ['internal/billing/calc/main.py']);
  assert.deepEqual(inv.decisions, ['internal/billing/calc/docs/adr/003-currency.md']);
  assert.deepEqual(inv.specs, [
    'internal/billing/calc/openapi.yaml',
    'openspec/specs/money/spec.md',
  ]);
  assert.deepEqual(inv.reports, ['internal/billing/calc/reports/junit.xml']);
  assert.deepEqual(inv.proofs, ['services/bank/model/Before.tla', 'services/bank/src/lib.rs']);
  assert.equal(inv.subsystems.find((s) => s.path === 'internal/billing/calc')?.maturity, 'tested');
  assert.equal(inv.subsystems.find((s) => s.path === 'services/bank')?.maturity, 'formal');
  const web = inv.subsystems.find((s) => s.path === 'packages/web');
  assert.equal(web?.maturity, 'unverified');
  assert.ok(web.gaps.some((g) => g.includes('No local test')));
  assert.ok(inv.candidates.every((c) => c.status === 'inferred' && c.review.length));
  assert.deepEqual(
    inv.candidates.map((c) => [c.kind, c.line]),
    [
      ['contract', 2],
      ['assertion', 2],
      ['guard', 2],
      ['guard', 1],
      ['test', 1],
    ],
  );
  const summary = formatInventory(inv);
  assert.match(summary, /main\.py:2 .*size/);
  assert.match(summary, /Confirm intent/);
});

test('discovery skips symlinks, secrets, generated files and dependencies and never quotes content', (t) => {
  const { root, put } = fixture(t);
  const sensitive = 'do-not-print';
  for (const file of [
    'vendor/x.go',
    'node_modules/y/index.js',
    'target/foo.rs',
    'nested/.env',
    'app/credentials.json',
    'service.pem',
    'secrets/config.py',
    'out/job',
    'src/lib.generated.ts',
  ]) {
    put(file, sensitive);
  }
  symlinkSync(join(root, 'secrets'), join(root, 'external'));
  symlinkSync(join(root, 'service.pem'), join(root, 'link.js'));
  put('src/test_cost.py', 'def test_price():\n    assert name == "' + sensitive + '"');
  put('pkg/index.ts', "import './price.js';\nimport '../link.js';\nimport './missing.js';");
  put('pkg/price.ts', "if (name === '" + sensitive + "') throw Error();");
  const inv = inventory(root);
  assert.deepEqual(inv.files, ['pkg/index.ts', 'pkg/price.ts', 'src/test_cost.py']);
  assert.deepEqual(inv.imports, [{ from: 'pkg/index.ts', to: 'pkg/price.ts' }]);
  assert.ok(!JSON.stringify(inv).includes(sensitive));
  assert.ok(!formatInventory(inv).includes(sensitive));
});

test('discovery bounds samples and ignores binary data', (t) => {
  const { root, put } = fixture(t);
  put('large.lua', ' '.repeat(200000) + '\nassert(false)');
  put('blob.unknown', '\0\nassert(false)');
  put('blank.rs', '\n'.repeat(128 * 1024));
  const inv = inventory(root);
  assert.equal(inv.truncated, true);
  assert.equal(inv.pathsTruncated, false);
  assert.deepEqual(inv.candidates, []);
  assert.match(formatInventory(inv), /Partial scan/);
});

test('historical leads retain only the latest matching fix for each current source', () => {
  const latest = 'a'.repeat(40);
  const previous = 'b'.repeat(40);
  const records = [
    latest + '\0fix: avoid copying this title\0\nprice.ts\0ignored.ts',
    previous + '\0docs: usage\0\nmain.ts',
    previous + '\0prevent regression\0\nprice.ts\0check.ts',
  ];
  const found = parseFixes(
    '\0' + records.join('\0\0') + '\0',
    new Set(['price.ts', 'check.ts', 'main.ts']),
  );
  assert.deepEqual(
    found.map((c) => [c.kind, c.file, c.commit]),
    [
      ['fix', 'price.ts', latest],
      ['fix', 'check.ts', previous],
    ],
  );
  assert.ok(!JSON.stringify(found).includes('this title'));
});

test('classification agrees with discovery for changed paths including deleted sources', (t) => {
  const { root, put } = fixture(t);
  const sources = ['custom/engine.stateful', 'services/client/src/send.cs', 'src/model.rs'];
  const excluded = [
    'bun.lockb',
    'Package.resolved',
    'gradle.lockfile',
    'assets/logo.webp',
    'node_modules/module/index.js',
    'dist/bundle.ts',
    'src/output.generated.ts',
    'services/client/test/SendTest.cs',
    'app/tests/logic.py',
    'src/unit_test.go',
    'examples/fixtures/input.py',
    'policy/Proof.lean',
    'reports/junit.xml',
    'data/tokens.txt',
    'data/events.csv',
    'keys/secret.pem',
    'web/settings.json',
    'docs/requirements.md',
    '../outside.ts',
    '.github/workflows/gate.yml',
  ];
  const paths = [...sources, ...excluded];
  for (const path of paths.filter((path) => !path.startsWith('..'))) {
    put(path);
  }
  assert.deepEqual(inventory(root).sources, sources);
  assert.deepEqual(paths.filter(isProductionSource), sources);
  assert.equal(isProductionSource('deleted/old.h'), true);
});

test('incomplete path discovery is distinguished from partial sampling', (t) => {
  const { root, put } = fixture(t);
  put('src/normal.zig');
  put('nested/'.repeat(31) + 'main.go');
  const inv = inventory(root);
  assert.equal(inv.pathsTruncated, true);
  assert.equal(inv.truncated, true);
  assert.deepEqual(inv.sources, ['src/normal.zig']);
});
