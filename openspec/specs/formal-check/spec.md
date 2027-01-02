# formal-check Specification

## Purpose

`specify formal check` runs the Quint, Lean, Verus, LemmaScript and AEL checks that OpenSpec
requirements link with `Formal:` lines, and reports each requirement's result. Each result
identifies its evidence.

## Requirements

### Requirement: Formal lines link checks to requirements

The checker SHALL read `Formal:` lines written under `### Requirement:` headings in
`openspec/specs/**/spec.md`, identify each by `<capability>/<requirement name>`, and resolve model
paths relative to the project root.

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

### Requirement: OpenSpec change overlay

With `--change <name>`, the checker SHALL also read `openspec/changes/<name>/specs/**/spec.md`:
requirements the change adds or modifies replace the main spec's links for the same requirement, and
requirements under `## REMOVED Requirements` are dropped from the report.

- Invariant: yes
- Formal: quint formal/Overlay.qnt overlaySound main=Overlay
- Formal: quint formal/Overlay.qnt overlaySound main=OverlayBefore expect=fails
- Verify: test formal-check/OpenSpec change overlay

#### Scenario: Modified requirement

- **WHEN** a change modifies a requirement and gives it a new `Formal:` link
- **THEN** only the change's link runs for that requirement

#### Scenario: Unsafe change name

- **WHEN** the change name contains a path separator
- **THEN** the command is rejected

### Requirement: Expected outcomes

Checks SHALL pass exactly on matching outcomes. Only Quint before models and Verus mutants can
expect failure.

- Invariant: yes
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

### Requirement: Invariant and temporal Quint properties

Quint links SHALL check either an invariant (default, `--invariant`) or a temporal property
(`temporal`, `--temporal`). Temporal properties SHALL require `mode=verify`.

- Verify: test TLC temporal checks
- Verify: test tests::parser_fences_bindings_and_invalid_links

#### Scenario: Liveness with fairness

- **WHEN** a link reads `Formal: quint formal/s.qnt eventuallyDone temporal`
- **THEN** Quint runs with `--temporal eventuallyDone`

### Requirement: Quint backends

Verification SHALL use TLC by default, which explores every reachable state, or Apalache with
`backend=apalache`, bounded by `max-steps` (default 10). `mode=simulate` SHALL use Quint's own
runner and require `max-steps`, `samples` and `seed`. Options that do not apply to the chosen
backend or mode SHALL be rejected. The report labels evidence as exhaustive, bounded, simulation, or
proof.

#### Scenario: Concurrent projects

- **WHEN** TLC or Apalache translates a Quint model
- **THEN** Specify requests an allocated local endpoint to avoid contention on the default port
- **AND** concurrent runs in one gate never receive the same endpoint

- Verify: test TLC temporal checks
- Verify: test Quint never falls back to a shared server
- Verify: test concurrent_quint_runs_get_distinct_endpoints

#### Scenario: Step bound on TLC

- **WHEN** a TLC link sets `max-steps`
- **THEN** the line is rejected as invalid

- Implementation: src/checks/adapters.rs

### Requirement: Lean theorems

Lean links SHALL compile the named file and inspect the public theorem and its transitive axioms;
`sorry` and custom axioms fail, while `propext`, `Classical.choice` and `Quot.sound` are allowed.

- Verify: test checks::tests::lean_proof_requires_single_matching_certificate_and_standard_axioms
- Implementation: src/checks/adapters.rs

#### Scenario: Proof with sorry

- **WHEN** the theorem depends on `sorryAx`
- **THEN** the check fails

### Requirement: Report and exit status

The command SHALL print a requirement-to-result table for text output and a JSON summary otherwise,
list requirements without `Formal:` lines, and exit 0 only when at least one check ran and every
check matched its expectation.

- Invariant: yes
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
- Implementation: src/checks.rs
- Implementation: src/formal/verdict.rs
- Implementation: src/main.rs
- Test-source: src/tests.rs
- Test-source: tests/cli.rs

### Requirement: Caller-owned tools

The checker SHALL invoke caller-provided `quint`, `lean`, `lake`, `verus`, `lsc` and `ael`
executables without downloading them. Only Lean Comparator requests sandboxing by default. Lean
project dependencies stay caller-managed.

- Verify: test missing_quint_is_unavailable
- Verify: test formal-check/Verus process exit
- Implementation: src/checks/runner.rs

#### Scenario: Tool missing

- **WHEN** `quint` is not on PATH
- **THEN** its checks report `unavailable` and the run fails

### Requirement: Tool errors are explained

When a tool ends without a result, the check SHALL stay an error and its message SHALL name the exit
code and quote the tool's own error, shortened. When the executable itself cannot start, the message
SHALL say that the tool is broken and that nothing was checked, and SHALL name the command that
repairs it.

#### Scenario: Rejected model

- **WHEN** Quint rejects a model, for example with a `QNT` diagnostic
- **THEN** the gate shows that diagnostic and its location

#### Scenario: Uninspectable source

- **WHEN** LemmaScript cannot inspect the linked source
- **THEN** the gate shows LemmaScript's error

#### Scenario: Broken installation

- **WHEN** `.specify/tools/bin/quint` points at a missing program
- **THEN** the gate says Quint is broken and suggests `bash formal/install-tools.sh quint`

- Implementation: src/checks/adapters.rs
- Implementation: src/checks/adapters/proofs.rs
- Test-source: src/checks/tests.rs
- Verify: test checks::tests::tool_errors_are_shown

### Requirement: Evidence boundary

Results SHALL retain `formal-models-only` for model-only runs and use `linked-checks-only` when
Verus, LemmaScript or AEL runs. A gate with only test links selected SHALL use `test-reports-only`.
A passing check MUST NOT be presented as proof that the model matches the requirement prose or that
the application satisfies the model.

- Verify: test evidence_scope_matches_the_selected_links

#### Scenario: All checks pass

- **WHEN** every check matches its expectation
- **THEN** the report limits each claim to the linked evidence

### Requirement: Rust verification

`Formal: verus path/to/library.rs` SHALL verify a single project-relative Rust library file. Reject
out-of-line modules, file includes and explicit trust exclusions. Require at least one verified item
and zero errors. The result covers checked contracts only.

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

### Requirement: Approved theorem comparison

A Lean `challenge=` link SHALL compare the target and any named `witness=` theorem against an
independent standalone challenge using Lake Comparator. A mismatch, missing theorem or unsupported
axiom MUST fail the check.

- Verify: test formal-check/Approved theorem comparison
- Implementation: src/actions/comparator.rs

#### Scenario: Unchanged theorem text

- **WHEN** an edit makes a predicate false without changing the theorem statement
- **THEN** comparison rejects the changed definition

### Requirement: Mutation controls

A Verus `mutation=` link SHALL first verify the original, then make one unique replacement in a
temporary copy. Only a verification failure on the mutant satisfies the link.

- Formal: verus src/formal/verdict.rs mutation=formal/empty-run.json
- Verify: test formal-check/Mutation controls

#### Scenario: Guard removed

- **WHEN** the nonempty guard is removed
- **THEN** the contract rejects the mutant and an invalid compilation cannot count as rejection

### Requirement: TypeScript verification

LemmaScript links SHALL check standalone TypeScript function contracts with Dafny. Reject class
declarations, selective verification, missing proof obligations and verification errors.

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

### Requirement: Project architecture coverage

For supported production code strict and incremental gates SHALL require AEL source ownership, a
dependency restriction and a rejected forbidden import even without a requirement link. Warn mode
SHALL report project gaps.

#### Scenario: Project inventory

- **WHEN** an owner runs `assess` or `status`
- **THEN** Specify reports uncovered files and missing restrictions separately from behavioral links
- **AND** unsupported languages need a reason and reviewer without excusing supported code

#### Scenario: Incremental migration

- **WHEN** initialization or upgrade encounters supported sources
- **THEN** it guides modeling without overwriting existing boundaries or inventing rules
- **AND** only unchanged recorded gaps may remain under incremental policy

#### Scenario: Large project

- **WHEN** a project has about a thousand supported sources
- **THEN** ownership comes from as few AEL contract runs as the argument and output limits allow
- **AND** a single run covers them, not one run per 128 files

- Verify: test architecture::contract_batches_bound_argv_not_file_count
- Verify: test checks::tests::architecture_without_links
- Verify: test checks::tests::architecture_control_must_fail_at_injected_import
- Verify: test architecture::contract_coverage
- Verify: test workflow::tests::architecture_debt
- Test-source: src/workflow/tests.rs
- Verify: test actions::tests::architecture_migration
- Implementation: src/architecture.rs
- Implementation: src/checks/control.rs
- Implementation: src/checks.rs
- Implementation: src/actions/install.rs
- Implementation: src/workflow/debt.rs
- Implementation: src/workflow/reports.rs
- Implementation: src/common.rs
- Implementation: src/main.rs
- Test-source: src/checks/tests.rs

#### Scenario: Adoption omitted architecture

- **WHEN** a Go project has only behavioral checks and no architecture model
- **THEN** the incremental gate fails and identifies the missing architecture work

#### Scenario: Control stopped working

- **WHEN** a model accepts production code and also accepts the forbidden import injected in an
  isolated copy
- **THEN** the strict gate rejects its architecture evidence

#### Scenario: Control copy resolves imports like the project

- **WHEN** a Python project resolves sibling imports through a nested `pyproject.toml`
- **THEN** the isolated copy keeps that file, so AEL rejects the injected import there too

- Verify: test checks::tests::architecture_control_keeps_python_projects

### Requirement: Boundary lint export

`specify boundaries --linter <eslint|depguard|import-linter>` SHALL derive native linter rules from
the components and forbidden dependencies that `ael map` reports. Rules SHALL forbid only direct
imports, as AEL does. Rust SHALL NOT be exported, since Clippy cannot express module boundaries
inside a crate. Specify does not run the linter.

#### Scenario: Gateway package

- **WHEN** `.ael` lets the API reach the database only through the store
- **THEN** the exported rules reject an API import of the database and allow the store's

- Implementation: src/architecture/lint.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/main.rs
- Test-source: src/architecture/lint.rs
- Verify: test architecture::lint::tests::boundary_lint_export
- Verify: test architecture::lint::tests::lint_exports_config_accepted
- Verify: test architecture::lint::tests::boundary_region_update
- Verify: test architecture::lint::tests::boundary_exports_in_gate

#### Scenario: No package path

- **WHEN** an owned glob has no literal package or module prefix, or Go has no root `go.mod`
- **THEN** the rule is skipped with a reason instead of guessed

#### Scenario: Write and check

- **WHEN** `--write` names a JSON file
- **THEN** the file is written whole, and any other file changes only between its
  `# specify:begin:boundaries` and `# specify:end:boundaries` lines
- **AND** `--check` exits 1 when the file differs

#### Scenario: Stale export

- **WHEN** `.ael` changes and a file listed in `architecture.lintExports` still has the old rules
- **THEN** the gate reports the file and the command that refreshes it

#### Scenario: Listed exports

- **WHEN** `formal/specify.json` sets `architecture.lintExports` to a list, empty or of entries with
  a supported `linter` and a project-relative `path`
- **THEN** the configuration loads, and any other value is rejected with the expected shape

#### Scenario: Rust sources

- **WHEN** the project has Rust sources
- **THEN** no Rust rules are exported and the output says that AEL enforces Rust boundaries
