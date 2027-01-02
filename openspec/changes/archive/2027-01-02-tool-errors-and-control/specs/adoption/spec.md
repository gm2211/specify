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

#### Scenario: Project rules in place

- **WHEN** an enforced ESLint, Biome, Oxlint, Ruff, Pylint, Flake8 or Clippy configuration holds a
  project rule that a test exercises, or a change review row of that language records an existing
  rule file as `staticRule`
- **THEN** `project-rules:<language>` is no longer listed
- **AND** generated `.ael` boundaries or an untested rule alone do not remove it

- Implementation: src/workflow/linters.rs
- Verify: test workflow::tests::project_rules_are_recognized

#### Scenario: Redundant waivers

- **WHEN** a requirement that is not marked `Invariant: yes` has both `Formal: none (reason)` and a
  `Verify: test`
- **THEN** a `redundant-waivers` advisory lists the waiver line so it can be deleted
- **AND** converge lists no modeling gap for tested requirements that are not invariants

- Implementation: src/actions/converge.rs
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_reports_adoption
- Verify: test converge::tests::converge_is_idempotent
