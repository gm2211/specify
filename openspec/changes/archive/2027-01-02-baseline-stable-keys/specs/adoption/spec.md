## MODIFIED Requirements

### Requirement: Source budget

A baseline SHALL fingerprint unbound sources and existing coverage gaps. A gate SHALL reject
expanded debt, except that under `warn` it SHALL report a changed, already recorded coverage gap as
a warning. Resolved debt SHALL NOT fail the gate: it SHALL warn to retire it with
`baseline --refresh`. A refresh MUST NOT accept new gaps.

A baseline SHALL key each recorded coverage gap by its requirement, its rule and, for a per-property
rule, its property, never by message text. It SHALL read a version 1 baseline, which keyed gaps by
message, as the same gaps with the same hashes. `upgrade`, and so `converge`, SHALL rewrite a
version 1 baseline in place, and a gate SHALL accept that rewrite against a base that still has
version 1.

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

#### Scenario: Reworded gap message

- **WHEN** a project upgrades with a version 1 baseline whose gap messages a release reworded
- **THEN** each unchanged recorded gap still matches, with no new-gap finding at any policy
- **AND** `upgrade` rewrites the baseline to version 2, which the gate accepts against a version 1
  base
- **AND** a new or changed gap still fails

- Implementation: src/workflow/debt.rs
- Implementation: src/actions/install.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Source budget
- Verify: test resolved_debt_only_warns
- Verify: test warn_changed_gaps
- Verify: test legacy_baseline_keys
