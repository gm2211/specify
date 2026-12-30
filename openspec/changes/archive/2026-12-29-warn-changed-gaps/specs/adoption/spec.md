## MODIFIED Requirements

### Requirement: Source budget

A baseline SHALL fingerprint unbound sources and existing coverage gaps. A gate SHALL reject
expanded debt, except that under `warn` it SHALL report a changed, already recorded coverage gap as
a warning. Resolved debt SHALL NOT fail the gate: it SHALL warn to retire it with
`baseline --refresh`. A refresh MUST NOT accept new gaps.

#### Scenario: Regenerating debt

- **WHEN** an agent adds a source and edits the baseline to match
- **THEN** comparison with the committed base rejects the new exemption

#### Scenario: Paid-down debt

- **WHEN** a change binds a source the baseline recorded, without refreshing the baseline
- **THEN** the gate passes with a warning to run `baseline --refresh`
- **AND** a new unbound source or an edited recorded one still fails

#### Scenario: Changed recorded gap under warn

- **WHEN** a warn gate finds a recorded coverage gap whose bound file changed
- **THEN** it reports the gap as a warning
- **AND** a coverage gap the baseline does not record still fails

- Formal: none (Git and filesystem comparisons)
- Implementation: src/workflow/debt.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Source budget
- Verify: test resolved_debt_only_warns
- Verify: test warn_changed_gaps
