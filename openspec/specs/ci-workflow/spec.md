# ci-workflow Specification

## Purpose

A reusable GitHub workflow lets any repository run its formal checks in CI with one `uses:` line.

## Requirements

### Requirement: Reusable workflow

The workflow SHALL install `specify-ref` and gate `root` with the requested policy and timeout. All
active changes run. Auto installs linked tools. A single tool filters behavioral checks. A list
installs the selected tools and gates all links. A configured `.ael/kcl.mod` SHALL always select
AEL.

- Verify: test ci-workflow/Reusable workflow

#### Scenario: Minimal adoption

- **WHEN** a repository adds a job with `uses: gm2211/specify/.github/workflows/formal.yml@<tag>`
- **THEN** its linked checks, policy and lock are gated on every CI run

#### Scenario: Pull request reviews

- **WHEN** the workflow runs for a pull request
- **THEN** a separate job with no permissions block, running no project code, reads the reviews with
  the job token and passes them to the gate

- Implementation: examples/linked-tools.rs

### Requirement: Base ref and test reports

On pull requests the workflow SHALL pass the proposed merge’s base parent to the gate as `--base`.
When the `test-reports-artifact` input names an artifact uploaded earlier in the run, the workflow
SHALL download it into the root before the gate runs.

- Verify: test ci-workflow/Base ref and test reports

#### Scenario: Weakened property in a pull request

- **WHEN** a pull request edits a linked property with no change proposal
- **THEN** the gate compares against the base branch's lock and the job fails

#### Scenario: Evidence for the proposed merge

- **WHEN** Specify tests itself on a pull request
- **THEN** the report producer and strict gate check the same proposed merge revision

#### Scenario: Test results from another job

- **WHEN** a test job uploads its JUnit report and the caller passes the artifact's name
- **THEN** the gate reads that report for `Verify:` lines

### Requirement: Checksum-pinned tools

The workflow SHALL install pinned versions of Quint and LemmaScript (registry tarballs, sha512),
Apalache, which also provides TLC (sha256), Lean, Dafny, Verus and AEL (release archives, sha256)
when selected, and MUST fail before running checks when a download does not match its checksum.

- Verify: test ci-workflow/Checksum-pinned tools
- Implementation: scripts/install-ael.sh

#### Scenario: Tampered download

- **WHEN** a downloaded archive's checksum differs from the pinned value
- **THEN** the job fails at the install step

### Requirement: Results in the job summary

The workflow SHALL write the gate's traceability table and failures to the job log and the GitHub
job summary, and the job SHALL fail when the gate does.

- Verify: test ci-workflow/Results in the job summary

#### Scenario: Reading results on a PR

- **WHEN** a reviewer opens the formal job from a PR's checks
- **THEN** the summary shows one row per requirement

### Requirement: Gate result cache

The workflow SHALL restore and save the gate's cache directory with actions/cache, keyed by the
specify ref, tool versions and a hash of the model files, unless the `cache` input is `false`, in
which case it SHALL pass `--no-cache` to the gate.

- Verify: test ci-workflow/Gate result cache

#### Scenario: Second run of an unchanged model

- **WHEN** a pull request is updated without touching any model
- **THEN** the gate reuses the passing checks cached by the earlier run

### Requirement: Opt-in pull request comment

A separate `gate-comment.yml` workflow, declaring `pull-requests: write`, SHALL post the gate table
(the `specify-gate-table` artifact from `formal.yml`) as one pull request comment and edit it on
later runs. `formal.yml` SHALL keep `permissions: contents: read` and have no comment input. The
comment SHALL show the gate's waiver list outside the folded results.

- Verify: test ci-workflow/Opt-in pull request comment

#### Scenario: Updated pull request

- **WHEN** a pull request whose caller uses the comment workflow is pushed to again
- **THEN** the existing gate comment is edited rather than a second one added

#### Scenario: Caller without the comment job

- **WHEN** the caller grants only `contents: read` and does not call the comment workflow
- **THEN** the gate runs as before and no comment is posted

### Requirement: Lean projects

When Lean is selected and the root has a `lakefile.lean` or `lakefile.toml`, the workflow SHALL run
`lake build` and run the checks under `lake env`.

- Verify: test ci-workflow/Lean projects

#### Scenario: Lake project

- **WHEN** the root has a `lakefile.toml`
- **THEN** checks run with the project's compiled dependencies available

### Requirement: Release tarballs

A push to `main` whose `package.json` version has no release yet SHALL publish a GitHub release
tagged `v<version>` with the packed `specify-<version>.tgz` and its `SHA256SUMS`, so projects can
install a pinned version globally.

- Verify: test ci-workflow/Release tarballs
- Implementation: Cargo.toml
- Dependency: .github/workflows/release.yml

#### Scenario: Version bump merged

- **WHEN** a merge to `main` sets the version to `0.8.2`
- **THEN** `releases/download/v0.8.2/specify-0.8.2.tgz` installs with `npm install --global`

- Implementation: scripts/build.sh
- Implementation: bin/compat.mjs

### Requirement: Release retry

When a release run fails because a job was cancelled before it ran, such as a native build that no
hosted runner picked up, the failed jobs SHALL re-run automatically, at most twice. Runs that fail
for any other reason SHALL NOT be retried.

- Verify: test ci-workflow/Release retry
- Dependency: .github/workflows/release-retry.yml

#### Scenario: Runner never assigned

- **WHEN** the macOS arm64 build is cancelled because no hosted runner picked it up
- **THEN** the failed jobs re-run, up to the third attempt, per the request of 2026-12-16, "Sure,
  bounded retries are good"

#### Scenario: Build failure

- **WHEN** a native build fails with no cancelled jobs
- **THEN** the run is not retried

### Requirement: Local and CI checks agree

Specify SHALL share core checks with CI, including README lint and both demos. Local gates SHALL
match hosted targets, use fresh reports, save tables and propagate failures without Actions.
Maintainers SHALL be able to pack and smoke-test a host release with a checksum locally.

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

### Requirement: One script runs the whole check

`scripts/check.sh` SHALL install the pinned tools and run the whole check on an unprepared machine.

- Verify: test ci-workflow/One script prepares a machine and runs the whole check

#### Scenario: Argos checks a pull request on its own Mac

- **WHEN** Argos runs `scripts/check.sh` in a fresh checkout
- **THEN** the pinned tools are installed, every check runs and any failure fails the script

- Implementation: scripts/check.sh
- Implementation: scripts/install-shellcheck.sh
- Test-source: scripts/merge.test.mjs

### Requirement: Agents leave merging to Argos

The repository's Claude Code hook SHALL refuse a command that merges a pull request or pushes to
main, and SHALL let every other command through.

- Verify: test ci-workflow/Agents leave merging to Argos

#### Scenario: An agent tries to merge its own pull request

- **WHEN** Claude Code is about to run `gh pr merge`, GitHub's merge API or a push to main
- **THEN** the hook blocks the command and says how to ask Argos for the merge

#### Scenario: Source of the merge decision

- **WHEN** a reader asks why agents do not merge
- **THEN** the record is the request of 2027-01-02, "it should be something in all repos that all
  agents that build locally follow"

- Implementation: .claude/hooks/merge-through-argos.sh
- Test-source: scripts/merge.test.mjs

### Requirement: Pull request spec preview

Managed CI SHALL summarize new, changed and removed requirements in one updated PR comment. Show a
count chart, behavior excerpts, declared properties and short code examples when available.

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

### Requirement: Gate run records from CI

The reusable workflow SHALL push the run's gate records to `refs/notes/specify-gate` from a job that
runs no project code, using the permissions the caller grants. The job running the gate SHALL keep a
read-only token. Without `contents: write` the push SHALL be skipped without failing the run.

- Verify: test ci-workflow/Gate run records

#### Scenario: Read-only caller

- **WHEN** the calling job grants only `contents: read`
- **THEN** the run passes or fails on the gate alone
