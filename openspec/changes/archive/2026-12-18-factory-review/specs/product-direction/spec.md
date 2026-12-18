## ADDED Requirements

### Requirement: Factory change review

Specify SHALL let a software factory produce the change review as evidence without slowing merges.

Source (2026-12-16)

> I don't wanna slow down my factory, but it feels like we want to do something, maybe we need a
> first class integration with Argos (our software factory)

Source (2026-12-18)

> the spec has to be committed though

- Formal: none (product decision)
- Verify: test review::tests::reviewer_authors_a_record_outside_the_tree

#### Scenario: A factory reviews a change

- **WHEN** a factory reviews a branch whose spec delta is committed with the code
- **THEN** its own reviewer can supply validated decisions without committing the record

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
