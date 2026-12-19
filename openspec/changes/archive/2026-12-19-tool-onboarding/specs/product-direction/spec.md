## ADDED Requirements

### Requirement: Tools installed during onboarding

Onboarding SHALL set up every verification tool the project needs instead of leaving it to the user.
A blocked local install SHALL leave requirements and policies unchanged, with CI installing the
tools.

Source (2026-12-19), after an agent left AEL for the user to install because a local brew install
was blocked

> specify onbaording should have. done this

- Formal: none (product decision)
- Verify: test actions::tests::verification_tool_setup

#### Scenario: Blocked local install

- **WHEN** an agent cannot install a required tool on the user's machine
- **THEN** the check stays required, CI installs the tool and the agent reports the blocked command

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
