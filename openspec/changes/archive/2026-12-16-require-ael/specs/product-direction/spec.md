## ADDED Requirements

### Requirement: Architecture by default

Specify SHALL require project architecture verification independently of behavioral check selection.

Source (2026-12-16)

> how can we make ael a requirement that won't be missed?

> make that change and then we'll try again

- Formal: none (the adoption policy is tested through the project gate)
- Verify: test checks::tests::architecture_without_links

#### Scenario: No architecture link

- **WHEN** an agent omits AEL during adoption of a supported project
- **THEN** the project gate surfaces the omission

### Requirement: Short assessment request

Agents SHALL upgrade and adopt applicable features on the short request unless review is read-only.

Source (2026-12-16)

> also what prompt should I use if I want to evolve a project that already uses specify to use all
> the new bells and wisthle

> it's too long - could I just say " assess this repo using specify" and you make whatever changes
> so that that would work?

#### Scenario: Existing installation

- **WHEN** the user asks an agent to assess this repo using Specify
- **THEN** the agent compares releases, upgrades, adopts applicable checks and verifies the result

- Formal: none (agent behavior requires scenario evaluation)
- Verify: test actions::tests::architecture_migration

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
