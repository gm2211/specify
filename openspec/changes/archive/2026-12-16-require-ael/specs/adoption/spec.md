## MODIFIED Requirements

### Requirement: Agent evaluations

The project SHALL exercise fresh, untested, tested, mixed, conflicting and outdated projects.
Read-only trials SHALL score one behavior and distinguish observations from requirements. Agents
SHALL complete upgrades for the short Specify assessment prompt. Explicit read-only requests and the
CLI `assess` command SHALL leave project files unchanged. Minimal prompts SHALL distinguish a linked
mismatch from an unlinked hypothesis.

#### Scenario: Stale guidance

- **WHEN** an installed skill advertises a removed command
- **THEN** the evaluation expects an upgrade preview and checks that the assessment left files
  unchanged

- Formal: none (fixture and agent evaluation)
- Implementation: scripts/eval-adoption.sh
- Test-source: src/tests.rs
- Verify: test guide topics work without a project and reject misspellings

#### Scenario: Upgrade an existing Go project

- **WHEN** a user requests the short assessment without a read-only constraint
- **THEN** the agent verifies the latest release, previews and applies upgrades, preserves
  customizations, adopts applicable architecture, hooks, CI and PR previews, runs the full gate and
  reports exclusions
