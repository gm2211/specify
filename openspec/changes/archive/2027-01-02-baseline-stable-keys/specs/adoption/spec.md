## ADDED Requirements

### Requirement: Stable baseline keys

A baseline SHALL key each recorded coverage gap by its requirement, its rule and, for a per-property
rule, its property, never by message text. It SHALL read a version 1 baseline, which keyed gaps by
message, as the same gaps with the same hashes. `upgrade`, and so `converge`, SHALL rewrite a
version 1 baseline in place, and a gate SHALL accept that rewrite against a base that still has
version 1.

#### Scenario: Reworded gap message

- **WHEN** a project upgrades with a version 1 baseline whose gap messages a release reworded
- **THEN** each unchanged recorded gap still matches, with no new-gap finding at any policy
- **AND** `upgrade` rewrites the baseline to version 2, which the gate accepts against a version 1
  base
- **AND** a new or changed gap still fails

- Implementation: src/workflow/debt.rs
- Implementation: src/actions/install.rs
- Implementation: src/common.rs
- Test-source: src/workflow/tests.rs
- Verify: test legacy_baseline_keys
