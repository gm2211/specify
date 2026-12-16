## ADDED Requirements

### Requirement: Reconcile known gaps

Status and gate SHALL list known gaps. Impact SHALL filter by path. Strict and incremental gates
SHALL require a fresh proposal reason to defer affected gaps or resolve removed entries.

- Formal: none (Git integration test)
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/workflow/debt.rs
- Implementation: src/workflow/reports.rs
- Test-source: tests/cli.rs
- Verify: test known_gaps

#### Scenario: An agent edits the policy

- **WHEN** a tracked source changes and no proposal accounts for its open issue
- **THEN** the strict gate closes and names the issue and next action

#### Scenario: Work proceeds with a deferral

- **WHEN** a changed proposal adds a deferral with a reason for the issue
- **THEN** the gate reports that reason and keeps the gap visible for future work
