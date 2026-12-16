# observations Specification

## Purpose

Discover relationships in application executions and challenge reviewed claims using those
executions.

## Requirements

### Requirement: Candidate discovery

`specify discover` SHALL group observations by requirement and operation, report repeatable
conditional values and equalities with sample counts, and keep candidates advisory.

- Formal: none (inference over finite observations)
- Implementation: src/actions/observations.rs
- Test-source: src/actions/tests.rs
- Verify: test observations/Candidate discovery

#### Scenario: Repetition

- **WHEN** every recorded case contains the same inputs
- **THEN** the command cannot infer a general input-to-output relation from repetition alone

### Requirement: Observed conformance

`specify conform` SHALL check selected observations against independently supplied rules. Every
selected event must match a rule and every selected rule must have a witness. Missing fields,
forbidden outcomes and broken trace continuity SHALL fail the check. The result covers only the
observed sample.

- Formal: none (finite evidence check)
- Implementation: src/actions/observations.rs
- Test-source: src/actions/tests.rs
- Verify: test observations/Observed conformance

#### Scenario: Broken transition

- **WHEN** an event in a trace starts in a different state from the preceding event's final state
- **THEN** the report identifies the offending observation line

#### Scenario: Untested premise

- **WHEN** no event reaches a rule's premise
- **THEN** the command reports an unwitnessed rule and exits nonzero

- Implementation: src/main.rs
- Implementation: scripts/observe-exits.sh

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
