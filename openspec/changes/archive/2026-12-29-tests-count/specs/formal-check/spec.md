## MODIFIED Requirements

### Requirement: Expected outcomes

Checks SHALL pass exactly on matching outcomes. Only Quint before models and Verus mutants can
expect failure.

- Formal: quint formal/Verdict.qnt errorNeverPasses main=Verdict
- Formal: quint formal/Verdict.qnt errorNeverPasses main=VerdictBefore expect=fails
- Formal: quint formal/Verdict.qnt errorNeverPasses main=Verdict backend=apalache max-steps=3
- Formal: verus src/formal/verdict.rs
- Verify: test formal-check/Expected outcomes

#### Scenario: Check the production caller

- **WHEN** the project records the behavior of the built caller
- **THEN** reviewed cases match and each targeted fault changes the expected observation

- Test-source: scripts/test-refinement.sh
- Test-source: scripts/test-caller-mutations.sh
- Evidence: refine formal/refinement.json reports/refinement.json
- Evidence: mutate formal/mutations.json reports/mutations.json

#### Scenario: Sampling does not replace exhaustive checks

- **WHEN** the verdict model is sampled
- **THEN** the simulation is reported separately from the exhaustive check

<!-- prettier-ignore -->
- Formal: quint formal/Verdict.qnt errorNeverPasses main=Verdict mode=simulate samples=50 seed=1 max-steps=3

#### Scenario: Before model keeps failing

- **WHEN** a link with `expect=fails` finds a counterexample
- **THEN** that check passes

#### Scenario: Before model stops failing

- **WHEN** a link with `expect=fails` finds no violation
- **THEN** that check fails and the report says the before model no longer shows the bug

- Verify: test formal-check/Verdict outcome matrix
- Implementation: src/checks.rs
- Implementation: src/formal/verdict.rs
- Test-source: src/tests.rs
- Dependency: src/verdict.rs
- Caller: src/main.rs

- Implementation: src/verdict.rs
