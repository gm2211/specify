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
- Implementation: eslint.config.mjs
- Test-source: scripts/rust.test.mjs
- Dependency: scripts/rust-tests.json
