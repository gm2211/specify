## MODIFIED Requirements

### Requirement: Release tarballs

A push to `main` whose `package.json` version has no release yet SHALL publish a GitHub release
tagged `v<version>` with the packed `specify-<version>.tgz` and its `SHA256SUMS`, so projects can
install a pinned version globally.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Implementation: src/version.ts
- Dependency: .github/workflows/release.yml

#### Scenario: Version bump merged

- **WHEN** a merge to `main` sets the version to `0.8.2`
- **THEN** `releases/download/v0.8.2/specify-0.8.2.tgz` installs with `npm install --global`

### Requirement: Local and CI checks agree

Specify SHALL share its core checks between local development and CI, including README lint and both
demo outcomes. The local full check SHALL also run the formal gates configured in CI, using fresh
test reports and the local checkout. Running it SHALL NOT require a GitHub Actions job.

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
- Implementation: scripts/check-demo.mjs
- Implementation: examples/snooze/demo.mjs
- Implementation: examples/snooze/worker.mjs
