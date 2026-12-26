## MODIFIED Requirements

### Requirement: Project architecture coverage

For supported production code strict and incremental gates SHALL require AEL source ownership, a
dependency restriction and a rejected forbidden import even without a requirement link. Warn mode
SHALL report project gaps.

#### Scenario: Project inventory

- **WHEN** an owner runs `assess` or `status`
- **THEN** Specify reports uncovered files and missing restrictions separately from behavioral links
- **AND** unsupported languages need a reason and reviewer without excusing supported code

#### Scenario: Incremental migration

- **WHEN** initialization or upgrade encounters supported sources
- **THEN** it guides modeling without overwriting existing boundaries or inventing rules
- **AND** only unchanged recorded gaps may remain under incremental policy

#### Scenario: Large project

- **WHEN** a project has about a thousand supported sources
- **THEN** ownership comes from as few AEL contract runs as the argument and output limits allow
- **AND** a single run covers them, not one run per 128 files

- Formal: none (project discovery and external tool execution require integration checks)
- Verify: test architecture::contract_batches_bound_argv_not_file_count
- Verify: test checks::tests::architecture_without_links
- Verify: test checks::tests::architecture_control_must_fail_at_injected_import
- Verify: test architecture::contract_coverage
- Verify: test workflow::tests::architecture_debt
- Test-source: src/workflow/tests.rs
- Verify: test actions::tests::architecture_migration
- Implementation: src/architecture.rs
- Implementation: src/checks/control.rs
- Implementation: src/checks.rs
- Implementation: src/actions/install.rs
- Implementation: src/workflow/debt.rs
- Implementation: src/workflow/reports.rs
- Implementation: src/common.rs
- Implementation: src/main.rs
- Test-source: src/checks/tests.rs

#### Scenario: Adoption omitted architecture

- **WHEN** a Go project has only behavioral checks and no architecture model
- **THEN** the incremental gate fails and identifies the missing architecture work

#### Scenario: Control stopped working

- **WHEN** a model accepts production code and also accepts the forbidden import injected in an
  isolated copy
- **THEN** the strict gate rejects its architecture evidence
