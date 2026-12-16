# agent-audit Specification

## Purpose

Help reviewers compare prose with formal claims and reproduce findings in the implementation.

## Requirements

### Requirement: Advisory handoff

`specify audit` SHALL prepare local review material for independent English translation, ClaimCheck
mappings for Dafny lemmas and Meta code-proof Breeze or Flight workflows. It MUST NOT send code to a
provider or treat agent findings as passing gate evidence.

- Formal: none (advisory agent workflow)
- Verify: test agent-audit/Advisory handoff
- Implementation: src/cli/commands/audit.ts
- Implementation: src/formal/audit.ts
- Implementation: src/formal/audit-brief.ts

#### Scenario: Agent finding

- **WHEN** a reviewer receives a candidate counterexample
- **THEN** they must replay it against the application before reporting a confirmed defect
