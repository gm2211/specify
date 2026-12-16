## ADDED Requirements

### Requirement: Submit feedback

`specify feedback` SHALL explain how to give public feedback. With a nonblank `--title` and
`--body`, it SHALL use GitHub CLI to file an issue in gm2211/specify and return its URL.

- Formal: none (GitHub CLI integration test)
- Implementation: src/main.rs
- Implementation: src/feedback.rs
- Implementation: src/commands.json
- Test-source: tests/cli.rs
- Verify: test feedback_issue

#### Scenario: Preview before posting

- **WHEN** an agent supplies a report with `--dry-run`
- **THEN** Specify shows the destination and report without invoking GitHub CLI

#### Scenario: Submit from another project

- **WHEN** an agent submits a report from a downstream repository
- **THEN** the issue is filed in Specify without adding downstream project data

#### Scenario: Unsuccessful submission

- **WHEN** the report is incomplete or GitHub CLI cannot confirm creation
- **THEN** the command exits unsuccessfully without claiming an issue was created
