## ADDED Requirements

### Requirement: Proactive assessment

Assessment SHALL rank gaps and telemetry leads, separate intended, inferred, observed and verified
behavior, and identify unlinked operations and unsampled requirements. Setup and upgrade SHALL
direct agents to investigate one behavior and report what improved.

- Formal: none (read-only inventory and finite report composition)

#### Scenario: Unspecified operation

- **WHEN** supplied observations have no matching requirement
- **THEN** assessment proposes reviewing intent without creating a specification

#### Scenario: Counterexample

- **WHEN** a recorded outcome violates a supplied rule
- **THEN** assessment identifies the failed comparison and recommends reproduction with a control

#### Scenario: Sample comparison

- **WHEN** explicit rules are supplied and a sample fails the comparison
- **THEN** assessment exits 1 and ranks failures first. Without rules it makes no conformance claim.

- Implementation: src/workflow/assessment.rs
- Implementation: src/workflow/reports.rs
- Implementation: src/workflow/inventory.rs
- Implementation: src/workflow.rs
- Implementation: src/actions/install.rs
- Implementation: src/commands.json
- Implementation: src/workflow/prompts.json
- Implementation: src/actions/agents.md.in
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::proactive_assessment

## MODIFIED Requirements

### Requirement: Agent evaluations

Trials SHALL cover new, untested, tested, mixed, conflicting and stale projects. Minimal prompts
SHALL require a linked mismatch or unlinked hypothesis beyond setup. Separate implementation
evidence from intent.

- Formal: none (fixture and agent evaluation)
- Implementation: scripts/eval-adoption.sh
- Test-source: src/tests.rs
- Verify: test guide topics work without a project and reject misspellings

#### Scenario: Stale guidance

- **WHEN** an installed skill advertises a removed command
- **THEN** the evaluation expects an upgrade preview and checks that the assessment left files
  unchanged
