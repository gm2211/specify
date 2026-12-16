# Feature design

## Purpose

Let an agent and a human refine observable behavior before implementation.

## Requirements

### Requirement: Agent guidance

Specify SHALL offer read-only guidance for adoption, design, investigation, development and
reconciliation before setup, treating discovered files as leads only.

- Formal: none (filesystem inventory and instructions)
- Verify: test feature-design/Agent guidance inventories safely and explains design workflow

#### Scenario: An unfamiliar repository

- **WHEN** an agent asks how to get started
- **THEN** it receives local signals and steps for checking their meaning

- Implementation: src/cli/commands/guide.ts

### Requirement: Behavior review

Specify SHALL compare English rules and scenarios by OpenSpec identity and flag incomplete examples,
placeholders and inconsistent outcomes for identical inputs.

- Formal: none (natural language heuristics)
- Verify: test feature-design/Behavior review flags ambiguity and conflicts

#### Scenario: Two outcomes

- **WHEN** two examples give different outcomes for the same context and event
- **THEN** review flags the conflict for clarification

- Implementation: src/formal/design-review.ts

### Requirement: Design iterations

Specify SHALL save exploratory and proposed revisions outside active specs and publish only the
reviewed proposal with its decision to an OpenSpec delta. It SHALL retain prior evidence links on
edits and leave omitted requirements alone.

- Formal: none (Markdown and filesystem integration)
- Verify: test feature-design/Design iterations preserve history and evidence through acceptance

#### Scenario: Revising a rule

- **WHEN** an agent narrows a proposed exception
- **THEN** review shows the earlier and new behavior separately from verification links

- Implementation: src/cli/commands/design.ts

### Requirement: Acceptance guards

Specify SHALL reject unresolved proposals, stale acceptance, unsafe paths and attempts to overwrite
an active delta.

- Formal: none (filesystem and revision checks)
- Verify: test feature-design/Acceptance guards reject unresolved or stale proposals

#### Scenario: Changed baseline

- **WHEN** the main capability changes after proposal
- **THEN** acceptance requires a fresh review
