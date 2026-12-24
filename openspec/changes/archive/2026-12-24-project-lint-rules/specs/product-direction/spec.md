## ADDED Requirements

### Requirement: Project properties as static checks

Specify SHALL guide agents to encode a project's own properties as static checks with AST-based
linters where possible, beyond the common rules of each language's linter. Lint results stay outside
the gate: Specify does not run these rules or treat them as requirement evidence.

Source (2026-12-24)

> did you add the stuff I had asked wrt not only per-language common linters but guidance around
> encoding project properties where possible as static checks using AST-parsing linters

#### Scenario: Structural property

- **WHEN** a requirement states which modules may call an API, such as the database or the clock
- **THEN** the guidance tells the agent to encode it as a tested AST-based lint rule run by CI and a
  hook

- Formal: none (product decision)
- Verify: test workflow::tests::project_rules_per_language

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
