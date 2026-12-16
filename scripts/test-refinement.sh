#!/usr/bin/env bash
# Run after the TypeScript build. Capture actual outputs separately from the reviewed truth table.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
# Never leave a green report behind if the adapter fails to load.
printf '{}\n' > reports/refinement.json
node --input-type=module <<'JS'
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { matchesExpectation, isValidRun } from './dist/src/formal/check.js';
import { checkRefinement } from './dist/src/formal/refinement.js';

const observations = [];
for (const status of ['holds','fails','error','timeout','unavailable']) {
  for (const expect of ['holds','fails']) {
    observations.push({
      requirement:'formal-check/Expected outcomes',
      input:{status,expect}, actual:matchesExpectation(status,expect)
    });
  }
}
let level=[[]];
for (let length=0;length<=3;length++) {
  for (const flags of level) {
    observations.push({
      requirement:'formal-check/Report and exit status',
      input:{flags}, actual:isValidRun(flags)
    });
  }
  level=level.flatMap(flags=>[[...flags,false],[...flags,true]]);
}

const hash=file=>createHash('sha256').update(readFileSync(file)).digest('hex');
const files=Object.fromEntries([
  'openspec/specs/formal-check/spec.md',
  'src/formal/check.ts',
  'src/formal/verdict.rs',
  'scripts/build-verdict.sh',
  'scripts/test-refinement.sh',
  'src/formal/verdict.generated.ts'
].map(file=>[file,hash(file)]));
writeFileSync('reports/refinement.json', JSON.stringify({
  version:1,contractSha256:hash('formal/refinement.json'),files,observations
}, null, 2)+'\n');
const result=checkRefinement('.');
if (!result.valid) throw new Error(result.failures.join('\n'));
console.log(result.matched + ' finite verdict cases matched the reviewed contract.');
JS
