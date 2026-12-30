## MODIFIED Requirements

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

- **WHEN** requirements exist but none has a link or a waiver
- **THEN** the gate fails under either policy

#### Scenario: Changed recorded gap

- **WHEN** a change edits a file bound to a requirement whose coverage gap the baseline records
- **THEN** a warn gate reports the changed gap and does not fail on it
- **AND** an incremental or strict gate fails

- Implementation: src/formal/policy.rs
- Implementation: src/checks.rs
- Caller: src/checks.rs

- Implementation: src/common.rs
