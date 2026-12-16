# Impact Specification

## Purpose

Connect requirements to files, reviewed expectations and the executions that exercise them.

## Requirements

### Requirement: Detect changed obligations

Specify SHALL report affected requirements and unmapped files against a Git base. Strict gates SHALL
require a matching changed OpenSpec delta for edits to existing intent, selectors, evidence
bindings, reviewed plans, dependencies, model helpers and exploration bounds, even after relocking.

- Formal: none (observes Git and file contents)
- Implementation: src/workflow/reports.rs
- Implementation: src/checks/lock.rs
- Test-source: src/workflow/tests.rs
- Verify: test impact detects

#### Scenario: Replacing the test

- **WHEN** an author changes a linked selector to a passing unrelated test and updates the lock
- **THEN** comparison with the base still identifies the requirement for review

#### Scenario: Editing an implementation

- **WHEN** an implementation or test file changes without a change to the contract
- **THEN** impact requests fresh evidence and the contract can stay unchanged

- Implementation: src/main.rs

### Requirement: Fresh native evidence

A strict gate SHALL reject missing bound files, unsuccessful requirement-specific evidence or a
configured receipt that no longer matches its declared inputs and reports. Hooks MAY defer report
validation until native tests have run.

- Formal: none (consumes native reports)
- Implementation: src/checks/evidence.rs
- Test-source: src/checks/tests.rs
- Verify: test gate checks bound evidence
- Verify: test gate/Evidence receipt

#### Scenario: A stale run

- **WHEN** a tester changes an implementation after writing the receipt
- **THEN** the strict gate requests a fresh run

- Implementation: src/main.rs
