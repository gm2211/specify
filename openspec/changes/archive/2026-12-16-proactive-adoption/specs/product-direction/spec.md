## ADDED Requirements

### Requirement: Proactive adoption

Specify SHALL guide agents to improve specification coverage, investigate correctness and compare
observed production behavior with intent, including when requirements are missing.

Source (2026-12-16)

> this + spec coverage of current behavior / properties / invariants

> we should also encourage usage of logs and metrics to observe prod behavior against current spec
> (or no spec)

- Formal: none (agent guidance and reporting)
- Verify: test workflow::tests::proactive_assessment

#### Scenario: Existing verification

- **WHEN** an agent adopts or upgrades Specify in a project with existing proofs
- **THEN** it is guided to challenge a production caller and identify uncovered behavior
