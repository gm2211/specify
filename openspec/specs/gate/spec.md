# gate Specification

## Purpose

`specify gate` gives one verdict over the chain from requirement to model to test: formal checks,
the coverage policy, `Verify:` test results and the drift lock. Agents, git hooks and CI all run the
same command.

## Requirements

### Requirement: Coverage policy

A passing `Verify: test` SHALL cover a requirement without a `Formal:` link. A requirement marked
`Invariant: yes` SHALL also need a `Formal:` link or a `Formal: none (<reason>)` waiver. The gate
SHALL report a finding for a requirement with no test, link or waiver, for an invariant with no link
or waiver, and for a requirement with both a waiver and links. A waiver without a reason SHALL be an
invalid line.

#### Scenario: Unlinked requirement under the strict policy

- **WHEN** a requirement has no `Verify: test`, no `Formal:` line and no waiver and the policy is
  `strict`
- **THEN** the gate fails and names the requirement

#### Scenario: Tested requirement under the strict policy

- **WHEN** a requirement that is not marked `Invariant: yes` has a passing `Verify: test` and no
  `Formal:` line
- **THEN** the strict gate counts it as covered
- **AND** the gate still fails if that test is missing, skipped or red

#### Scenario: Invariant without a model

- **WHEN** a requirement marked `Invariant: yes` has a passing `Verify: test` but no `Formal:` link
  and no waiver
- **THEN** the strict gate fails and says the invariant needs a model

#### Scenario: Waived requirement under the strict policy

- **WHEN** a requirement carries `Formal: none (reason)`
- **THEN** the gate requires a passing `Verify: test` link or a previously authorized
  `Verify: none (reason)` waiver
- **AND** the gate counts requirements with `Verify: none (reason)` as unverified

#### Scenario: No self-approval

- **WHEN** a strict or incremental gate encounters a verification exemption
- **THEN** it accepts only a sole exemption on a waived main requirement with identical waiver,
  reason, intent and reviewed inputs in the target lock, even if test execution is skipped
- **AND** it rejects new exemptions in active changes and reports missing approvals in warn mode

- Formal: verus src/formal/policy.rs
- Verify: test waiver_evidence
- Verify: test strict_gate_counts_a_passing_test
- Verify: test strict_gate_requires_a_model_for_an_invariant
- Verify: test strict_gate_fails_without_a_test_or_waiver
- Test-source: tests/cli.rs
- Implementation: src/spec.rs
- Implementation: src/checks/lock.rs
- Implementation: src/checks/report.rs
- Implementation: src/checks.rs

### Requirement: Redundant waivers

The gate SHALL warn about each `Formal: none` waiver on a requirement that has a `Verify: test` and
is not marked `Invariant: yes`, and SHALL list it under `redundantWaivers`, without failing the
gate.

- Formal: verus src/formal/policy.rs
- Verify: test gate_reports_redundant_waivers
- Implementation: src/checks.rs

#### Scenario: Redundant waiver

- **WHEN** a requirement that is not an invariant has `Formal: none (reason)` and a `Verify: test`
- **THEN** the gate passes, warns that the waiver is redundant and lists it under `redundantWaivers`

### Requirement: Before models are required

For every Quint property a requirement expects to hold, the gate SHALL report a finding unless the
same requirement links the same property with `expect=fails`.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_requires_before_model

#### Scenario: Property that cannot be shown to fail

- **WHEN** a requirement links `safe` with `expect=holds` only
- **THEN** the gate reports that `safe` has no `expect=fails` link

### Requirement: Policy strictness

The gate SHALL read `strict`, `incremental` or `warn` from `formal/specify.json` (default `warn`),
overridable with `--policy`. Incremental applies strict rules except for unchanged baseline
findings. Policy, Verify and lock issues warn under `warn`. Failed checks and invalid lines SHALL
fail under every policy.

- Formal: verus src/formal/policy.rs
- Verify: test Policy strictness puts invalid Verify links
- Verify: test strict gate: closes on policy findings
- Verify: test warn_changed_gaps

#### Scenario: Existing project

- **WHEN** a project has no `formal/specify.json` and one unlinked requirement
- **THEN** the gate lists the requirement as a warning and still passes when every check passes

#### Scenario: Nothing linked

- **WHEN** requirements exist but none has a `Verify:` line, a link or a waiver
- **THEN** the gate fails under either policy

#### Scenario: Changed recorded gap

- **WHEN** a change edits a file bound to a requirement whose coverage gap the baseline records
- **THEN** a warn gate reports the changed gap and does not fail on it
- **AND** an incremental or strict gate fails

- Implementation: src/formal/policy.rs
- Implementation: src/checks.rs
- Caller: src/checks.rs

- Implementation: src/common.rs

### Requirement: Verify links read test reports

A `Verify: test <name>` line SHALL pass only when the project's test reports (JUnit XML or TAP, from
`testReports` or `--test-report`) hold a test case whose name contains `<name>`, with at least one
match passed and none failed. Every requirement with a formal link SHALL have a `Verify:` line.
Specify MUST NOT run tests itself; `--skip-verify` leaves test results out of the verdict.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test report_failure_beats_pass_and_skips

#### Scenario: Linked test is missing

- **WHEN** no test case in the reports matches a `Verify:` name
- **THEN** that link is reported as `missing`

#### Scenario: No report

- **WHEN** no configured report file exists
- **THEN** every `Verify:` link is reported as `no-report`

- Implementation: src/checks/evidence.rs

### Requirement: Unfinished test reports fail verification

A report that shows its run did not finish SHALL fail every `Verify:` link as `incomplete-report`,
whatever other reports hold. `ok` and `not ok` SHALL count only as whole words, and JUnit attributes
SHALL be read in single or double quotes.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test report_completeness_and_token_boundaries
- Verify: test strict_gate_rejects_incomplete_and_single_quoted_reports
- Implementation: src/checks/evidence.rs

#### Scenario: Signs of an unfinished run

- **WHEN** a report is empty or unreadable, holds a TAP `Bail out!`, a plan that does not match its
  results at some subtest level, a `TAP version` stream without a top-level plan or an open
  diagnostic block, or is JUnit XML with an unterminated testcase, testsuite, comment or CDATA
  section
- **THEN** every link is reported as `incomplete-report`

#### Scenario: The test run stopped early

- **WHEN** one report passes the linked test and another ends in `Bail out!` or short of its plan
- **THEN** the link is reported as `incomplete-report`

#### Scenario: Single-quoted failure

- **WHEN** a JUnit testcase with single-quoted attributes holds a failure
- **THEN** that link is reported as `failed`

### Requirement: Drift lock

`specify lock` SHALL record each main requirement's waiver or links, expectations and hashes in
`formal/specify.lock`. Hash whole Quint definitions through nested declarations and blank lines,
whole Lean files (the approved file for comparisons), linked Rust and TypeScript files, mutation
recipes and the AEL configuration. The gate SHALL report missing or stale locks.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/checks/lock.rs

#### Scenario: Edit after a blank line

- **WHEN** a property's definition has several paragraphs and only a later paragraph is edited
- **THEN** the property's hash in the lock changes

#### Scenario: Links changed without relocking

- **WHEN** a `Formal:` line is added and `specify lock` is not run
- **THEN** the gate reports that the lock does not match the specs

- Verify: test gate_detects_stale_lock

### Requirement: Lock covers Quint model inputs

The lock SHALL hash each linked Quint file and every file it imports with `from`, directly or
through other imports, and record its exploration bounds. A change to any of them against the base
lock SHALL be a weakening unless an OpenSpec delta names the requirement.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/checks/lock.rs
- Implementation: src/checks.rs

#### Scenario: Imported helper changes

- **WHEN** a transition helper in an imported file changes and the local lock is refreshed
- **THEN** the strict gate fails with `model-changed` against the base lock

#### Scenario: Import outside the project

- **WHEN** a model imports a file outside the project root
- **THEN** the lock records it as `missing` and its contents are not compared

#### Scenario: Version 1 base lock

- **WHEN** the lock at the base ref is version 1
- **THEN** the gate warns that model files, bounds, tests and intent cannot be compared

- Verify: test gate_requires_delta_for_model_and_bound_changes
- Verify: test gate_warns_that_a_version_one_base_lock_hides_reviewed_inputs

### Requirement: Weakening needs a change proposal

The gate SHALL compare the specs with the lock at the base ref (`--base`, default `HEAD`). A removed
requirement or link, a waiver replacing links, a flipped expectation, an edited property, a changed
`Verify:` selector or a removed `Invariant: yes` marker SHALL be a weakening unless an active or
archived delta changed in the same diff names that requirement. Requirements unchanged since HEAD
forked from the base SHALL NOT count.

#### Scenario: Flipped expectation

- **WHEN** a link's `expect=holds` becomes `expect=fails` with no change proposal
- **THEN** the strict gate fails with `expect-flipped` for that requirement

#### Scenario: Covered by a proposal

- **WHEN** an active change's delta spec names the requirement whose property was edited
- **THEN** the gate reports the change as covered and does not fail for it

#### Scenario: Retargeted test selector

- **WHEN** a waived or linked requirement's `Verify:` name is changed and the local lock is
  refreshed, with no change proposal
- **THEN** the strict gate fails with `tests-changed` against the base lock

- Verify: test gate_requires_delta_for_retargeted_test_selector

#### Scenario: Invariant marker removed

- **WHEN** a requirement loses its `Invariant: yes` line and no change proposal names it
- **THEN** the lock comparison reports `invariant-removed` for it

- Verify: test removing_an_invariant_marker_is_a_weakening

#### Scenario: Target moved on

- **WHEN** the target branch changed a requirement, with its own proposal, after this branch forked
  and this branch left that requirement alone
- **THEN** the gate reports no weakening for it
- **AND** a requirement this branch changes itself still needs a proposal

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_requires_delta_for_weakening
- Verify: test gate_ignores_target_spec_changes_the_branch_did_not_make

### Requirement: Passing checks are cached

For Quint and Lean without a challenge, the gate SHALL reuse a passing check's stored outcome (under
`.specify/cache/gate`) instead of running the tool, while the check, the model files and the tool's
`--version` output are unchanged. Failing checks SHALL always re-run, an unreadable tool version
SHALL disable caching, and `--no-cache` SHALL bypass it.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/checks/runner.rs

#### Scenario: Unchanged model

- **WHEN** the gate runs twice on the same models and tool version
- **THEN** the second run reports its passing checks as reused from the cache

- Verify: test gate_cache_tracks_models_and_filters_failed_runs

### Requirement: Checks run concurrently

The gate SHALL run up to `--jobs` checks at the same time, by default one per available core and at
most eight, and report them in link order. `--jobs 1` SHALL run them one at a time. Concurrent
checks SHALL reach the same verdicts as serial ones.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Mixed results

- **WHEN** one of several concurrent checks fails
- **THEN** each result is reported at its link's position

#### Scenario: Default concurrency

- **WHEN** the gate runs without `--jobs` on a machine with four cores
- **THEN** up to four checks run at once, with the same results as `--jobs 1`

#### Scenario: Empty Quint home

- **WHEN** several Quint verify checks run concurrently before Apalache has been downloaded
- **THEN** the first one downloads it while the others that need it wait, and none fails for an
  overlapping install
- **AND** the same holds for the evaluator that the Rust simulator downloads

- Implementation: src/checks/runner.rs
- Verify: test concurrent_quint_runs_match_serial_runs
- Verify: test default_jobs_uses_available_cores

#### Scenario: Edited model

- **WHEN** any model file changes, or the tool version differs
- **THEN** every check runs again

- Verify: test gate_cache_tracks_models_and_filters_failed_runs

### Requirement: Active changes are checked

The gate SHALL run the `Formal:` links in the delta specs of every active OpenSpec change (each
directory under `openspec/changes` except `archive`) and apply the policy to each change's overlay,
without a `--change` option.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_checks_active_change
- Implementation: src/checks.rs
- Caller: src/main.rs

#### Scenario: Pending proposal

- **WHEN** an active change adds a requirement with a `Formal:` link
- **THEN** the gate runs that link and labels the result with the change's name

### Requirement: Changed-only runs

Verus, LemmaScript, Lean Comparator and AEL SHALL always run uncached, including in changed-only
runs, because dependencies can span the project. With `--changed`, the gate SHALL otherwise run only
the links whose spec file or model file differs from the base ref or is uncommitted, and SHALL still
apply the policy and the lock to every requirement. Outside a git work tree it SHALL run every link.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Nothing changed

- **WHEN** no spec or model file differs from the base ref
- **THEN** the gate skips unchanged Quint and ordinary Lean checks, reports the count and still runs
  any Verus, LemmaScript, Lean Comparator and AEL checks

- Verify: test gate_changed_only_checks

### Requirement: Hook mode

With `--hook stop` or `--hook pre-push`, the gate SHALL write its report to standard error only when
it fails, SHALL NOT fail for a check whose tool is not installed, and SHALL exit 2 for `stop` and 1
for `pre-push` on failure. For `stop`, it SHALL exit 0 without checking when the hook input on
standard input has `stop_hook_active` set, so an agent is sent back at most once per attempt to
finish.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_hook_exit_contract

#### Scenario: Agent finishes on a red gate

- **WHEN** an agent tries to stop while a changed model's check fails
- **THEN** the Stop hook exits 2 and the agent receives the report

- Implementation: src/main.rs

### Requirement: Counterexamples are shown

When a property expected to hold fails, the text report SHALL include the counterexample states the
tool printed, and the JSON result SHALL carry them as `trace`.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_reports_counterexample

#### Scenario: Violated invariant

- **WHEN** TLC finds a counterexample for a `holds` link
- **THEN** the report shows the states leading to the violation under that requirement

### Requirement: Trace export

`specify trace export` SHALL write ITF traces of every Quint model that a requirement expects to
hold into `formal/traces/<module>/`, sampled with a fixed seed and without timestamps, so
conformance tests can replay them against the implementation and the files can be committed.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_exports_deterministic_traces
- Implementation: src/checks/report.rs

#### Scenario: Reproducible traces

- **WHEN** `trace export` runs twice with the same seed on an unchanged model
- **THEN** it writes identical files

### Requirement: Traceability report

The gate's text output SHALL show one row per requirement with its model checks, its before models
and its `Verify:` tests, followed by every reason the gate is closed, and SHALL state that results
cover only the linked evidence. TypeScript, Rust, mutation and architecture checks SHALL be
identified separately from model checks.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_reports_counterexample

#### Scenario: Reading the verdict

- **WHEN** a user runs `specify gate --format text`
- **THEN** each requirement appears once with model, before-model and test columns

- Implementation: src/checks/report.rs
- Implementation: src/main.rs

### Requirement: Rust trace replay

Specify's CI SHALL replay seeded Quint verdict traces against the executable Rust verdict via Quint
Connect and check that discarding a result breaks conformance.

- Formal: none (trace sampling checks the Rust implementation)
- Verify: test gate/Rust trace replay
- Implementation: verification/quint-connect/verdict.rs

#### Scenario: Incorrect consumer

- **WHEN** the replay consumer discards the verdict
- **THEN** the negative control detects the discrepancy

### Requirement: Shadow verification replay

Specify SHALL replay frozen claims separately from the gate, report simulated trust and grant no
proof credit.

- Formal: none (fixture replay exercises CLI and packaged decision paths without a live verifier)
- Verify: test shadow pilot replays frozen observations
- Test-source: scripts/shadow.test.mjs
- Implementation: src/checks/shadow.rs
- Implementation: src/main.rs
- Implementation: src/commands.json

#### Scenario: A caller relies on an unverified premise

- **WHEN** a required premise is missing, cyclic or incompatible
- **THEN** the dependent claim remains inconclusive and the report names the reason

#### Scenario: A negative control times out

- **WHEN** the original passes but the mutant times out
- **THEN** the control earns no credit and the requirement cannot be satisfied

#### Scenario: Every required claim passes

- **WHEN** each policy claim has one bound production result covering its domain and callers,
  grounded premises and a matching isolated negative control
- **THEN** replay reports satisfied

#### Scenario: A defect and an incomplete claim coexist

- **WHEN** one bound observation reports a counterexample and another lacks evidence
- **THEN** replay reports violated

### Requirement: Required linters

When `linters.required` is set in `formal/specify.json`, the gate SHALL treat every production
language without an enforced linter as a policy problem. A language MAY be waived only with a
language, reason and reviewer that the base revision already carries.

- Formal: none (read-only inventory of configuration and CI text, covered by a gate test)

#### Scenario: Missing linter

- **WHEN** linters are required and a Python source has no linter that CI or a hook runs
- **THEN** a strict or incremental gate closes with the setup step and a warn gate reports it

#### Scenario: Self-approved waiver

- **WHEN** the change under review adds a waiver for that language
- **THEN** the gate still closes until the base revision carries the same waiver

#### Scenario: Not configured

- **WHEN** `linters.required` is absent
- **THEN** the gate reports no linter problems and `linters` is null in its JSON output

- Implementation: src/workflow/linters.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Test-source: src/checks/tests.rs
- Verify: test checks::tests::linters_required_in_gate

### Requirement: Gate run records

Every `specify gate` run in a Git repository SHALL keep a record in Git. Records MUST NOT hold file
contents or the raw host name, and recording MUST NOT change the verdict.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_run_records_are_written
- Verify: test gate_records_opt_out
- Verify: test gate_recording_never_fails_the_gate

#### Scenario: Two runs on one commit

- **WHEN** the gate runs twice on the same commit
- **THEN** a note under `refs/notes/specify-gate` and a file in the Git common directory keep both
  records, each with its time, commit, branch, hashed host name, version, policy, verdict, wall time
  and failing reason codes with requirement IDs, and no messages

#### Scenario: Opt-out

- **WHEN** `SPECIFY_GATE_RECORD=0` or `gate.record: false` is set
- **THEN** no record is written

#### Scenario: Records cannot be written

- **WHEN** the record cannot be saved or pushed
- **THEN** the gate warns and returns the verdict it reached

- Test-source: tests/records.rs
- Implementation: src/checks/records.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/main.rs

### Requirement: Shared gate records

With `--push-records` or `gate.pushRecords`, the gate SHALL merge the records on `origin` with the
local ones and push `refs/notes/specify-gate`, so that machines pushing at the same time lose no
record.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_records_merge_across_machines
- Implementation: src/checks/records.rs

#### Scenario: Concurrent machines

- **WHEN** two clones push records for the same commit at the same time
- **THEN** the remote holds every record from both

### Requirement: Gate statistics

`specify gate-stats` SHALL fetch the records and report pass rate, failures by reason and p50 and
p95 wall time, overall, by week and by host hash, counting each record once. `--since` SHALL limit
the dates and `--json` SHALL print the numbers as JSON.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_stats_aggregate
- Verify: test gate_records_merge_across_machines
- Implementation: src/checks/records.rs

#### Scenario: Same record in two places

- **WHEN** a record is in both the local file and a note
- **THEN** it is counted once

### Requirement: Waivers need approval

A change that adds a `Formal: none` waiver, replaces a requirement's formal link with one or changes
a waiver's reason MUST NOT pass unless the waiver is approved. A waiver on the target branch is
approved. Otherwise a login in the target's `waivers.approvers` MUST have an approving pull request
review of a commit that carries the same waiver.

#### Scenario: New waiver

- **WHEN** the gate runs on a change that adds a waiver nobody approved
- **THEN** it fails under `strict` and `incremental`, warns under `warn` and in hooks, and names who
  must approve

#### Scenario: Approved, then edited

- **WHEN** a listed reviewer approves the pull request and the reason changes afterwards
- **THEN** the new reason needs approval

#### Scenario: Approver added by the change

- **WHEN** `waivers.approvers` is missing on the target branch
- **THEN** no review approves a new waiver

#### Scenario: Waiver list

- **WHEN** the gate or `converge` runs
- **THEN** the gate's Markdown list shows every waiver with its reason, whether it is new or changed
  and its approval, and `converge` reports unapproved ones as advisory

- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=Waivers
- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=WaiversBefore expect=fails
- Verify: test waivers_replay
- Verify: test waiver_approval_by_listed_reviewer
- Verify: test waiver_approval_target_branch
- Verify: test waiver_approvers_come_from_the_target
- Verify: test waiver_list_for_the_pull_request
- Implementation: src/checks/waivers.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/actions/converge.rs

### Requirement: Gate records wait for a writable repository

When the Git common directory cannot take a gate record, the record MUST be kept elsewhere and moved
into the notes by a later run or `gate-stats`, without losing or doubling it.

#### Scenario: Read-only common directory

- **WHEN** the gate runs in a linked worktree whose common directory is read-only
- **THEN** it keeps the record in the worktree's Git directory, the user's cache or the worktree's
  `.specify/cache`, in that order, and warns where

#### Scenario: Collection

- **WHEN** a later gate run or `gate-stats` can write the common directory
- **THEN** the waiting records of every worktree are appended to the notes and removed from where
  they waited, and an interrupted collection repeats without doubling a record

- Formal: quint formal/GateRecords.qnt noneLostOrDoubled main=GateRecords
- Formal: quint formal/GateRecords.qnt noneLostOrDoubled main=GateRecordsBefore expect=fails
- Verify: test gate_records_wait_while_the_common_directory_is_read_only
- Implementation: src/checks/records.rs
