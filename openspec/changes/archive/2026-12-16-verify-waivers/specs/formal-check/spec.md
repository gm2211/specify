## MODIFIED Requirements

### Requirement: Formal lines link checks to requirements

The checker SHALL read `Formal:` lines written under `### Requirement:` headings in
`openspec/specs/**/spec.md`, identify each by `<capability>/<requirement name>`, and resolve model
paths relative to the project root.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test tests::parser_fences_bindings_and_invalid_links
- Verify: test formal-check/OpenSpec change overlay
- Implementation: src/spec.rs
- Implementation: src/checks.rs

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

### Requirement: Invariant and temporal Quint properties

Quint links SHALL check either an invariant (default, `--invariant`) or a temporal property
(`temporal`, `--temporal`). Temporal properties SHALL require `mode=verify`.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test TLC temporal checks
- Verify: test tests::parser_fences_bindings_and_invalid_links

#### Scenario: Liveness with fairness

- **WHEN** a link reads `Formal: quint formal/s.qnt eventuallyDone temporal`
- **THEN** Quint runs with `--temporal eventuallyDone`

### Requirement: Lean theorems

Lean links SHALL compile the named file and inspect the public theorem and its transitive axioms;
`sorry` and custom axioms fail, while `propext`, `Classical.choice` and `Quot.sound` are allowed.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test checks::tests::lean_proof_requires_single_matching_certificate_and_standard_axioms
- Implementation: src/checks/adapters.rs

#### Scenario: Proof with sorry

- **WHEN** the theorem depends on `sorryAx`
- **THEN** the check fails

### Requirement: Caller-owned tools

The checker SHALL invoke caller-provided `quint`, `lean`, `lake`, `verus`, `lsc` and `ael`
executables without downloading them. Only Lean Comparator requests sandboxing by default. Lean
project dependencies stay caller-managed.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test missing_quint_is_unavailable
- Verify: test formal-check/Verus process exit
- Implementation: src/checks/runner.rs

#### Scenario: Tool missing

- **WHEN** `quint` is not on PATH
- **THEN** its checks report `unavailable` and the run fails

### Requirement: Evidence boundary

Results SHALL retain `formal-models-only` for model-only runs and use `linked-checks-only` when
Verus, LemmaScript or AEL runs. A gate with only test links selected SHALL use `test-reports-only`.
A passing check MUST NOT be presented as proof that the model matches the requirement prose or that
the application satisfies the model.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test evidence_scope_matches_the_selected_links

#### Scenario: All checks pass

- **WHEN** every check matches its expectation
- **THEN** the report limits each claim to the linked evidence

### Requirement: Rust verification

`Formal: verus path/to/library.rs` SHALL verify a single project-relative Rust library file. Reject
out-of-line modules, file includes and explicit trust exclusions. Require at least one verified item
and zero errors. The result covers checked contracts only.

- Formal: none (tool integration covered by runner tests and the verdict proof)
- Implementation: src/checks/adapters/proofs.rs

#### Scenario: Unlocked Rust dependencies

- **WHEN** the library loads a second module through `mod rules;` or a file inclusion macro
- **THEN** the link fails because that source is outside the single-file lock

#### Scenario: Hidden exclusion

- **WHEN** a string contains a comment marker before a verifier exclusion attribute
- **THEN** the attribute still causes the check to fail

#### Scenario: Empty result

- **WHEN** Verus exits successfully with zero verified items
- **THEN** the gate fails the link

- Verify: test checks::tests::verus_rejects_exclusions_and_external_inputs_before_spawn
- Verify: test verus_rejects_an_empty_verification

### Requirement: TypeScript verification

LemmaScript links SHALL check standalone TypeScript function contracts with Dafny. Reject class
declarations, selective verification, missing proof obligations and verification errors.

- Formal: none (adapter behavior covered by tests)
- Verify: test checks::tests::lemmascript_rejects_classes_and_bypass_directives
- Verify: test lemmascript_requires_dafny
- Implementation: src/checks/adapters/proofs.rs

#### Scenario: Partial selection

- **WHEN** one function verifies but another contract on a function or class method was omitted by
  LemmaScript
- **THEN** the link fails even if Dafny verified every selected declaration

#### Scenario: Missing backend

- **WHEN** Dafny is unavailable
- **THEN** the check cannot pass
