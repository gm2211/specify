#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
printf '{}\n' > reports/refinement.json
scripts/build-verdict.sh
rustc --edition 2024 scripts/refinement.rs --extern verdict=reports/libverdict.rlib -o target/observe-verdict
target/observe-verdict > target/refinement.jsonl
node --input-type=module <<'JS'
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
const contract = 'formal/refinement.json';
const {sources,artifacts} = JSON.parse(readFileSync(contract));
const hash = file => createHash('sha256').update(readFileSync(file)).digest('hex');
const files = Object.fromEntries([...sources,...artifacts].map(file=>[file,hash(file)]));
const observations = readFileSync('target/refinement.jsonl','utf8').trim().split('\n').map(line=>JSON.parse(line));
writeFileSync('reports/refinement.json', JSON.stringify({
  version:1, contractSha256:hash(contract), files, observations
}, null, 2)+'\n');
JS
./specify refine --format text
