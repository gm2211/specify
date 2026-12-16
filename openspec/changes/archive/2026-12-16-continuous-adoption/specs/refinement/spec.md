## MODIFIED Requirements

### Requirement: Evidence identity

Refinement evidence SHALL carry the SHA-256 of the reviewed contract and each declared source and
build artifact. Missing, stale or out-of-project inputs SHALL fail.

- Formal: none (filesystem and report checks)
- Implementation: src/formal/refinement.ts
- Test-source: src/formal/refinement.test.ts
- Verify: test refinement/Evidence identity

#### Scenario: Stale evidence

- **WHEN** a caller or embedded module changes without regenerating the report
- **THEN** the comparison fails even if the recorded outcomes still match

- Implementation: src/cli/commands/refine.ts
- Implementation: scripts/test-refinement.sh
