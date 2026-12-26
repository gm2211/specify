## MODIFIED Requirements

### Requirement: Weakening needs a change proposal

The gate SHALL compare the specs with the lock at the base ref (`--base`, default `HEAD`). A removed
requirement or link, a waiver replacing links, a flipped expectation, an edited property or a
changed `Verify:` selector SHALL be a weakening unless an active or archived delta changed in the
same diff names that requirement. Requirements unchanged since HEAD forked from the base SHALL NOT
count.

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

#### Scenario: Target moved on

- **WHEN** the target branch changed a requirement, with its own proposal, after this branch forked
  and this branch left that requirement alone
- **THEN** the gate reports no weakening for it
- **AND** a requirement this branch changes itself still needs a proposal

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test gate_requires_delta_for_weakening
- Verify: test gate_ignores_target_spec_changes_the_branch_did_not_make
