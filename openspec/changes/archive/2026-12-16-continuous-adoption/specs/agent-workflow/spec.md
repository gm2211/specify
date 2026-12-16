## MODIFIED Requirements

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
