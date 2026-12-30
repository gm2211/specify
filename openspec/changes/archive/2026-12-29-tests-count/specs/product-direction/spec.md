## ADDED Requirements

### Requirement: Tests count under strict

Under strict a requirement whose linked `Verify:` test passes SHALL count as covered. Only
requirements marked as invariants SHALL still need a formal model. Waivers SHALL be for requirements
with neither a test nor a model.

Source (2026-12-29), asked whether a passing linked test should count at strict, with models only
for invariants, Giulio answered:

> Tests count

- Verify: test strict_gate_counts_a_passing_test

#### Scenario: Tested requirement

- **WHEN** a requirement that is not marked `Invariant: yes` has a passing `Verify: test`
- **THEN** the strict gate needs no model or waiver for it

#### Scenario: Invariant

- **WHEN** a requirement is marked `Invariant: yes`
- **THEN** it needs a `Formal:` link or an approved waiver even with a passing test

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
