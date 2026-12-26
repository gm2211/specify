## ADDED Requirements

### Requirement: Convergence

`specify converge` SHALL bring a project to the running release's guidance in one repeatable step.
It SHALL apply the mechanical steps itself: managed files and the version pin through upgrade, and
configuration defaults such as `reviewRecords`. It SHALL exit 0 only when nothing is left to apply
and no required checklist item remains, and a second run SHALL change nothing. Without an
installation it SHALL write nothing and report adoption.

#### Scenario: Older installation

- **WHEN** a project installed by an older release runs a newer release's `converge`
- **THEN** it refreshes the managed files and adds `reviewRecords`, and lists the rest with next
  commands
- **AND** a second run applies nothing, writes nothing and reports the same checklist

#### Scenario: No Specify

- **WHEN** a repository has no `formal/specify.json`
- **THEN** converge writes nothing and lists `adopt` with linter, surface and legacy items

- Formal: none (composes upgrade with read-only inventory; idempotence is tested on fixtures)
- Implementation: src/actions/converge.rs
- Implementation: src/main.rs
- Implementation: src/commands.json
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_is_idempotent
- Verify: test converge::tests::converge_reports_adoption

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

- Formal: none (finite report composition, tested on fixtures)
- Implementation: src/actions/converge.rs
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_reports_adoption
- Verify: test converge::tests::converge_is_idempotent

### Requirement: Policy ratchet

`converge --verify` SHALL run the gate and place the project on a policy ratchet from `warn` through
`incremental` to `strict`. A project whose gate fails at its current policy SHALL move to `warn`
with its debt in the baseline unless its `ratchet.floor` is at least that policy. A policy whose
gate runs clean SHALL become the floor. `--tighten` SHALL move to the tightest clean policy.
Converge SHALL never loosen a policy at or below its floor and SHALL report the stage in `ratchet`.

#### Scenario: Failing strict project

- **WHEN** a strict project without a floor fails the gate during `converge --verify`
- **THEN** its policy becomes `warn`, its debt is recorded and reruns change nothing

#### Scenario: Clean gate

- **WHEN** the strict gate runs clean and the agent passes `--tighten`
- **THEN** the policy becomes `strict` with `ratchet.floor` set to `strict`

#### Scenario: Regression after reaching strict

- **WHEN** a project with a strict floor fails the gate
- **THEN** the policy stays strict and a required `gate` item names the failures

- Formal: none (policy transitions are tested on a fixture repository)
- Implementation: src/actions/converge.rs
- Implementation: src/common.rs
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_ratchets_policy
