# From a change request to checked behavior

Start with the decision a user sees. For example, suppose a dispatcher must choose the first usable
assignment. A proof of a helper that returns the first usable index leaves a question open. Does the
caller actually use that index?

1. Capture representative native executions. Include failure paths and previous incidents. Run
   [discovery](observations.md) to find candidates. A correlation between a role name and a
   particular index might be an accident of the sample.
2. Write the intended behavior and counterexample in an OpenSpec delta. Decide the result
   independently of the implementation. For example, scan the input flags in the test runner, then
   compare that index with the position of the assignment the public operation returned. Use
   distinct assignments so the observed index is unambiguous.
3. Bind the caller, test and reviewed evidence under that requirement. First demonstrate a failure
   on the old behavior or a deliberate fault, such as ignoring the helper return value. Fix the
   code.
4. Run `specify impact --base origin/main --format text`. Review affected requirements, test
   selectors and unmapped files. Add missing dependencies or caller links. A file match is a prompt
   to investigate. It cannot establish semantic equivalence.
5. Run `specify lock` after reviewing the obligations and commit `formal/specify.lock`. Run the
   native suite, produce fresh reports and the optional [receipt](receipt.md), then run
   `specify gate --policy strict --base origin/main`. Keep the delta when archiving in the same PR.

## Example requirement

```md
### Requirement: First usable assignment

The dispatcher SHALL return the first usable assignment, or the favorite if none can run.

- Formal: none (observed dispatch behavior)
- Implementation: src/dispatch.go
- Test-source: tests/dispatch_test.go
- Dependency: contracts/availability.json
- Verify: test TestDispatch
- Evidence: conform formal/dispatch-rules.json reports/dispatch.jsonl

#### Scenario: Favorite is down

- **WHEN** the first assignment is down and the next one can run
- **THEN** the second assignment is returned
```

Use bulleted items with slash-separated paths below the project root. Avoid whitespace in paths. The
same `Implementation:` and `Test-source:` lines feed `status`, `drift` and `impact`. Use `drift` to
compare requirement sections with Git and `impact` to plan reruns and check the lock. `discover`
inventories a repository by default. Pass `--observations` to mine recorded events. `Dependency:`
pins a reviewed input by hash and disables reuse of cached checks for the requirement.
`Implementation:` and `Test-source:` track paths. Ordinary edits to those files require fresh
reports when using a receipt and select the requirement for `gate --changed`. They do not force a
rewrite of the requirement.

Each optional `Evidence:` item takes the checker name, a reviewed file and a native report. All
linked checks must pass for their own requirement under strict policy.

- [conform](observations.md) checks recorded events against reviewed rules.
- [refine](refinement.md) compares a finite inventory of inputs and outputs.
- [mutate](mutation.md) checks that targeted changes produced predicted violations.

Use these alongside `Formal:` and `Verify:`. A recorded run cannot prove all possible executions.
The native job owns instrumentation, building and execution. Specify reads the reports. Hooks with
`--skip-verify` defer report checks, including receipts, until the full gate.

## Migrating to lock v2

Review the existing requirements, selectors and model files, run `specify lock` and commit the
result. A v1 base still checks its original formal links. Only v2 bases carry the extra history. The
lock tracks normalized requirement prose and scenarios, selectors and configured report paths,
bindings and reviewed plans, whole linked Quint files, exploration bounds, seeds and sample counts.
Declare imported contracts explicitly with `Dependency:`. Even a comment in a pinned file changes
its hash. A matching delta names the requirement and must itself change on the current branch and in
the comparison. This makes changes visible to reviewers. It does not decide whether an edit
preserves intent.

Use a fetched, trusted base in CI. By default `HEAD` only compares the working tree. An invalid
explicit base is an error. `impact` is advisory and includes untracked, nonignored files.

## Known gaps

When a reproduced problem remains open, add an entry to `formal/specify.json`. Use exact paths
relative to the project root. Issue numbers are local references. Specify works offline.

```json
{
  "policy": "strict",
  "knownGaps": [
    {
      "issue": "#202",
      "summary": "Waivers can claim test coverage without a Verify selector",
      "paths": ["src/checks.rs"]
    }
  ]
}
```

Run `specify status --format text` for the list or
`specify impact --file src/checks.rs --format text` before editing. Run
`specify gate --base origin/main` against the target branch. The default `HEAD` compares local edits
only. Unrelated edits can pass with outstanding gaps visible.

When touching a listed path or revising an existing entry, add a new line to the change's
`openspec/changes/<change>/proposal.md`, including archived changes in the same diff.

    Defer: #202 — The selector migration needs test reports from the remaining callers.

When fixing the problem, add regression coverage, remove the entry and explain the evidence.

    Resolve: #202 — The CLI regression now rejects the missing selector.

Strict and incremental gates block missing decisions. Warn mode reports them. The gate checks the
declaration against Git, leaving review of the reason and evidence to maintainers.
