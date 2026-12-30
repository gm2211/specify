## ADDED Requirements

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

## MODIFIED Requirements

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
