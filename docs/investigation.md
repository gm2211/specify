# Investigate one behavior

Any agent with a shell can run these commands. Start in a checkout before installing hooks or
adopting OpenSpec. Use `--format json` for structured results. No command below runs the
application's test suite. Run the project's native tests yourself.

```sh
specify guide
specify discover
specify investigate --area delivery --deep
specify investigate --changed --base origin/main
```

On a new project, write down one user decision, an example and a boundary case before coding. In an
existing project start with documented promises, incidents, tests and CI. Reuse native proofs. If a
tool lacks an adapter, keep running it in its own CI and describe its scope in the proposal. Use a
language-independent model or an explicit `none (reason)` waiver where appropriate.

With `--base`, discovery and investigation compare the final working tree to the shared Git
ancestor. Investigation also includes the selected `--change` overlay in drift review. Standalone
`drift` compares directly against its specified commit.

Discovery samples recognized text files. A truncated inventory or no leads says nothing about bug
absence. Focus on one file if necessary. A test name is a lead. Check its assertions and follow the
production call through its observable result. Disagreeing sources need intent review. Never turn
observed behavior alone into a requirement.

## Reproduce and capture

For example, suppose the handbook limits delivery to three attempts. Instrument the real sender with
a failing transport, count sends, and keep a control where the second attempt succeeds. Minimize the
fourth-send reproduction on the original revision. Model attempts and termination independently,
then check that the old decision breaks the same property. Look for mistakes in the mapping between
model steps and the caller, including retry wrappers outside the verified code.

```sh
specify init --tools none
specify guide --format json | jq '.template' > finding.json
# Replace all example values. Supply real implementation, test and formal files.
specify capture --input finding.json
specify capture --input finding.json --write
openspec validate add-retry-limit --strict
specify status --change add-retry-limit --test-report reports/before.tap
specify investigate --change add-retry-limit --test-report reports/after.tap
specify gate --policy strict --test-report reports/after.tap
```

Preview works before setup. Writing requires `openspec/specs/`. Capture creates an **ADDED** delta
and a proposal. It validates links and paths, never executes the reproduction command, and leaves
approval to reviewers. For an existing rule use OpenSpec's **MODIFIED** section and preserve every
relevant scenario and check. A proposal participates in the gate while active. It enters the main
specification only after acceptance and archive.

Test selectors are substrings. Choose a unique name and inspect the match count. Regenerate reports
for each revision and keep before and after separate. A green report says nothing about its age.
Review the native failure before the fix, a passing control, the failing old model, and the fixed
model and test together. Report unresolved mismatches even if the gate passes.

## Keep it checked

After archiving, run `specify lock`, commit the lock, configure native reports in
`formal/specify.json` and rerun the gate in CI. Under `warn` review coverage debt and use
`--policy strict` for enforcement. `specify drift --base origin/main` compares main requirements,
examples, test selectors, formal declarations and linked files against a Git commit. Declare
`- Implementation: relative/path` and `- Test-source: relative/path` for each relevant file. A
changed file prompts review. A missing linked file is a structural mismatch. Drift is advisory, uses
whole files, and cannot infer semantic equivalence, transitive dependencies or caller coverage.
`specify status` defaults to main specs. Select an active overlay with `--change`.
