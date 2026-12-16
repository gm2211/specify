// Preserve public Verify selectors while forwarding each native test outcome to Node's JUnit reporter.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import assert from 'node:assert/strict';
const names = JSON.parse(readFileSync('scripts/rust-tests.json'));
const result = spawnSync('cargo', ['test', '--locked', '--color', 'never'], { encoding: 'utf8' });
if (result.error) throw result.error;
const seen = new Set();
for (const [, path, status] of result.stdout.matchAll(
  /^test (\S+) \.\.\. (ok|FAILED|ignored).*$/gm,
)) {
  const name = path.split('::').at(-1);
  seen.add(name);
  test(names[name] ?? path, { skip: status === 'ignored' }, () =>
    assert.equal(status, 'ok', result.stdout),
  );
}
test('Rust test suite completed and all linked tests ran', () => {
  assert.equal(result.status, 0, result.stderr + result.stdout);
  for (const name of Object.keys(names)) assert.ok(seen.has(name), 'Missing Rust test ' + name);
});
