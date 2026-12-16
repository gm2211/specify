## MODIFIED Requirements

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI. Repository check scripts SHALL have
their own component.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails
