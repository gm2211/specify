## MODIFIED Requirements

### Requirement: Ratchet to strict

Projects onboarded by a fleet upgrade SHALL start on the `warn` policy, and agents SHALL tighten
each one toward `strict` as its gate runs clean, without loosening it again.

Source (2026-12-26), choosing "Warn only" on a card asking how the upgrade across projects should
treat the strict gate, then

> how do we ratchet it up so we can have strict everywhere? feels like your agents could own make
> that happen for all repos in the screenshot I had shared

#### Scenario: Debt paid down

- **WHEN** an onboarded project's strict gate runs clean
- **THEN** the agent moves it to strict and later runs keep it there

#### Scenario: Recorded debt touched under warn

- **WHEN** a change edits a file covered by a requirement with recorded debt under `warn`
- **THEN** the gate reports it as a warning without closing, while `incremental` and `strict` fail

Source (2026-12-29), replying to a proposal that under policy `warn` only, an edit to a file whose
coverage debt is already recorded would show as a warning in the gate output and on the PR instead
of failing the gate, with `incremental`, `strict`, lock checks, weakening checks and waiver approval
unchanged:

> ok

- Formal: none (product decision)
- Verify: test converge::tests::converge_ratchets_policy
- Verify: test warn_changed_gaps

### Requirement: Native Rust implementation

Specify SHALL implement the existing command and verification behavior in Rust.

Source (2026-12-16)

> rewrite all of specify's typescript to rust while preserving its spec

- Formal: none (implementation language and integration are checked by the build and native tests)
- Implementation: src/main.rs
- Implementation: src/actions.rs
- Implementation: src/workflow.rs
- Dependency: Cargo.lock
- Test-source: tests/cli.rs

#### Scenario: Existing users

- **WHEN** a project runs the native CLI with its existing requirements and reports
- **THEN** the CLI preserves command names, output formats, evidence rules and exit statuses

- Verify: test formal-check/Verus process exit
- Verify: test gate_hook_exit_contract
