## MODIFIED Requirements

### Requirement: Gate policy file

Init SHALL preserve existing configuration. A new configuration SHALL use version 1 with strict
policy for empty projects and incremental policy when discovery finds existing work, and SHALL keep
change review records in the `openspec/reviews` folder.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test adoption/Greenfield
- Verify: test converge::tests::converge_is_idempotent

#### Scenario: Existing project

- **WHEN** init runs on existing code without OpenSpec
- **THEN** `formal/specify.json` sets `"policy": "incremental"`
