## ADDED Requirements

### Requirement: Pull request spec preview

Managed CI SHALL summarize new, changed and removed requirements in one updated PR comment. Show a
count chart, behavior excerpts, declared properties and short code examples when available.

- Formal: none (Markdown rendering and GitHub permissions are integration behavior)
- Implementation: src/workflow/pr_spec.rs
- Verify: test ci-workflow/Local pull request description
- Verify: test ci-workflow/Pull request spec preview

#### Scenario: Local pull request description

- **WHEN** an agent prepares a PR after setup or upgrade without hosted CI
- **THEN** installed instructions SHALL direct it to render the committed diff from the target's
  merge base with `pr-spec` and refresh only the managed section of the PR body
- **AND** malformed or duplicate markers SHALL fail without editing the input

- Implementation: skills/specify-sdd/SKILL.md
- Implementation: src/actions/agents.md.in
- Test-source: tests/cli.rs

#### Scenario: Compare a proposed merge

- **WHEN** the formal job compares its root with the first parent
- **THEN** it includes active proposals, ignores archived copies and separates gate outcomes

#### Scenario: Fork pull request

- **WHEN** the PR comes from a fork
- **THEN** the read-only job summary contains the preview and the comment job skips posting

- Implementation: .github/workflows/formal.yml
- Implementation: .github/workflows/gate-comment.yml
- Implementation: .github/workflows/ci.yml

#### Scenario: Review an edit

- **WHEN** a pull request changes a requirement or its property
- **THEN** reviewers can compare the previous and proposed wording or property

#### Scenario: No spec changes

- **WHEN** a pull request leaves requirements unchanged
- **THEN** the preview says so without claiming any checks passed

## MODIFIED Requirements

### Requirement: Local and CI checks agree

Specify SHALL share core checks with CI, including README lint and both demos. Local gates SHALL
match hosted targets, use fresh reports, save tables and propagate failures without Actions.
Maintainers SHALL be able to pack and smoke-test a host release with a checksum locally.

- Formal: none (repository workflow integration tested with the local runner and GitHub Actions)
- Verify: test ci-workflow/Local and CI checks agree

#### Scenario: Cloud minutes exhausted

- **WHEN** a contributor runs `npm run check` locally with the documented toolchain
- **THEN** the same core checks run and every configured formal gate must pass

#### Scenario: Source of the decision

- **WHEN** a reader asks why these checks exist
- **THEN** the record is the request of 2026-12-16, "remember CI sometimes is skipped because I run
  out of cloud minutes - this should be part of local checks too (in fact CI and local checks should
  stay in sync)"

- Implementation: scripts/bump-version.sh
- Implementation: scripts/check-core.sh
- Implementation: scripts/check-gates.mjs
- Implementation: scripts/pack-local.sh
- Implementation: scripts/check-demo.mjs
- Implementation: examples/snooze/demo.mjs
- Implementation: examples/snooze/worker.mjs

- Implementation: scripts/lint-all.sh
- Test-source: scripts/rust.test.mjs
- Dependency: scripts/rust-tests.json
