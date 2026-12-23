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
