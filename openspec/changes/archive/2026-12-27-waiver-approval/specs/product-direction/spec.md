## ADDED Requirements

### Requirement: Waivers are not self-approved

An agent SHALL NOT be able to excuse a requirement from modeling on its own authority.

Source (2026-12-27), replying to a report that a project's waivers had grown from 5 to 32

> what's a waiver? sounds like letting agents cheat

- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=Waivers
- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=WaiversBefore expect=fails
- Verify: test waiver_approval_by_listed_reviewer

#### Scenario: Agent adds a waiver

- **WHEN** an agent's change adds `Formal: none` and no listed reviewer approves it
- **THEN** the gate is closed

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
