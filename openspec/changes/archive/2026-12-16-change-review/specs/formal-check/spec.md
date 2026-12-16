## MODIFIED Requirements

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI. Check scripts SHALL have their own
component. The CLI SHALL own feedback, assessment and PR previews.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks
- Implementation: src/checks/adapters.rs
- Decision: .ael/system.k

#### Scenario: Review modules

- **WHEN** AEL checks Specify
- **THEN** the verification core owns change review and catalog loading

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails
