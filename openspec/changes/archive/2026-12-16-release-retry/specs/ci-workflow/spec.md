## ADDED Requirements

### Requirement: Release retry

When a release run fails because a job was cancelled before it ran, such as a native build that no
hosted runner picked up, the failed jobs SHALL re-run automatically, at most twice. Runs that fail
for any other reason SHALL NOT be retried.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Verify: test ci-workflow/Release retry
- Dependency: .github/workflows/release-retry.yml

#### Scenario: Runner never assigned

- **WHEN** the macOS arm64 build is cancelled because no hosted runner picked it up
- **THEN** the failed jobs re-run, up to the third attempt, per the request of 2026-12-16, "Sure,
  bounded retries are good"

#### Scenario: Build failure

- **WHEN** a native build fails with no cancelled jobs
- **THEN** the run is not retried
