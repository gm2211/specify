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

The base commit, catalog and changed production contents determine the digest. Refresh the draft
after changes and carry forward only decisions that still apply. A matching record cannot establish
that a test exercises the right behavior. Review the assertions and production caller independently.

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

The adapter has two minutes to return a JSON array on stdout. Each finding needs a changed `path`,
changed `line` on either side and nonempty `finding`. Findings are advisory. A failed adapter is an
input error and cannot approve changes.

## Historical audit

`specify audit --last 100 --format json` walks first parents from HEAD or `--base`. For an exact PR
sample, use `--commits merges.txt` with one full merge SHA per line in review order. Use
`--spec app.spec` for YAML. Git history can include direct pushes. It does not identify every PR.

Rows count spec edits first, then model edits without spec edits, then production changes needing
review, then other work. The timeline uses commit months. Recurring paths highlight possible gaps.
Missing first parents are reported separately. A touched file, an existing decision record or a
passing model does not establish compliance.
