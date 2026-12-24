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
