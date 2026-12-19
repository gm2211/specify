## ADDED Requirements

### Requirement: Linter setup per language

Discovery and assessment SHALL report, for each production language, whether a linter is missing,
configured but never run by CI or a hook, or enforced. They SHALL name a setup step for every
language that is not enforced and rank those gaps first. Specify MUST NOT run linters or read their
output.

- Formal: none (read-only inventory of configuration and CI text)

#### Scenario: No linter

- **WHEN** a repository has Python sources and no Ruff, Pylint or Flake8 configuration
- **THEN** discovery reports Python as missing with a setup step
- **AND** assessment ranks the gap at priority 1 and lists it on the Linters line

#### Scenario: Configured but never run

- **WHEN** a linter configuration exists and no CI job or hook reaches the linter
- **THEN** the language is reported as configured, naming the configuration file

#### Scenario: Run through scripts

- **WHEN** CI calls a package script or project script that runs the linter, directly or through
  other scripts
- **THEN** the language is reported as enforced and has no gap

#### Scenario: Language without a dedicated rule

- **WHEN** a production language has no known linter
- **THEN** Semgrep or the language's standard linter is suggested

- Implementation: src/workflow/linters.rs
- Implementation: src/workflow/inventory.rs
- Implementation: src/workflow/assessment.rs
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::linter_setup_per_language
- Verify: test workflow::tests::assessment_ranks_missing_linters
