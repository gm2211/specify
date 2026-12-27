## ADDED Requirements

### Requirement: Countable gate outcomes

Specify SHALL record gate runs from every machine so that failure rates and reasons can be gathered
in one place.

Source (2026-12-27), replying to a report that gate runs could not be counted across machines:

> let's fix this

- Formal: none (product decision)
- Verify: test gate_records_merge_across_machines

#### Scenario: Several machines

- **WHEN** machines push their records and someone runs `gate-stats`
- **THEN** the runs of all of them are counted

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
