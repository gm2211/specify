## MODIFIED Requirements

### Requirement: Formal lines link checks to requirements

The checker SHALL read `Formal:` lines written under `### Requirement:` headings in
`openspec/specs/**/spec.md`, identify each by `<capability>/<requirement name>`, and resolve model
paths relative to the project root.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/openspec.ts
- Implementation: src/formal/types.ts

#### Scenario: Waiver

- **WHEN** a requirement contains `Formal: none (covered by tests)`
- **THEN** the report counts it as waived and runs no check for it

#### Scenario: Linked requirement

- **WHEN** a requirement contains `Formal: quint formal/c.qnt safe`
- **THEN** the report lists a check for that requirement against `formal/c.qnt`

#### Scenario: Invalid or stray line

- **WHEN** a `Formal:` line cannot be parsed or sits outside a requirement
- **THEN** the report shows it as an error and the run fails

#### Scenario: Fenced examples

- **WHEN** a `Formal:` line appears inside a fenced code block
- **THEN** it is ignored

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
- Implementation: src/formal/check.ts
- Implementation: src/formal/verdict.rs
- Test-source: src/formal/conformance.test.ts
- Dependency: src/formal/verdict.generated.ts
- Caller: src/cli/commands/formal-check.ts

### Requirement: Quint backends

Verification SHALL use TLC by default, which explores every reachable state, or Apalache with
`backend=apalache`, bounded by `max-steps` (default 10). `mode=simulate` SHALL use Quint's own
runner and require `max-steps`, `samples` and `seed`. Options that do not apply to the chosen
backend or mode SHALL be rejected. The report labels evidence as exhaustive, bounded, simulation, or
proof.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Concurrent projects

- **WHEN** TLC or Apalache translates a Quint model
- **THEN** Specify requests an allocated local endpoint to avoid contention on the default port

- Verify: test TLC temporal checks
- Verify: test Quint never falls back to a shared server

#### Scenario: Step bound on TLC

- **WHEN** a TLC link sets `max-steps`
- **THEN** the line is rejected as invalid

- Implementation: src/formal/quint.ts

### Requirement: Lean theorems

Lean links SHALL compile the named file and inspect the public theorem and its transitive axioms;
`sorry` and custom axioms fail, while `propext`, `Classical.choice` and `Quot.sound` are allowed.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/lean.ts

#### Scenario: Proof with sorry

- **WHEN** the theorem depends on `sorryAx`
- **THEN** the check fails

### Requirement: Report and exit status

The command SHALL print a requirement-to-result table for text output and a JSON summary otherwise,
list requirements without `Formal:` lines, and exit 0 only when at least one check ran and every
check matched its expectation.

- Formal: quint formal/Verdict.qnt noVacuousPass main=Verdict
- Formal: quint formal/Verdict.qnt noVacuousPass main=VerdictBefore expect=fails
- Verify: test formal-check/Report and exit status

#### Scenario: Check the production caller

- **WHEN** the project records the behavior of the built caller
- **THEN** reviewed cases match and each targeted fault changes the expected observation

- Test-source: scripts/test-refinement.sh
- Test-source: scripts/test-caller-mutations.sh
- Evidence: refine formal/refinement.json reports/refinement.json
- Evidence: mutate formal/mutations.json reports/mutations.json
- Test-source: scripts/observe-exits.sh
- Evidence: conform formal/exit-rules.json reports/exit.jsonl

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

- Verify: test formal-check/Verdict run matrix
- Verify: test formal-check/Verus process exit
- Implementation: src/formal/check.ts
- Implementation: src/formal/verdict.rs
- Implementation: src/cli/commands/formal-check.ts
- Implementation: src/cli/index.ts
- Test-source: src/formal/conformance.test.ts
- Test-source: src/cli/exit.test.ts
- Implementation: src/cli/exit-codes.ts
- Test-source: src/cli/index.test.ts

### Requirement: Caller-owned tools

The checker SHALL invoke caller-provided `quint`, `lean`, `lake`, `verus`, `lsc` and `ael`
executables without downloading them. Only Lean Comparator requests sandboxing by default. Lean
project dependencies stay caller-managed.

- Formal: none (input/output behavior, covered by unit tests)
- Implementation: src/formal/process.ts

#### Scenario: Tool missing

- **WHEN** `quint` is not on PATH
- **THEN** its checks report `unavailable` and the run fails

### Requirement: Rust verification

`Formal: verus path/to/library.rs` SHALL verify a single project-relative Rust library file. Reject
out-of-line modules, file includes and explicit trust exclusions. Require at least one verified item
and zero errors. The result covers checked contracts only.

- Formal: none (tool integration covered by runner tests and the verdict proof)
- Implementation: src/formal/verus.ts
- Implementation: src/formal/rust-source.ts

#### Scenario: Unlocked Rust dependencies

- **WHEN** the library loads a second module through `mod rules;` or a file inclusion macro
- **THEN** the link fails because that source is outside the single-file lock

#### Scenario: Hidden exclusion

- **WHEN** a string contains a comment marker before a verifier exclusion attribute
- **THEN** the attribute still causes the check to fail

#### Scenario: Empty result

- **WHEN** Verus exits successfully with zero verified items
- **THEN** the gate fails the link

### Requirement: Architecture checks

`Formal: ael .ael` SHALL check the project with AEL in strict mode. Results SHALL identify
architecture evidence separately from mathematical proofs. In Specify, the verification core and
project setup SHALL be independent of each other and the CLI. Repository check scripts SHALL have
their own component.

- Formal: ael .ael
- Verify: test formal-check/Architecture checks
- Implementation: src/formal/ael.ts
- Decision: .ael/system.k

#### Scenario: Missing architecture

- **WHEN** the project has no AEL configuration
- **THEN** the linked check fails

### Requirement: Approved theorem comparison

A Lean `challenge=` link SHALL compare the target and any named `witness=` theorem against an
independent standalone challenge using Lake Comparator. A mismatch, missing theorem or unsupported
axiom MUST fail the check.

- Formal: none (runner behavior covered by regression tests)
- Verify: test formal-check/Approved theorem comparison
- Implementation: src/formal/comparator.ts

#### Scenario: Unchanged theorem text

- **WHEN** an edit makes a predicate false without changing the theorem statement
- **THEN** comparison rejects the changed definition

### Requirement: TypeScript verification

LemmaScript links SHALL check standalone TypeScript function contracts with Dafny. Reject class
declarations, selective verification, missing proof obligations and verification errors.

- Formal: none (adapter behavior covered by tests)
- Implementation: src/formal/lemmascript.ts

#### Scenario: Partial selection

- **WHEN** one function verifies but another contract on a function or class method was omitted by
  LemmaScript
- **THEN** the link fails even if Dafny verified every selected declaration

#### Scenario: Missing backend

- **WHEN** Dafny is unavailable
- **THEN** the check cannot pass
