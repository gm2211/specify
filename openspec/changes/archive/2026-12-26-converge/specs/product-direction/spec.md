## ADDED Requirements

### Requirement: Idempotent convergence

Specify SHALL let an agent bring any project up to the latest guidance with one idempotent command
that applies mechanical steps and lists judgment calls.

Source (2026-12-26)

> make sure they are up-to-date with the latest specify guidance (including any spec migration +
> addition of invariants, linters, ...)

> ideally all of this would be possible with an idem-potent command/tool driven by an agent.

- Formal: none (product decision)
- Verify: test converge::tests::converge_is_idempotent

#### Scenario: Fleet upgrade

- **WHEN** an agent runs `converge` on a project that already follows the current guidance
- **THEN** nothing changes and the project reports converged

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
