## ADDED Requirements

### Requirement: Boundary lint export

`specify boundaries --linter <eslint|depguard|import-linter>` SHALL derive native linter rules from
the components and forbidden dependencies that `ael map` reports. Rules SHALL forbid only direct
imports, as AEL does. Rust SHALL NOT be exported, since Clippy cannot express module boundaries
inside a crate. Specify does not run the linter.

#### Scenario: Gateway package

- **WHEN** `.ael` lets the API reach the database only through the store
- **THEN** the exported rules reject an API import of the database and allow the store's

- Formal: none (rendering of an external tool's report, covered by native tests)
- Implementation: src/architecture/lint.rs
- Implementation: src/checks.rs
- Implementation: src/main.rs
- Test-source: src/architecture/lint.rs
- Verify: test architecture::lint::tests::boundary_lint_export
- Verify: test architecture::lint::tests::boundary_region_update
- Verify: test architecture::lint::tests::boundary_exports_in_gate

#### Scenario: No package path

- **WHEN** an owned glob has no literal package or module prefix, or Go has no root `go.mod`
- **THEN** the rule is skipped with a reason instead of guessed

#### Scenario: Write and check

- **WHEN** `--write` names a JSON file
- **THEN** the file is written whole, and any other file changes only between its
  `# specify:begin:boundaries` and `# specify:end:boundaries` lines
- **AND** `--check` exits 1 when the file differs

#### Scenario: Stale export

- **WHEN** `.ael` changes and a file listed in `architecture.lintExports` still has the old rules
- **THEN** the gate reports the file and the command that refreshes it

#### Scenario: Rust sources

- **WHEN** the project has Rust sources
- **THEN** no Rust rules are exported and the output says that AEL enforces Rust boundaries

## MODIFIED Requirements

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI. Check scripts SHALL have their own
component. The CLI SHALL own feedback, assessment and PR previews.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks
- Implementation: src/checks/adapters.rs
- Decision: .ael/system.k

#### Scenario: Review modules

- **WHEN** AEL checks Specify
- **THEN** the verification core owns change review and catalog loading

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails
