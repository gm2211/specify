## ADDED Requirements

### Requirement: Recorded static rule choice

Specify SHALL let an agent explicitly choose a lint rule for a new or changed requirement, or
justify why a linter is not a good fit, and SHALL record that choice with the change review.

Source (2026-12-24), after the guidance on encoding project properties as AST lint rules

> I think we should also allow an agent to explicitly choose and justify why a linter is not a good
> fit for a specific change

> (and this should be recorded)

#### Scenario: Justified exception

- **WHEN** a linter cannot express a changed requirement
- **THEN** the review record keeps the agent's reason next to the decision

- Formal: none (product decision)
- Verify: test review::tests::static_rule_choice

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
