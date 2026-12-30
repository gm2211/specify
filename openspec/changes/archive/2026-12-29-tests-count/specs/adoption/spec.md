## MODIFIED Requirements

### Requirement: Convergence checklist

Each step that needs an agent's judgment SHALL be a checklist item with a stable `id`, a `status`, a
`summary`, the exact `next` command and a `guide` reference. Required items SHALL cover adoption,
legacy contracts, unbound surfaces, linters, architecture and setup conflicts. Other suggestions
SHALL be advisory and SHALL NOT block convergence.

#### Scenario: Legacy contract

- **WHEN** a project still has a `specify.spec/` or `<name>.spec/` YAML contract
- **THEN** a `legacy-spec:<path>` item points to `audit --spec` and docs/migration-0.8.md until the
  contract is migrated and removed

#### Scenario: Unbound surface

- **WHEN** no requirement binds any source under a top folder such as `ios/` or `macos/`
- **THEN** a `bind-surface:<folder>` item stays until a requirement binds one of its sources

#### Scenario: Advisory work

- **WHEN** a language has an AST rule mechanism or the repository has inferred properties
- **THEN** `project-rules:<language>` and `invariants` items are listed as advisory

#### Scenario: Redundant waivers

- **WHEN** a requirement that is not marked `Invariant: yes` has both `Formal: none (reason)` and a
  `Verify: test`
- **THEN** a `redundant-waivers` advisory lists the waiver line so it can be deleted
- **AND** converge lists no modeling gap for tested requirements that are not invariants

- Formal: none (finite report composition, tested on fixtures)
- Implementation: src/actions/converge.rs
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_reports_adoption
- Verify: test converge::tests::converge_is_idempotent

### Requirement: Incremental coverage

Only unchanged, recorded coverage findings on main requirements MAY become warnings under
incremental policy. Failed checks and failed or missing required tests SHALL still block a full
gate.

- Formal: verus src/formal/policy.rs
- Implementation: src/formal/policy.rs
- Caller: src/workflow/debt.rs
- Caller: src/checks.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Incremental coverage

#### Scenario: Edited obligation

- **WHEN** a proposal edits a requirement with an old coverage gap
- **THEN** the proposal must close the gap even if the main requirement still has it
