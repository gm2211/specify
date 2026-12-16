import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { styleText } from 'node:util';

const root = import.meta.dirname;
const dir = mkdtempSync(join(tmpdir(), 'specify-worker-'));

function run(command, args, cwd) {
  const result = spawnSync(command, args, {
    cwd,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (result.error) throw result.error;
  if (result.signal) throw new Error(command + ' stopped by ' + result.signal);
  return result;
}

function row(name, expected, observed, ok) {
  const result = observed.padEnd(10) + (ok ? '✓' : '✗');
  console.log(
    '  ' + name.padEnd(31) + expected.padEnd(12) + styleText(ok ? 'green' : 'red', result),
  );
}

try {
  // Run the same test against an isolated copy, leaving the checkout untouched.
  for (const file of ['worker.mjs', 'worker.test.mjs', 'openspec']) {
    cpSync(join(root, file), join(dir, file), { recursive: true });
  }
  if (process.argv.includes('--bug')) {
    const file = join(dir, 'worker.mjs');
    const code = readFileSync(file, 'utf8');
    const broken = code.replace('queued && !snoozed', 'queued');
    if (broken === code) throw new Error('Missing snooze guard');
    writeFileSync(file, broken);
  }

  const tests = run(process.execPath, ['--test', '--test-reporter=tap', 'worker.test.mjs'], dir);
  const report = join(dir, 'worker.tap');
  writeFileSync(report, tests.stdout);
  const gate = run(
    process.execPath,
    ['../../dist/src/cli/index.js', 'gate', '--test-report', report, '--timeout-ms', '180000'],
    root,
  );
  const summary = JSON.parse(gate.stdout);

  console.log(styleText(['bold', 'cyan'], '\n  CHECK                          EXPECT      RESULT'));
  for (const { check, outcome, ok } of summary.results) {
    row(check.tool + ' · ' + check.main + '.' + check.property, check.expect, outcome.status, ok);
  }
  for (const { test, status, ok } of summary.verify) row('test · ' + test, 'passed', status, ok);
  console.log('');
  const diagnostic = tests.stdout.match(/^# (.*starts, got .*)$/m);
  if (diagnostic) console.log(styleText('yellow', '  ' + diagnostic[1]));
  else if (tests.status) console.error(tests.stdout);
  const verdict = summary.valid ? 'Gate open' : 'Gate closed';
  console.log(
    styleText(['bold', summary.valid ? 'green' : 'red'], '  ' + verdict + ' · ' + summary.policy),
  );
  if (!diagnostic || summary.failures.length > 1) {
    for (const failure of summary.failures) console.error('  ' + failure);
  }
  process.exitCode = gate.status || tests.status;
} finally {
  rmSync(dir, { recursive: true, force: true });
}
