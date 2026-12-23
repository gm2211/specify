## ADDED Requirements

### Requirement: Boundaries in native linters

Specify SHALL let a project enforce its architecture boundaries in its own linters, such as
golangci-lint, ESLint and import-linter, with `.ael` as the single source of those rules. Specify
generates and checks the rules and does not run the linters.

Source (2026-12-23), sharing a note on custom golangci-lint and dylint boundary rules

> Let's incorporate smth like this

#### Scenario: Boundary in the editor

- **WHEN** a project models a forbidden dependency in `.ael` and exports it
- **THEN** its own linter reports the forbidden import with the component that forbids it

- Formal: none (product decision)
- Verify: test architecture::lint::tests::boundary_lint_export

## MODIFIED Requirements

### Requirement: Native Rust implementation

Specify SHALL implement the existing command and verification behavior in Rust.

Source (2026-12-16)

> rewrite all of specify's typescript to rust while preserving its spec

- Formal: none (implementation language and integration are checked by the build and native tests)
- Implementation: src/main.rs
- Implementation: src/actions.rs
- Implementation: src/workflow.rs
- Dependency: Cargo.lock
- Test-source: tests/cli.rs

#### Scenario: Existing users

- **WHEN** a project runs the native CLI with its existing requirements and reports
- **THEN** the CLI preserves command names, output formats, evidence rules and exit statuses

- Verify: test formal-check/Verus process exit
- Verify: test gate_hook_exit_contract
