## ADDED Requirements

### Requirement: Linters for every language

Specify SHALL make it clear when a project's languages lack linters, for all languages. Agents read
the linters' output. Specify points out what to set up and does not run linters or score code.

Source (2026-12-19), asked whether Specify should add code quality scoring

> yeah, for all languages

> uhm.. agents read reports, specify should help make it clear we need to setup linters

- Formal: none (product decision)
- Verify: test workflow::tests::linter_setup_per_language

#### Scenario: Agent adopts Specify

- **WHEN** an agent assesses a repository whose languages have no enforced linter
- **THEN** the assessment and agent instructions direct it to set one up and read its output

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
