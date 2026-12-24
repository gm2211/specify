## ADDED Requirements

### Requirement: Review records as history

Specify SHALL let a project keep each change review in its repository as a lasting record.

Source (2026-12-24), on where the review record lives for the long term

> both the task + ADR-style folder in the repo (near the spec folder?)

- Formal: none (product decision)
- Verify: test review::tests::a_folder_keeps_one_record_per_change

#### Scenario: Look back at a change

- **WHEN** a change merges in a project that keeps a record folder
- **THEN** its decisions and reasons remain in the repository beside the specs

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
