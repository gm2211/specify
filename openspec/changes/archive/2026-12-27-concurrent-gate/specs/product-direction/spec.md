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

## ADDED Requirements

### Requirement: Concurrent checks by default

The gate SHALL run several checks at once by default instead of one at a time, as long as concurrent
runs reach the same verdicts as serial ones.

Source (2026-12-27), asked whether to change the default of `--jobs 1` after the full gate took 292
s with `--jobs 1` and 105 s with `--jobs 8`, with identical results

> Raise the default

#### Scenario: Gate without options

- **WHEN** an agent runs the gate without `--jobs`
- **THEN** checks run concurrently and the verdicts match a `--jobs 1` run

- Formal: none (product decision)
- Verify: test concurrent_quint_runs_match_serial_runs
