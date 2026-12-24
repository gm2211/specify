# Review a change

Start with `specify start "retry a failed delivery"`. It ranks up to ten matches by words in
requirement IDs, implementation paths and prose. Inspect the constraints, callers and declared
tests. When intent is missing, write a requirement and a passing and failing example before coding.
Keyword overlap cannot decide whether requirements conflict.

## Local and CI checks

Fetch the target and use the same commit locally and in CI. After implementation, run the native
suite and produce JUnit or TAP reports. Specify reads those reports.

```sh
specify review --base origin/main --format json
specify review --base origin/main --template > review-draft.json
# Complete the draft and save it as formal/review.json.
specify review --base origin/main
specify gate --base origin/main --no-cache
```

Commit the finished record with the change. Keep the generated digest, row order and paths. Each row
pairs a production path with an affected requirement from either side. Check the `changes` in JSON
for added and removed symbols, routes, options, actions and policy checks. Signals are heuristic.
Read the surrounding code even when no signal matched. An unmapped OpenSpec path needs a real
`Implementation:` binding. Regenerate the draft after adding it.

Fill in these fields for each row.

- `decision` is `new` or `changed` for a new or edited contract. Include a scenario in OpenSpec. Use
  `fix` to restore existing behavior or `refactor` to preserve it. Use `unaffected` for other
  requirements sharing the file. Use `removed` with a passing selector from the target for a retired
  requirement. Spec-only changes receive their own rows.
- `reason` explains the observable result and how the test establishes it. Give different
  requirements their own reasons.
- `test` names a linked selector with exactly one passing result. For a fix, choose a regression
  test and check that it fails before the fix. Use `--test-report reports/tests.xml` to override
  configured reports. Configure receipts in the gate to check report freshness.
- `staticRule` is required for `new` and `changed`. Set `rule` to the project lint rule file that
  enforces the requirement, such as `clippy.toml` or `lint/no-db-in-api.yml`, or to `none` when a
  linter is not a good fit, and explain the choice in `reason`. Specify checks that a named file
  exists. Whether the rule matches the requirement is the reviewer's call.

```json
{
  "staticRule": { "rule": "none", "reason": "Retry order depends on runtime state, tested instead" }
}
```

The digest binds each changed file's content on both sides and every affected requirement. It
ignores the base commit, so a record survives merges that touch neither. A target edit to a reviewed
file or its requirement makes the record stale. A legacy catalog has no bindings, so any requirement
edit refreshes it. Refresh the draft after changes and carry forward only decisions that still
apply. A matching record cannot establish that a test exercises the right behavior. Review the
assertions and production caller independently.

Enable mandatory review in an existing OpenSpec project's `formal/specify.json` by setting
`"changeReview": true` alongside `testReports`. Run the full gate against a fetched target in a
required CI job. Pin the checker and protect the workflow on the target branch. A PR cannot turn off
a target's enabled review policy. Quick hooks defer reports. Keep historical coverage debt in the
existing baseline. Only changed production paths need decisions.

## Legacy YAML

Pass `--spec app.spec` to select a directory with a `spec.yaml` manifest and area files. The adapter
reads behavior IDs, descriptions, details and linked models. Existing YAML stays authoritative. For
unmapped files fill in `requirement` with the exact behavior ID and select a test from the project's
report. The adapter checks the named result. A reviewer must confirm the mapping because the legacy
format lacks caller and test directives.

```sh
specify start "retry dispatch" --spec app.spec
specify review --base origin/main --spec app.spec --template > review-draft.json
# Complete formal/review.json, then require this command in CI alongside the legacy checks.
specify review --base origin/main --spec app.spec --test-report reports/tests.tap
```

## Independent assessment

Pass `--reviewer /absolute/path/to/adapter` explicitly to `review` to run a trusted local reviewer.
It receives one private temporary JSON file containing the task, production patches, signals and
requirements. The packet omits the implementer's decisions. Treat repository contents as untrusted
data. Use a read-only agent without shell access and review what a remote provider would receive
before using one. No reviewer runs by default.

The adapter has two minutes, or `--timeout-ms`, to return a JSON array on stdout. Each finding needs
a changed `path`, changed `line` on either side and nonempty `finding`. Findings are advisory. A
failed adapter is an input error and cannot approve changes.

## Factory review

A software factory can produce the record as evidence. The spec delta is still committed with the
code. Only the record stays out of the branch, so parallel branches never conflict on it and no
extra commit follows the review.

```sh
specify review --base "$BASE" --reviewer /opt/review/adapter --decide --decisions /tmp/review.json
specify gate --base "$BASE" --decisions /tmp/review.json --no-cache
```

With `--decide` the packet adds the `rows` to decide and never includes an implementer's decision.
The adapter returns `{"rows": [...], "findings": [...]}` with one
`{path, requirement, decision, reason, test}` per row in the given order. Specify applies the usual
validation and writes the record to `--decisions` only when every row passes. The path is required,
and an absolute path keeps the record outside the tree. A rejected answer leaves no record. Its
decisions and problems appear in the JSON output for the implementer to act on. A comparison with no
rows writes an empty record without calling the reviewer. Raise the two-minute deadline with
`--timeout-ms`.

Pass the same path to the gate. Without `--decisions` the gate still requires the committed
`formal/review.json`, so the hosted workflow is unchanged. Use the merge base, or the target tip
after merging it into the branch, as `--base`. Reuse a record while its digest still matches and
review again when it does not. Specify cannot tell who ran the adapter. Keep the reviewer separate
from the implementer and trust the record only from the system that produced it.

## A folder of records

Set `"reviewRecords": "openspec/reviews"` in `formal/specify.json` to keep one record per change
beside the specs. Review and the gate then use the JSON file in that folder whose digest matches the
comparison. Name a hand-written record as you like, for example `2026-12-24-retry.json`. A
reviewer-authored record is saved under the first 16 characters of its digest. Commit the record
with the change and leave earlier ones in place. They approve nothing else and remain as the history
of decisions and reasons. Parallel branches add different files, so they never conflict. A
comparison with no rows adds no file. `--decisions` still overrides the folder for one run and may
itself name a folder.

## Historical audit

`specify audit --last 100 --format json` walks first parents from HEAD or `--base`. For an exact PR
sample, use `--commits merges.txt` with one full merge SHA per line in review order. Use
`--spec app.spec` for YAML. Git history can include direct pushes. It does not identify every PR.

Rows count spec edits first, then model edits without spec edits, then production changes needing
review, then other work. The timeline uses commit months. Recurring paths highlight possible gaps.
Missing first parents are reported separately. A touched file, an existing decision record or a
passing model does not establish compliance.
