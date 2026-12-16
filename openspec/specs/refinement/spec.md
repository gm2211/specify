# refinement Specification

## Purpose

Check a finite set of approved input/output cases against observations collected by native tests.

## Requirements

### Requirement: Finite case coverage

`specify refine` SHALL require one actual outcome per approved input under each selected OpenSpec
requirement. Empty selections, unknown requirements, duplicates, missing cases, extra cases and
contradictory outcomes SHALL fail. Reports SHALL distinguish observed agreement from a proof over
all possible inputs.

- Formal: none (finite comparison of reports)
- Implementation: src/actions/evidence.rs
- Test-source: src/actions/tests.rs
- Verify: test refinement/Finite case coverage

#### Scenario: An omitted pair

- **WHEN** the reviewed contract lists ten pairs but only nine have observations
- **THEN** the check names the missing input and fails even if the other nine outputs match

#### Scenario: Counterexample

- **WHEN** the implementation accepts an unavailable tool for a property expected to hold
- **THEN** the check shows the input and both expected and actual outputs

### Requirement: Evidence identity

Refinement evidence SHALL carry the SHA-256 of the reviewed contract and each declared source and
build artifact. Missing, stale or out-of-project inputs SHALL fail.

- Formal: none (filesystem and report checks)
- Implementation: src/actions/evidence.rs
- Test-source: src/actions/tests.rs
- Verify: test refinement/Evidence identity

#### Scenario: Stale evidence

- **WHEN** a caller or embedded module changes without regenerating the report
- **THEN** the comparison fails even if the recorded outcomes still match

- Implementation: src/main.rs
- Implementation: scripts/test-refinement.sh

- Implementation: scripts/build-verdict.sh
- Implementation: scripts/refinement.rs
