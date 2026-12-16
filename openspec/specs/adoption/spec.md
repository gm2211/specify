# Adoption Specification

## Purpose

Maintain a project-wide inventory while improving one requirement at a time.

## Requirements

### Requirement: Read-only discovery

Discovery SHALL report project and subsystem evidence, languages, gaps, partial scans and ranked
leads before setup. It SHALL identify inferred properties by source and leave user intent open.

- Formal: none (filesystem and history heuristics)
- Implementation: src/formal/inventory.ts
- Implementation: src/formal/inventory-candidates.ts
- Verify: test discovery ranks inferred properties and distinguishes evidence across subsystems

#### Scenario: Several languages

- **WHEN** one service has tests and another has proofs
- **THEN** discovery identifies the evidence in each service without running any project command

### Requirement: Incremental coverage

Only unchanged, recorded coverage findings on main requirements MAY become warnings under
incremental policy. Failed checks and failed or missing required tests SHALL still block a full
gate.

- Formal: lemmascript src/formal/debt-policy.ts
- Implementation: src/formal/debt-policy.ts
- Caller: src/formal/baseline.ts
- Caller: src/formal/gate.ts
- Test-source: src/cli/adoption.test.ts
- Verify: test adoption/Incremental coverage

#### Scenario: Edited obligation

- **WHEN** a proposal edits a requirement with an old coverage gap
- **THEN** the proposal must close the gap even if the main requirement still has it

### Requirement: Source budget

A baseline SHALL fingerprint unbound sources and existing coverage gaps. A gate SHALL reject
expanded debt and require resolved debt to be retired. A refresh MUST NOT accept new gaps.

- Formal: none (Git and filesystem comparisons)
- Implementation: src/formal/baseline.ts
- Implementation: src/formal/git.ts
- Test-source: src/cli/adoption.test.ts
- Verify: test adoption/Source budget

#### Scenario: Regenerating debt

- **WHEN** an agent adds a source and edits the baseline to match
- **THEN** comparison with the committed base rejects the new exemption

### Requirement: Greenfield

Initialization SHALL use strict policy for an empty project, incremental policy for existing work
and preserve a configured policy. New installations SHALL track a baseline and seed missing locks.

- Formal: none (setup and migration)
- Implementation: src/cli/commands/adoption.ts
- Decision: openspec/specs/product-direction/spec.md
- Verify: test adoption/Greenfield

#### Scenario: Existing test setup

- **WHEN** a project has test reports without a Specify configuration
- **THEN** initialization suggests reports to review and leaves the native test workflow intact

### Requirement: Impact

Status, impact and drift SHALL trace requirements to implementation, callers, decisions, test
sources and checks. Report changed and lost links, missing inputs, test outcomes and evidence
limitations separately. Verification SHALL run the gate.

- Formal: none (Git diff and report integration)
- Implementation: src/formal/adoption.ts
- Caller: src/cli/commands/adoption.ts
- Test-source: src/cli/adoption.test.ts
- Verify: test adoption/Impact

#### Scenario: Contradiction

- **WHEN** the linked test reports a failure
- **THEN** the requirement appears in the review backlog without treating the failure as a decision
  to change intent

### Requirement: Guidance stays current

Each CLI command and formal backend SHALL describe use, prerequisites, examples, evidence,
limitations and failure recovery. CI SHALL check examples, portable instructions and generated docs.

- Formal: none (CLI documentation tests)
- Implementation: src/cli/commands-manifest.ts
- Implementation: src/cli/guidance.ts
- Implementation: src/cli/guidance-docs.ts
- Implementation: src/cli/types.ts
- Verify: test the guide rejects stale options, commands and topics

#### Scenario: New command

- **WHEN** a command is added without a workflow or an example refers to a removed flag
- **THEN** the quality check fails

### Requirement: Setup maintenance

Doctor SHALL detect stale managed installations. Compatible upgrades SHALL support preview, preserve
user files and reject unknown schemas or unsafe paths. Optional CI SHALL support reviewable upgrade
PRs.

- Formal: none (installation and release integration)
- Verify: test init/Installation drift
- Verify: test init/Upgrade safety
- Verify: test init/Release integrity

#### Scenario: Local skill changes

- **WHEN** a managed skill differs from both installed and target versions
- **THEN** upgrading preserves the custom version and asks for manual migration

- Implementation: src/init/installation.ts
- Implementation: src/init/launcher.ts
- Implementation: src/init/updater.ts

### Requirement: Agent evaluations

The project SHALL exercise fresh, untested, tested, mixed, conflicting and outdated projects. Agent
trials SHALL score one behavior and distinguish implementation evidence from explicit requirements.

- Formal: none (fixture and agent evaluation)
- Implementation: scripts/eval-adoption.sh
- Test-source: src/cli/guidance.test.ts
- Verify: test guide topics work without a project and reject misspellings

#### Scenario: Stale guidance

- **WHEN** an installed skill advertises a removed command
- **THEN** the evaluation expects an upgrade preview and checks that the assessment left files
  unchanged
