## ADDED Requirements

### Requirement: Shadow verification replay

Specify SHALL replay frozen claims separately from the gate, report simulated trust and grant no
proof credit.

- Formal: none (fixture replay exercises CLI and packaged decision paths without a live verifier)
- Verify: test shadow pilot replays frozen observations
- Test-source: scripts/shadow.test.mjs
- Implementation: src/checks/shadow.rs
- Implementation: src/main.rs
- Implementation: src/commands.json

#### Scenario: A caller relies on an unverified premise

- **WHEN** a required premise is missing, cyclic or incompatible
- **THEN** the dependent claim remains inconclusive and the report names the reason

#### Scenario: A negative control times out

- **WHEN** the original passes but the mutant times out
- **THEN** the control earns no credit and the requirement cannot be satisfied

#### Scenario: Every required claim passes

- **WHEN** each policy claim has one bound production result covering its domain and callers,
  grounded premises and a matching isolated negative control
- **THEN** replay reports satisfied

#### Scenario: A defect and an incomplete claim coexist

- **WHEN** one bound observation reports a counterexample and another lacks evidence
- **THEN** replay reports violated
