## ADDED Requirements

### Requirement: Project rules per language

Discovery SHALL name, for each production language, how to encode a project property as an AST-based
lint rule, and assessment SHALL list those mechanisms on a Project rules line. The agent
instructions, the skill and the `implement` guide SHALL tell agents when and how to write such
rules. Specify MUST NOT run these rules or read their results.

- Formal: none (static guidance and read-only inventory)

#### Scenario: Rust project

- **WHEN** a repository has Rust sources
- **THEN** discovery names Clippy `disallowed-methods` and a Dylint library for Rust
- **AND** assessment lists them on the Project rules line

#### Scenario: Agent guidance

- **WHEN** an agent reads the installed instructions, the skill or `guide implement`
- **THEN** they say to encode structural properties as AST-based rules, prefer the linter's own
  configuration, test each rule with a failing and a passing fixture, run it in CI and a hook, keep
  the requirement's tests and generate import boundaries from `.ael`

#### Scenario: Language without a dedicated mechanism

- **WHEN** a production language has no known rule mechanism
- **THEN** ast-grep or Semgrep rules are suggested

- Implementation: src/workflow/linters.rs
- Implementation: src/workflow/assessment.rs
- Implementation: src/actions/agents.md.in
- Implementation: src/commands.json
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::project_rules_per_language
