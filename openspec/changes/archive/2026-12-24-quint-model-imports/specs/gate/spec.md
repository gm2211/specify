## ADDED Requirements

### Requirement: Lock covers Quint model inputs

The lock SHALL hash each linked Quint file and every file it imports with `from`, directly or
through other imports, and record its exploration bounds. A change to any of them against the base
lock SHALL be a weakening unless an OpenSpec delta names the requirement.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/checks/lock.rs
- Implementation: src/checks.rs

#### Scenario: Imported helper changes

- **WHEN** a transition helper in an imported file changes and the local lock is refreshed
- **THEN** the strict gate fails with `model-changed` against the base lock

#### Scenario: Import outside the project

- **WHEN** a model imports a file outside the project root
- **THEN** the lock records it as `missing` and its contents are not compared

#### Scenario: Version 1 base lock

- **WHEN** the lock at the base ref is version 1
- **THEN** the gate warns that model files, bounds, tests and intent cannot be compared

- Verify: test gate_requires_delta_for_model_and_bound_changes
- Verify: test gate_warns_that_a_version_one_base_lock_hides_reviewed_inputs
