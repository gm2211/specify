# Test the caller of a verified function

A verified function can return the correct answer while its caller discards that answer. To test the
connection, choose a fault in the caller, predict the observable violation and exercise the same
case against the original and the changed program. Your project's native CI builds and runs both
versions. `specify mutate` reads their observations and exits with code 1 unless every selected
fault produced its predicted violation.

## Choose a discriminating case

For example, a Python service should deny an expired account. A fault that always grants access
would keep an ordinary success test green. Review this inventory in `formal/mutations.json` and
include the caller, its dependencies and the native harness among the inputs.

```json
{
  "version": 1,
  "inputs": ["policy.py", "test_policy.py"],
  "mutants": [
    {
      "id": "ignore-denial",
      "requirement": "access/Reject expired accounts",
      "case": "expired",
      "expected": { "allow": false },
      "violation": { "allow": true }
    }
  ]
}
```

Each mutation needs a unique ID, a requirement, a case and two different, nonempty JSON objects. Use
separate IDs for different cases. Paths are relative to the project root and must resolve to files
inside it.

## Capture the observations

Start with a clean build. In an isolated copy, introduce one fault at a time and rebuild. For both
versions, check an ordinary success case, then record what happened for the discriminating case.
Only mark an observation `completed` when the controls and harness worked. Use `{"status":"error"}`
on a harness failure, crash or timeout. Write `reports/mutations.json` in this shape, replacing the
placeholders with lowercase SHA-256 hex digests of the exact bytes of the inventory and each
original input.

```json
{
  "version": 1,
  "planSha256": "<digest of formal/mutations.json>",
  "inputs": { "policy.py": "<digest>", "test_policy.py": "<digest>" },
  "results": [
    {
      "id": "ignore-denial",
      "case": "expired",
      "baseline": { "status": "completed", "value": { "allow": false } },
      "mutant": { "status": "completed", "value": { "allow": true } }
    }
  ]
}
```

Run `specify mutate --format text`. Use `--root`, `--plan` and `--report` to change paths. To review
one requirement, use `--requirement "access/Reject expired accounts"`. A filter must match at least
one planned mutation. Omit it to check the full inventory in CI.

- **Killed** means the baseline matched the expected observation and the mutant matched the exact
  violation.
- **Survived** means the mutant preserved the expected behavior for this case. Look for a stronger
  input or observe another effect.
- **Inconclusive** covers a missing case, failed control, unexpected baseline or any other
  difference. Inspect the native run before changing the prediction.

Stale digests, duplicate or unplanned IDs and empty inventories or reports fail validation. Any
language can produce the same JSON. Evidence relies on a trusted harness and covers only the listed
observations. Digests detect changed inputs but cannot establish what binary ran.

## Reproduce Specify's own experiment

```sh
npm run build
bash scripts/test-caller-mutations.sh reports/mutations.json
./specify mutate --format text
```

The [native harness](../scripts/test-caller-mutations.sh) builds a private copy of the Rust sources
and exercises its CLI as a subprocess. It changes the status encoding, discards each of two Rust
verdicts and replaces the exit decision with a check for any results. For each fault, it checks an
ordinary success and a case that should fail. The [inventory](../formal/mutations.json) predicts the
individual outcome, per-check decision, overall verdict and process exit status. Verifier protocol
fixtures supply deterministic responses. A deliberately missing executable tests how the CLI handles
unavailable tools. Real Verus checks run separately in the gate.
