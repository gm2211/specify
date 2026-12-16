## ADDED Requirements

### Requirement: Telemetry scope

Discovery SHALL accept events without requirement IDs as unlinked observations. Conformance SHALL
require IDs. Both SHALL summarize groups, sample sizes, supplied sources, timestamp coverage,
observation bounds and blind spots without inferring deployment freshness.

- Formal: none (finite sample aggregation)
- Implementation: src/actions/observations.rs
- Implementation: src/actions.rs
- Test-source: src/actions/tests.rs
- Verify: test actions::tests::telemetry_scope

#### Scenario: Missing time

- **WHEN** observations include only partial timestamps
- **THEN** reports distinguish the dated subset from the complete sample
