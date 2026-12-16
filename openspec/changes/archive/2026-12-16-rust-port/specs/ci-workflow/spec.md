## MODIFIED Requirements

### Requirement: Reusable workflow

`.github/workflows/formal.yml` SHALL install `specify-ref` and run `specify gate` under `root`. It
accepts `tools`, `policy` and `timeout-ms` and ignores `change` because all active changes run.
Default `auto` installs tools linked by main specs or active changes. One explicit tool filters
checks to that tool. A list installs the requested tools and gates all links.

- Formal: none (GitHub workflow behavior, exercised by CI itself)

#### Scenario: Minimal adoption

- **WHEN** a repository adds a job with `uses: gm2211/specify/.github/workflows/formal.yml@<tag>`
- **THEN** its linked checks, policy and lock are gated on every CI run

- Implementation: examples/linked-tools.rs

### Requirement: Release tarballs

A push to `main` whose `package.json` version has no release yet SHALL publish a GitHub release
tagged `v<version>` with the packed `specify-<version>.tgz` and its `SHA256SUMS`, so projects can
install a pinned version globally.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Implementation: Cargo.toml
- Dependency: .github/workflows/release.yml

#### Scenario: Version bump merged

- **WHEN** a merge to `main` sets the version to `0.8.2`
- **THEN** `releases/download/v0.8.2/specify-0.8.2.tgz` installs with `npm install --global`

- Implementation: scripts/build.sh
- Implementation: bin/compat.mjs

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

- Implementation: scripts/lint-all.sh
- Test-source: scripts/rust.test.mjs
- Dependency: scripts/rust-tests.json
