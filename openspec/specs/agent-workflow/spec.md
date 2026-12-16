# Agent workflow

## Purpose

Help agents investigate observable behavior before setup and retain regression evidence for review.

## Requirements

### Requirement: Inspect a project before adoption

Specify SHALL offer a portable guide, inventory and advisory investigation without setup or
executing application tests. Discovery SHALL label heuristic observations unconfirmed and expose
truncation.

- Formal: none (filesystem inventory and advisory output)
- Verify: test agent-workflow/Inspect a project before adoption
- Verify: test discovery inventories
- Implementation: src/formal/discovery.ts
- Implementation: src/cli/commands/workflow.ts
- Test-source: src/formal/discovery.test.ts

#### Scenario: Existing project

- **WHEN** a repository has tests but no OpenSpec
- **THEN** agents can inspect candidates and the existing project starts with incremental policy on
  init

### Requirement: Capture a candidate and inspect native regression evidence

Specify SHALL preview a proposed SHALL rule, examples, reproduction, implementation, native test and
formal links or explicit waiver. Only explicit write SHALL create an additive OpenSpec proposal.
Status SHALL distinguish declared links from reported test outcomes.

#### Scenario: Replay before and after

- **WHEN** the named test fails before a fix and passes afterwards
- **THEN** separate reports yield separate outcomes for the active proposal

- Formal: none (OpenSpec rendering and report integration)
- Verify: test agent-workflow/Capture a candidate and inspect native regression evidence
- Verify: test agent-workflow/Capture a candidate with a falsifiable formal model
- Implementation: src/formal/capture.ts
- Implementation: src/formal/investigation.ts
- Test-source: src/cli/workflow.test.ts

### Requirement: Reject capture path escapes and collisions

Capture SHALL refuse invalid paths, duplicate requirements and existing change directories. Writing
SHALL require OpenSpec specs to be initialized first.

- Formal: none (filesystem validation)
- Verify: test agent-workflow/Reject capture path escapes and collisions

#### Scenario: Existing rule

- **WHEN** a user proposes an existing requirement again
- **THEN** the existing rule and its evidence remain untouched

### Requirement: Investigate Git drift for changed requirements

Specify SHALL compare main requirements and their declared evidence to Git, distinguish review
signals from structural mismatches, expose unmapped files, and prioritize failed reports before
untested hypotheses.

- Formal: none (Git and test report integration)
- Verify: test agent-workflow/Investigate Git drift for changed requirements
- Implementation: src/formal/drift.ts
- Test-source: src/formal/drift.test.ts

#### Scenario: Branch review

- **WHEN** investigation selects a base and an active proposal
- **THEN** both inventory and drift use the common ancestor and drift includes the proposal's links

#### Scenario: Production edit

- **WHEN** only a linked caller changes
- **THEN** the owning requirement needs review without inferring a defect

### Requirement: Brief an agent for a walkthrough

`specify investigate --walkthrough` SHALL brief an agent for offline HTML authoring, even before
setup. It SHALL preserve source locations and separate declarations, reported tests and leads
without running tests, verifiers or a renderer.

- Formal: none (advisory output and filesystem behavior)
- Verify: test agent-workflow/Brief an agent for a walkthrough
- Implementation: src/cli/commands/workflow.ts
- Implementation: src/formal/walkthrough.ts
- Test-source: src/cli/workflow.test.ts

#### Scenario: No contracts yet

- **WHEN** the repository contains only implementation code
- **THEN** the agent gets places to investigate and a prompt to confirm intent, with no invented
  requirements or proof results

#### Scenario: Existing evidence

- **WHEN** a requirement has a declared formal link and a failing report
- **THEN** the brief identifies the rule, its source, the declaration and the reported failure,
  leaving actual formal results to the gate

#### Scenario: Removed contract

- **WHEN** a comparison identifies a deleted requirement
- **THEN** the brief lists the removal separately from the current requirements
