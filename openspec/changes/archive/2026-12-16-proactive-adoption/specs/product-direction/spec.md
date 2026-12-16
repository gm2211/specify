## ADDED Requirements

### Requirement: Proactive adoption

Specify SHALL guide agents to improve specification coverage, investigate correctness and compare
observed production behavior with intent, including when requirements are missing.

Source (2026-12-16)

> this + spec coverage of current behavior / properties / invariants

> we should also encourage usage of logs and metrics to observe prod behavior against current spec
> (or no spec)

- Formal: none (agent guidance and reporting)
- Verify: test workflow::tests::proactive_assessment

#### Scenario: Existing verification

- **WHEN** an agent adopts or upgrades Specify in a project with existing proofs
- **THEN** it is guided to challenge a production caller and identify uncovered behavior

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
