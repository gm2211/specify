## ADDED Requirements

### Requirement: Required linters

When `linters.required` is set in `formal/specify.json`, the gate SHALL treat every production
language without an enforced linter as a policy problem. A language MAY be waived only with a
language, reason and reviewer that the base revision already carries.

- Formal: none (read-only inventory of configuration and CI text, covered by a gate test)

#### Scenario: Missing linter

- **WHEN** linters are required and a Python source has no linter that CI or a hook runs
- **THEN** a strict or incremental gate closes with the setup step and a warn gate reports it

#### Scenario: Self-approved waiver

- **WHEN** the change under review adds a waiver for that language
- **THEN** the gate still closes until the base revision carries the same waiver

#### Scenario: Not configured

- **WHEN** `linters.required` is absent
- **THEN** the gate reports no linter problems and `linters` is null in its JSON output

- Implementation: src/workflow/linters.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Test-source: src/checks/tests.rs
- Verify: test checks::tests::linters_required_in_gate
