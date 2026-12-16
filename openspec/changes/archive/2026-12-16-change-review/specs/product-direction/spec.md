## ADDED Requirements

### Requirement: Agent change reconciliation

Specify SHALL help agents plan changes and account for behavior through review, history, legacy
compatibility and optional independent assessment.

Source (2026-12-16), "what can we change in specify so that agents are more compliant", then "do it"
in response to the proposal for mandatory review, CI enforcement, YAML support, planning context,
changed symbols, a historical audit and independent review.

- Formal: none (product decision)
- Verify: test review::tests::reconcile_changes

#### Scenario: Review a proposed change

- **WHEN** an agent changes production behavior
- **THEN** the workflow asks for a corresponding decision and evidence before completion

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
