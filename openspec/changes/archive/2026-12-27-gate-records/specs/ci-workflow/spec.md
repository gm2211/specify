## ADDED Requirements

### Requirement: Gate run records from CI

The reusable workflow SHALL push the run's gate records to `refs/notes/specify-gate` from a job that
runs no project code, using the permissions the caller grants. The job running the gate SHALL keep a
read-only token. Without `contents: write` the push SHALL be skipped without failing the run.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Verify: test ci-workflow/Gate run records

#### Scenario: Read-only caller

- **WHEN** the calling job grants only `contents: read`
- **THEN** the run passes or fails on the gate alone
