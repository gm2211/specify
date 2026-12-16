## ADDED Requirements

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

- Formal: none (project discovery and external tool execution require integration checks)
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

## MODIFIED Requirements

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI. Check scripts SHALL have their own
component. The CLI SHALL own feedback submission and PR previews.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks
- Implementation: src/checks/adapters.rs
- Decision: .ael/system.k

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails
