## ADDED Requirements

### Requirement: Static rule choice

A review decision of `new` or `changed` SHALL record `staticRule` with a `rule` and a `reason`. The
rule SHALL name an existing project lint rule file that enforces the requirement, or `none` when a
linter is not a good fit. Specify SHALL check that the choice and its reason are present and that a
named file exists, and SHALL leave whether the rule matches the requirement to the reviewer.

- Formal: none (presence and file checks on the review record)

#### Scenario: Rule recorded

- **WHEN** a changed requirement is enforced by an ast-grep rule in `lint/once.yml`
- **THEN** the decision records that path and a reason, and review passes once the file exists

#### Scenario: Linter not a good fit

- **WHEN** an agent decides a changed requirement depends on runtime state
- **THEN** the decision records `none` with that reason, and review keeps it in the record

#### Scenario: Choice missing

- **WHEN** a new or changed decision has no staticRule, a reason under three words or a missing file
- **THEN** review and the gate report the row as incomplete

- Implementation: src/review.rs
- Test-source: src/review/tests.rs
- Verify: test review::tests::static_rule_choice
