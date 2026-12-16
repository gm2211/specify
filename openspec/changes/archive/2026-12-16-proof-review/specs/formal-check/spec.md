## MODIFIED Requirements

### Requirement: Report and exit status

The command SHALL print a requirement-to-result table for text output and a JSON summary otherwise,
list requirements without `Formal:` lines, and exit 0 only when at least one check ran and every
check matched its expectation.

- Formal: quint formal/Verdict.qnt noVacuousPass main=Verdict
- Formal: quint formal/Verdict.qnt noVacuousPass main=VerdictBefore expect=fails
- Verify: test formal-check/Report and exit status

#### Scenario: A nonempty run can pass

- **WHEN** every result in a nonempty collection succeeds
- **THEN** the run is valid and the witness demonstrates such a collection exists

<!-- prettier-ignore -->
- Formal: lean formal/Verdict.lean Verdict.valid_iff challenge=formal/Approved.lean witness=Verdict.exists_valid

#### Scenario: No links

- **WHEN** no requirement has a `Formal:` line
- **THEN** the command exits 1 rather than reporting a vacuous pass

#### Scenario: Filter by tool

- **WHEN** `--tool quint` is passed
- **THEN** only Quint links run

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails
