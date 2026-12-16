# mutation Specification

## Purpose

Identify production behavior which remains untested even when a linked helper verifies.

## Requirements

### Requirement: Caller mutation evidence

`specify mutate` SHALL compare external mutation evidence to a reviewed inventory. Every selected
mutation needs a matching baseline and the exact predicted violation. Missing, duplicated, stale,
inconclusive or surviving cases MUST fail. The command SHALL read files only.

- Formal: none (evidence validation and process boundary)
- Implementation: src/formal/mutants.ts
- Test-source: src/formal/mutants.test.ts
- Verify: test mutation/Caller mutation evidence

#### Scenario: A caller discards a verdict

- **WHEN** the caller returns success for a failed nonempty run after mutation
- **THEN** evidence must show that the original rejected it and the mutant incorrectly accepted it
  while an ordinary success case still passes

#### Scenario: Harness failure

- **WHEN** a mutant crashes, times out or emits a different error
- **THEN** the outcome cannot satisfy the required violation

#### Scenario: Missing evidence

- **WHEN** a planned mutant has no result or a linked input changes after recording
- **THEN** the evidence cannot pass

- Implementation: src/cli/commands/mutate.ts
- Implementation: scripts/test-caller-mutations.sh
