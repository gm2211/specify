## MODIFIED Requirements

### Requirement: Coverage policy

The gate SHALL report a finding for every requirement that has neither a `Formal:` link nor a
`Formal: none (<reason>)` waiver, and for every requirement that has both. A waiver without a reason
SHALL be an invalid line.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/policy.ts

#### Scenario: Unlinked requirement under the strict policy

- **WHEN** a requirement has no `Formal:` line and the policy is `strict`
- **THEN** the gate fails and names the requirement

#### Scenario: Waived requirement

- **WHEN** a requirement carries `Formal: none (pure input/output, covered by tests)`
- **THEN** the gate reports it as waived and raises no finding for it

### Requirement: Policy strictness

The gate SHALL read `strict`, `incremental` or `warn` from `formal/specify.json` (default `warn`),
overridable with `--policy`. Incremental applies strict rules except for unchanged baseline
findings. Policy, Verify and lock issues warn under `warn`. Failed checks and invalid lines SHALL
fail under every policy.

- Formal: lemmascript src/formal/policy-strictness.ts
- Verify: test Policy strictness puts invalid Verify links
- Verify: test strict gate: closes on policy findings

#### Scenario: Existing project

- **WHEN** a project has no `formal/specify.json` and one unlinked requirement
- **THEN** the gate lists the requirement as a warning and still passes when every check passes

#### Scenario: Nothing linked

- **WHEN** requirements exist but none has a link or a waiver
- **THEN** the gate fails under either policy

- Implementation: src/formal/policy-strictness.ts
- Implementation: src/formal/config.ts
- Caller: src/formal/gate.ts

### Requirement: Verify links read test reports

A `Verify: test <name>` line SHALL pass only when the project's test reports (JUnit XML or TAP, from
`testReports` or `--test-report`) hold a test case whose name contains `<name>`, with at least one
match passed and none failed. Every requirement with a formal link SHALL have a `Verify:` line.
Specify MUST NOT run tests itself; `--skip-verify` leaves test results out of the verdict.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Linked test is missing

- **WHEN** no test case in the reports matches a `Verify:` name
- **THEN** that link is reported as `missing`

#### Scenario: No report

- **WHEN** no configured report file exists
- **THEN** every `Verify:` link is reported as `no-report`

- Implementation: src/formal/verify.ts

### Requirement: Drift lock

`specify lock` SHALL record each main requirement's waiver or links, expectations and hashes in
`formal/specify.lock`. Hash whole Quint definitions through nested declarations and blank lines,
whole Lean files (the approved file for comparisons), linked Rust and TypeScript files, mutation
recipes and the AEL configuration. The gate SHALL report missing or stale locks.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/lock.ts

#### Scenario: Edit after a blank line

- **WHEN** a property's definition has several paragraphs and only a later paragraph is edited
- **THEN** the property's hash in the lock changes

#### Scenario: Links changed without relocking

- **WHEN** a `Formal:` line is added and `specify lock` is not run
- **THEN** the gate reports that the lock does not match the specs

### Requirement: Passing checks are cached

For Quint and Lean without a challenge, the gate SHALL reuse a passing check's stored outcome (under
`.specify/cache/gate`) instead of running the tool, while the check, the model files and the tool's
`--version` output are unchanged. Failing checks SHALL always re-run, an unreadable tool version
SHALL disable caching, and `--no-cache` SHALL bypass it.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/cache.ts

#### Scenario: Unchanged model

- **WHEN** the gate runs twice on the same models and tool version
- **THEN** the second run reports its passing checks as reused from the cache

### Requirement: Active changes are checked

The gate SHALL run the `Formal:` links in the delta specs of every active OpenSpec change (each
directory under `openspec/changes` except `archive`) and apply the policy to each change's overlay,
without a `--change` option.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/gate.ts
- Caller: src/cli/commands/gate.ts

#### Scenario: Pending proposal

- **WHEN** an active change adds a requirement with a `Formal:` link
- **THEN** the gate runs that link and labels the result with the change's name

### Requirement: Hook mode

With `--hook stop` or `--hook pre-push`, the gate SHALL write its report to standard error only when
it fails, SHALL NOT fail for a check whose tool is not installed, and SHALL exit 2 for `stop` and 1
for `pre-push` on failure. For `stop`, it SHALL exit 0 without checking when the hook input on
standard input has `stop_hook_active` set, so an agent is sent back at most once per attempt to
finish.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Agent finishes on a red gate

- **WHEN** an agent tries to stop while a changed model's check fails
- **THEN** the Stop hook exits 2 and the agent receives the report

- Implementation: src/cli/commands/gate.ts

### Requirement: Trace export

`specify trace export` SHALL write ITF traces of every Quint model that a requirement expects to
hold into `formal/traces/<module>/`, sampled with a fixed seed and without timestamps, so
conformance tests can replay them against the implementation and the files can be committed.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/trace.ts

#### Scenario: Reproducible traces

- **WHEN** `trace export` runs twice with the same seed on an unchanged model
- **THEN** it writes identical files

### Requirement: Traceability report

The gate's text output SHALL show one row per requirement with its model checks, its before models
and its `Verify:` tests, followed by every reason the gate is closed, and SHALL state that results
cover only the linked evidence. TypeScript, Rust, mutation and architecture checks SHALL be
identified separately from model checks.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Reading the verdict

- **WHEN** a user runs `specify gate --format text`
- **THEN** each requirement appears once with model, before-model and test columns

- Implementation: src/formal/report.ts
- Implementation: src/cli/output.ts
- Implementation: src/cli/field-selector.ts

### Requirement: Rust trace replay

Specify's CI SHALL replay seeded Quint verdict traces against the executable Rust verdict via Quint
Connect and check that discarding a result breaks conformance.

- Formal: none (trace sampling checks the Rust implementation)
- Verify: test gate/Rust trace replay
- Implementation: verification/quint-connect/verdict.rs

#### Scenario: Incorrect consumer

- **WHEN** the replay consumer discards the verdict
- **THEN** the negative control detects the discrepancy
