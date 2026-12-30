## MODIFIED Requirements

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
- Implementation: src/common.rs
- Implementation: src/main.rs
- Test-source: src/architecture/lint.rs
- Verify: test architecture::lint::tests::boundary_lint_export
- Verify: test architecture::lint::tests::lint_exports_config_accepted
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

#### Scenario: Listed exports

- **WHEN** `formal/specify.json` sets `architecture.lintExports` to a list, empty or of entries with
  a supported `linter` and a project-relative `path`
- **THEN** the configuration loads, and any other value is rejected with the expected shape

#### Scenario: Rust sources

- **WHEN** the project has Rust sources
- **THEN** no Rust rules are exported and the output says that AEL enforces Rust boundaries
