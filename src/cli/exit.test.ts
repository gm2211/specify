import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import type { FormalCheckSummary } from '../formal/types.js';

const cli = fileURLToPath(new URL('./index.js', import.meta.url));

test('formal-check/Verus process exit agrees with the report for accepted, rejected and unavailable checks', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'specify-verus-exit-'));
  t.after(() => rmSync(root, { force: true, recursive: true }));
  const specDir = join(root, 'openspec', 'specs', 'counter');
  mkdirSync(specDir, { recursive: true });
  writeFileSync(
    join(specDir, 'spec.md'),
    '### Requirement: Counter postcondition\n\n- Formal: verus counter.rs\n',
  );
  writeFileSync(join(root, 'counter.rs'), 'pub fn zero() -> u32 { 0 }\n');

  for (const [binary, outcome, exit] of [
    ['verus-accept', 'holds', 0],
    ['verus-reject', 'fails', 1],
    ['verus-missing', 'unavailable', 1],
  ] as const) {
    const executable = join(root, binary);
    if (outcome !== 'unavailable') {
      const result = JSON.stringify({
        'verification-results': {
          'is-verifying-entire-crate': true,
          'encountered-vir-error': false,
          'encountered-error': outcome === 'fails',
          verified: outcome === 'holds' ? 1 : 0,
          errors: outcome === 'fails' ? 1 : 0,
          success: outcome === 'holds',
        },
      });
      writeFileSync(
        executable,
        `#!${process.execPath}\nconsole.log(${JSON.stringify(result)});\nprocess.exitCode = ${exit};\n`,
        { mode: 0o700 },
      );
    }
    const result = spawnSync(
      process.execPath,
      [
        cli,
        'formal',
        'check',
        '--root',
        root,
        '--tool',
        'verus',
        '--verus-bin',
        executable,
        '--format',
        'json',
      ],
      { encoding: 'utf8', timeout: 15_000 },
    );
    assert.equal(result.error, undefined);
    assert.equal(result.status, exit, `${binary}: ${result.stderr}\n${result.stdout}`);
    const report = JSON.parse(result.stdout) as FormalCheckSummary;
    assert.equal(report.valid, exit === 0, binary);
    assert.equal(report.results.length, 1, binary);
    assert.equal(report.results[0]?.outcome.status, outcome, binary);
    assert.equal(report.results[0]?.ok, exit === 0, binary);
  }
});
