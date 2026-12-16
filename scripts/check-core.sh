#!/usr/bin/env bash
# Keep runner setup in ci.yml and every core check here.
set -euo pipefail
cd "$(dirname "$0")/.."

npm run quality
scripts/build-verdict.sh --check
dafny verify formal/Verdict.dfy
mkdir -p reports
SPECIFY_REAL_LEMMASCRIPT=1 npm test -- --test-reporter=spec --test-reporter-destination=stdout \
  --test-reporter=junit --test-reporter-destination=reports/junit.xml
rustup run 1.99.1 bash scripts/test-quint-connect.sh reports/quint-connect.tap
bash scripts/observe-exits.sh
bash scripts/test-refinement.sh
bash scripts/test-caller-mutations.sh reports/mutations.json
# Check the freshly captured evidence through the CLI before publishing the receipt.
./specify discover --observations reports/exit.jsonl --quiet
./specify conform --observations reports/exit.jsonl --rules formal/exit-rules.json --format text
./specify refine --format text
./specify mutate --format text
./specify receipt --format json > reports/receipt.json
export OPENSPEC_TELEMETRY=0
npx --yes @fission-ai/openspec@1.16.0 validate --specs --strict
(cd examples/snooze && npx --yes @fission-ai/openspec@1.16.0 validate --specs --strict)
node scripts/check-demo.mjs

# Exercise the installed guidance and adoption workflow against this checkout and its fresh reports.
./specify doctor
./specify upgrade --dry-run
./specify capabilities --quiet
./specify guide discover --quiet
./specify discover --format text
./specify status --format text
./specify impact --file src/formal/debt-policy.ts --format text
./specify drift --format text
./specify baseline --refresh --quiet
git diff --exit-code -- formal/specify.baseline.json
bash scripts/eval-adoption.sh
