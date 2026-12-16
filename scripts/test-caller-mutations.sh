#!/usr/bin/env bash
# Native CI harness. Configure the inventory and outcomes in formal/mutations.json.
# Build each mutant in a private copy of the native sources.
set -euo pipefail
cd "$(dirname "$0")/.."
report=${1:-reports/mutations.json}
mkdir -p "$(dirname "$report")"
# Invalidate any earlier evidence before packaging, even if this run aborts.
printf '%s\n' '{"version":1,"results":[]}' > "$report"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp -R Cargo.toml Cargo.lock src skills "$scratch/"
mkdir "$scratch/examples"
cp examples/pr-spec.rs "$scratch/examples/"
export CARGO_TARGET_DIR="$scratch/target"
cargo build --locked --manifest-path "$scratch/Cargo.toml"
node --input-type=module - "$scratch" "$report" <<'NODE'
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';

const [work, output] = process.argv.slice(2);
const planFile = 'formal/mutations.json';
const plan = JSON.parse(readFileSync(planFile, 'utf8'));
function digest(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}
const planSha256 = digest(planFile);
const inputs = Object.fromEntries(plan.inputs.map(file => [file, digest(file)]));
const cli = join(work, 'target/debug/specify');
const core = join(work, 'src/checks.rs');
const edits = new Map([
  ['misencode-unavailable', [join(work,'src/verdict.rs'), '"unavailable" => 4,', '"unavailable" => 0,']],
  ['ignore-match', [join(work,'src/checks/runner.rs'),
    'let ok = verdict::matches(s(&outcome["status"]), s(&c["expect"]));',
    'let ok = true;']],
  ['ignore-valid-run', [core, 'verdict::valid(&flags)', 'true']],
  ['exit-on-count', [core, '(summary["valid"] != true) as i32', 'arr(&summary["results"]).is_empty() as i32']],
]);
assert.deepEqual(plan.mutants.map(m => m.id).sort(), [...edits.keys()].sort());

// Isolate the CLI boundary with deterministic verifier-protocol fixtures.
// The real Verus runs separately as part of Specify's own formal checks.
const specs = join(work, 'openspec/specs/fixture');
mkdirSync(specs, { recursive: true });
writeFileSync(join(specs,'spec.md'), '### Requirement: Verdict\n- Formal: verus lib.rs\n');
writeFileSync(join(work, 'lib.rs'), 'pub fn id(x: bool) -> bool { x }\n');
for (const success of [true, false]) {
  const document = { 'verification-results': {
    success, verified: success ? 1 : 0, errors: success ? 0 : 1,
    'is-verifying-entire-crate': true, 'encountered-error': !success, 'encountered-vir-error': false
  }};
  writeFileSync(join(work, success ? 'holds' : 'fails'),
    '#!/usr/bin/env node\nconsole.log(' + JSON.stringify(JSON.stringify(document)) +
    ');\nprocess.exitCode = ' + Number(!success) + ';\n', { mode: 0o700 });
}
function run(kind) {
  assert.ok(['holds','fails','unavailable'].includes(kind));
  const child = spawnSync(cli,
    [ 'formal', 'check', '--root', work, '--verus-bin', join(work,kind), '--format', 'json'],
    { encoding: 'utf8', timeout: 15000 });
  assert.ifError(child.error);
  assert.ok(child.status === 0 || child.status === 1, 'Unexpected CLI exit for ' + kind);
  const { valid, results } = JSON.parse(child.stdout);
  assert.equal(results.length, 1);
  const [result] = results;
  return { outcome: result.outcome.status, ok:result.ok, valid, exit:child.status };
}
function observe(kind) {
  try {
    assert.deepEqual(run('holds'), {outcome:'holds', ok:true, valid:true, exit:0});
    return {status:'completed',value:run(kind)};
  } catch {
    return {status:'error'};
  }
}
const results = plan.mutants.map(({id, case:witness}) => {
  const [file, from, to] = edits.get(id);
  const original = readFileSync(file,'utf8');
  assert.equal(original.split(from).length,2,'Expected one mutation site for ' + id);
  const build=()=>execFileSync('cargo',['build','--locked','--quiet'],{cwd:work});
  build();
  const baseline=observe(witness);
  writeFileSync(file,original.replace(from,()=>to));
  try {
    build();
    return {id, case:witness, baseline, mutant:observe(witness)};
  } finally {
    writeFileSync(file,original);
  }
});
writeFileSync(output, JSON.stringify({version:1,planSha256,inputs,results},null,2)+'\n');
NODE
unset CARGO_TARGET_DIR
./specify mutate --report "$report" --format text
