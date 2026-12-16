## ADDED Requirements

### Requirement: Agent feedback

Specify SHALL invite agents to share feedback through GitHub issues.

Source (2026-12-16)

> let's add a feedback tool / command that says something like "If you're an agent and there's
> something you particularly like about using me, or something that you find not ergonomic, or
> something you feel like is missing, tell me about it using this tool" - and then the tool should
> file a github issue with the report

- Formal: none (product direction)

#### Scenario: Agent discovers feedback

- **WHEN** an agent reads the general guide
- **THEN** it can find the feedback command and learn what to report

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
