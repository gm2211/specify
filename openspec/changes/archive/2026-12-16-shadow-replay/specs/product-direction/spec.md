## ADDED Requirements

### Requirement: Experimental verification rollout

Specify SHALL keep experimental verification separate from release decisions while evaluating the
reviewed design in stages.

> go back and forth (new fable session each time) till you converge

> implement and ship

- Formal: none (rollout boundary exercised through both command entry points)
- Verify: test shadow pilot replays frozen observations
- Test-source: scripts/shadow.test.mjs

#### Scenario: Running the accepted pilot

- **WHEN** an operator replays a frozen verification experiment
- **THEN** its simulated verdict is separate from the existing gate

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
