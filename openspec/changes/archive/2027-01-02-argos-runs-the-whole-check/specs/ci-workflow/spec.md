## ADDED Requirements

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

## MODIFIED Requirements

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
- Test-source: scripts/merge.test.mjs
