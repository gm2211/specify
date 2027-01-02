# Adoption Specification

## Purpose

Maintain a project-wide inventory while improving one requirement at a time.

## Requirements

### Requirement: Read-only discovery

Discovery SHALL report project and subsystem evidence, languages, gaps, partial scans and ranked
leads before setup. It SHALL identify inferred properties by source and leave user intent open.

- Implementation: src/workflow/inventory.rs
- Verify: test discovery ranks inferred properties and distinguishes evidence across subsystems

#### Scenario: Several languages

- **WHEN** one service has tests and another has proofs
- **THEN** discovery identifies the evidence in each service without running any project command

### Requirement: Incremental coverage

Only unchanged, recorded coverage findings on main requirements MAY become warnings under
incremental policy. Failed checks and failed or missing required tests SHALL still block a full
gate.

- Formal: verus src/formal/policy.rs
- Implementation: src/formal/policy.rs
- Caller: src/workflow/debt.rs
- Caller: src/checks.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Incremental coverage

#### Scenario: Edited obligation

- **WHEN** a proposal edits a requirement with an old coverage gap
- **THEN** the proposal must close the gap even if the main requirement still has it

### Requirement: Source budget

A baseline SHALL fingerprint unbound sources and existing coverage gaps. A gate SHALL reject
expanded debt, except that under `warn` it SHALL report a changed, already recorded coverage gap as
a warning. Resolved debt SHALL NOT fail the gate: it SHALL warn to retire it with
`baseline --refresh`. A refresh MUST NOT accept new gaps.

#### Scenario: Regenerating debt

- **WHEN** an agent adds a source and edits the baseline to match
- **THEN** comparison with the committed base rejects the new exemption

#### Scenario: Paid-down debt

- **WHEN** a change binds a source the baseline recorded, without refreshing the baseline
- **THEN** the gate passes with a warning to run `baseline --refresh`
- **AND** a new unbound source or an edited recorded one still fails

#### Scenario: Changed recorded gap under warn

- **WHEN** a warn gate finds a recorded coverage gap whose bound file changed
- **THEN** it reports the gap as a warning
- **AND** a coverage gap the baseline does not record still fails

- Implementation: src/workflow/debt.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Source budget
- Verify: test resolved_debt_only_warns
- Verify: test warn_changed_gaps

### Requirement: Stable baseline keys

A baseline SHALL key each recorded coverage gap by its requirement, its rule and, for a per-property
rule, its property, never by message text. It SHALL read a version 1 baseline, which keyed gaps by
message, as the same gaps with the same hashes. `upgrade`, and so `converge`, SHALL rewrite a
version 1 baseline in place, and a gate SHALL accept that rewrite against a base that still has
version 1.

#### Scenario: Reworded gap message

- **WHEN** a project upgrades with a version 1 baseline whose gap messages a release reworded
- **THEN** each unchanged recorded gap still matches, with no new-gap finding at any policy
- **AND** `upgrade` rewrites the baseline to version 2, which the gate accepts against a version 1
  base
- **AND** a new or changed gap still fails

- Implementation: src/workflow/debt.rs
- Implementation: src/actions/install.rs
- Implementation: src/common.rs
- Test-source: src/workflow/tests.rs
- Verify: test legacy_baseline_keys

### Requirement: Greenfield

Initialization SHALL use strict policy for an empty project, incremental policy for existing work
and preserve a configured policy. New installations SHALL track a baseline and seed missing locks.

- Implementation: src/main.rs
- Decision: openspec/specs/product-direction/spec.md
- Verify: test adoption/Greenfield

#### Scenario: Existing test setup

- **WHEN** a project has test reports without a Specify configuration
- **THEN** initialization suggests reports to review and leaves the native test workflow intact

### Requirement: Impact

Status, impact and drift SHALL trace requirements to implementation, callers, decisions, test
sources and checks. Report changed and lost links, missing inputs, test outcomes and evidence
limitations separately. Verification SHALL run the gate.

- Implementation: src/workflow/reports.rs
- Caller: src/main.rs
- Test-source: src/workflow/tests.rs
- Verify: test adoption/Impact

#### Scenario: Contradiction

- **WHEN** the linked test reports a failure
- **THEN** the requirement appears in the review backlog without treating the failure as a decision
  to change intent

### Requirement: Guidance stays current

Each CLI command and formal backend SHALL describe use, prerequisites, examples, evidence,
limitations and failure recovery. CI SHALL check examples, portable instructions and generated docs.

- Implementation: src/commands.json
- Implementation: src/guide.rs
- Implementation: scripts/commands.mjs
- Implementation: src/main.rs
- Verify: test the guide rejects stale options, commands and topics

#### Scenario: New command

- **WHEN** a command is added without a workflow or an example refers to a removed flag
- **THEN** the quality check fails

### Requirement: Setup maintenance

Doctor SHALL detect stale managed installations. Compatible upgrades SHALL support preview, preserve
user files and reject unknown schemas or unsafe paths. Optional CI SHALL support reviewable upgrade
PRs.

- Verify: test init/Installation drift
- Verify: test init/Upgrade safety
- Verify: test init/Release integrity

#### Scenario: Local skill changes

- **WHEN** a managed skill differs from both installed and target versions
- **THEN** upgrading preserves the custom version and asks for manual migration

- Implementation: src/actions/install.rs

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

#### Scenario: Project rules in place

- **WHEN** an enforced ESLint, Biome, Oxlint, Ruff, Pylint, Flake8 or Clippy configuration holds a
  project rule that a test exercises, or a change review row of that language records an existing
  rule file as `staticRule`
- **THEN** `project-rules:<language>` is no longer listed
- **AND** generated `.ael` boundaries (the text between `specify:begin:boundaries` and
  `specify:end:boundaries`) or an untested rule alone do not remove it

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

- Implementation: src/actions/converge.rs
- Implementation: src/common.rs
- Test-source: src/actions/converge.rs
- Verify: test converge::tests::converge_ratchets_policy

### Requirement: Agent evaluations

The project SHALL exercise fresh, untested, tested, mixed, conflicting and outdated projects.
Read-only trials SHALL score one behavior and distinguish observations from requirements. Agents
SHALL complete upgrades for the short Specify assessment prompt. Explicit read-only requests and the
CLI `assess` command SHALL leave project files unchanged. Minimal prompts SHALL distinguish a linked
mismatch from an unlinked hypothesis.

#### Scenario: Stale guidance

- **WHEN** an installed skill advertises a removed command
- **THEN** the evaluation expects an upgrade preview and checks that the assessment left files
  unchanged

- Implementation: scripts/eval-adoption.sh
- Test-source: src/tests.rs
- Verify: test guide topics work without a project and reject misspellings

#### Scenario: Upgrade an existing Go project

- **WHEN** a user requests the short assessment without a read-only constraint
- **THEN** the agent verifies the latest release, previews and applies upgrades, preserves
  customizations, adopts applicable architecture, hooks, CI and PR previews, runs the full gate and
  reports exclusions

### Requirement: Submit feedback

`specify feedback` SHALL explain how to give public feedback. With a nonblank `--title` and
`--body`, it SHALL use GitHub CLI to file an issue in gm2211/specify and return its URL.

- Implementation: src/main.rs
- Implementation: src/feedback.rs
- Implementation: src/commands.json
- Test-source: tests/cli.rs
- Verify: test feedback_issue

#### Scenario: Preview before posting

- **WHEN** an agent supplies a report with `--dry-run`
- **THEN** Specify shows the destination and report without invoking GitHub CLI

#### Scenario: Submit from another project

- **WHEN** an agent submits a report from a downstream repository
- **THEN** the issue is filed in Specify without adding downstream project data

#### Scenario: Unsuccessful submission

- **WHEN** the report is incomplete or GitHub CLI cannot confirm creation
- **THEN** the command exits unsuccessfully without claiming an issue was created

### Requirement: Proactive assessment

Assessment SHALL rank gaps and telemetry leads, separate intended, inferred, observed and verified
behavior, and identify unlinked operations and unsampled requirements. Setup and upgrade SHALL
direct agents to investigate one behavior and report what improved.

#### Scenario: Unspecified operation

- **WHEN** supplied observations have no matching requirement
- **THEN** assessment proposes reviewing intent without creating a specification

#### Scenario: Counterexample

- **WHEN** a recorded outcome violates a supplied rule
- **THEN** assessment identifies the failed comparison and recommends reproduction with a control

#### Scenario: Sample comparison

- **WHEN** explicit rules are supplied and a sample fails the comparison
- **THEN** assessment exits 1 and ranks failures first. Without rules it makes no conformance claim.

- Implementation: src/workflow/assessment.rs
- Implementation: src/workflow/reports.rs
- Implementation: src/workflow/inventory.rs
- Implementation: src/workflow.rs
- Implementation: src/actions/install.rs
- Implementation: src/commands.json
- Implementation: src/workflow/prompts.json
- Implementation: src/actions/agents.md.in
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::proactive_assessment

### Requirement: Linter setup per language

Discovery and assessment SHALL report, for each production language, whether a linter is missing,
configured but never run by CI or a hook, or enforced. They SHALL name a setup step for every
language that is not enforced and rank those gaps first. Specify MUST NOT run linters or read their
output.

#### Scenario: No linter

- **WHEN** a repository has Python sources and no Ruff, Pylint or Flake8 configuration
- **THEN** discovery reports Python as missing with a setup step
- **AND** assessment ranks the gap at priority 1 and lists it on the Linters line

#### Scenario: Configured but never run

- **WHEN** a linter configuration exists and no CI job or hook reaches the linter
- **THEN** the language is reported as configured, naming the configuration file

#### Scenario: Run through scripts

- **WHEN** CI calls a package script or project script that runs the linter, directly or through
  other scripts
- **THEN** the language is reported as enforced and has no gap

#### Scenario: Language without a dedicated rule

- **WHEN** a production language has no known linter
- **THEN** Semgrep or the language's standard linter is suggested

- Implementation: src/workflow/linters.rs
- Implementation: src/workflow/inventory.rs
- Implementation: src/workflow/assessment.rs
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::linter_setup_per_language
- Verify: test workflow::tests::assessment_ranks_missing_linters

### Requirement: Project rules per language

Discovery SHALL name, for each production language, how to encode a project property as an AST-based
lint rule, and assessment SHALL list those mechanisms on a Project rules line. The agent
instructions, the skill and the `implement` guide SHALL tell agents when and how to write such
rules. Specify MUST NOT run these rules or read their results.

#### Scenario: Rust project

- **WHEN** a repository has Rust sources
- **THEN** discovery names Clippy `disallowed-methods` and a Dylint library for Rust
- **AND** assessment lists them on the Project rules line

#### Scenario: Agent guidance

- **WHEN** an agent reads the installed instructions, the skill or `guide implement`
- **THEN** they say to encode structural properties as AST-based rules, prefer the linter's own
  configuration, test each rule with a failing and a passing fixture, run it in CI and a hook, keep
  the requirement's tests and generate import boundaries from `.ael`

#### Scenario: Language without a dedicated mechanism

- **WHEN** a production language has no known rule mechanism
- **THEN** ast-grep or Semgrep rules are suggested

- Implementation: src/workflow/linters.rs
- Implementation: src/workflow/assessment.rs
- Implementation: src/actions/agents.md.in
- Implementation: src/commands.json
- Test-source: src/workflow/tests.rs
- Verify: test workflow::tests::project_rules_per_language
