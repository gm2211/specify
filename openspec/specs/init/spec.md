# init Specification

## Purpose

`specify init` prepares a project for OpenSpec plus formal checks with one command.

## Requirements

### Requirement: Set up OpenSpec

Init SHALL run `openspec init --tools <tools> .` (default `claude,codex`) in the project root when
`openspec/` does not exist, using `openspec` on PATH or a pinned `@fission-ai/openspec` through npx,
and SHALL preserve existing specs. `--skip-openspec` skips this step.

- Formal: none (file setup behavior, covered by unit tests)
- Implementation: src/main.rs

#### Scenario: New project

- **WHEN** `specify init` runs where no `openspec/` exists
- **THEN** OpenSpec is initialized and the output reports `openspec: initialized`

#### Scenario: OpenSpec fails

- **WHEN** `openspec init` exits non-zero
- **THEN** init exits 2 and writes no agent instructions

- Verify: test actions::tests::openspec_setup_preserves_existing_project
- Verify: test actions::tests::setup_failure_does_not_apply_installation

### Requirement: Formal folder

Init SHALL create `formal/` with a short README pointing to the current guide, without overwriting
an existing README.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test init/Portable bootstrap

#### Scenario: Repeated init

- **WHEN** init runs twice
- **THEN** `formal/README.md` keeps any edits from the first run

### Requirement: Managed agent instructions

Init SHALL add or update one `formal-workflow` managed region in AGENTS.md (or `--agents PATH`),
preserve all text outside it, and remove regions written by older Specify versions. The instructions
SHALL cover links, waivers, before models, `Verify:` lines, the gate and the lock.

- Formal: quint formal/ManagedRegion.qnt oneRegion main=ManagedRegion
- Formal: quint formal/ManagedRegion.qnt oneRegion main=ManagedRegionBefore expect=fails
- Verify: test init/Managed agent instructions

#### Scenario: Idempotent

- **WHEN** init runs twice
- **THEN** AGENTS.md contains exactly one `formal-workflow` region

#### Scenario: Legacy region

- **WHEN** AGENTS.md contains a `spec-workflow` region from Specify 0.7
- **THEN** that region is removed and surrounding text is kept

#### Scenario: Waiver approvals in managed CI

- **WHEN** init writes the CI workflow
- **THEN** it grants `pull-requests: read` so the gate can read waiver approvals

- Implementation: src/actions/install.rs
- Implementation: src/actions/agents.md.in
- Implementation: src/actions/launcher.sh.in
- Implementation: src/actions/workflow.yml.in
- Implementation: src/actions/updater.yml.in
- Implementation: bin/specify

### Requirement: Claude Code skill

By default init SHALL install `specify-sdd` in `.claude/skills` and `.agents/skills`. The portable
skill SHALL consult the installed CLI. `--tools none` uses repository instructions alone for agent
guidance.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test init/Portable bootstrap

#### Scenario: Default tools

- **WHEN** `specify init` runs without `--tools` on first installation
- **THEN** the Claude and Codex skills match the packaged skill

### Requirement: Gate policy file

Init SHALL preserve existing configuration. A new configuration SHALL use version 1 with strict
policy for empty projects and incremental policy when discovery finds existing work, and SHALL keep
change review records in the `openspec/reviews` folder.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test adoption/Greenfield
- Verify: test converge::tests::converge_is_idempotent

#### Scenario: Existing project

- **WHEN** init runs on existing code without OpenSpec
- **THEN** `formal/specify.json` sets `"policy": "incremental"`

### Requirement: Agent Stop hook

When the OpenSpec tools include `claude` or `all`, init SHALL add one Stop hook to
`.claude/settings.json` that runs `gate --hook stop --changed --skip-verify`, preserving every other
setting and updating its own hook in place on later runs.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test init/Portable bootstrap

#### Scenario: Repeated init

- **WHEN** init runs twice
- **THEN** `.claude/settings.json` holds exactly one Specify Stop hook

### Requirement: Pre-push hook

Init SHALL install `.git/hooks/pre-push` running `gate --hook pre-push --changed --skip-verify` when
the project is a git repository with no pre-push hook and no `core.hooksPath`, and SHALL NOT replace
or edit an existing hook.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test init/Portable bootstrap
- Implementation: src/actions/install.rs

#### Scenario: Project with its own hook

- **WHEN** a pre-push hook already exists
- **THEN** init leaves it unchanged and reports that the hook was skipped

### Requirement: Agent command

The managed instructions SHALL name `./specify` in Specify itself and use the pinned
`./formal/specify` launcher for other projects.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test init/Release integrity

#### Scenario: Global install

- **WHEN** the project has no local CLI
- **THEN** the instructions say to run `./formal/specify gate`

### Requirement: Verification tool report

Init, upgrade and doctor SHALL report under `toolchain` each tool that linked checks and the AEL
model need, whether it is on PATH or in `.specify/tools/bin`, and whether a project workflow runs
the reusable Specify workflow. Doctor SHALL fail while a required tool is installed neither locally
nor by CI.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test actions::tests::verification_tool_setup

#### Scenario: Missing architecture checker

- **WHEN** init runs on supported production code and AEL is not installed
- **THEN** the report names `bash formal/install-tools.sh ael` and says CI installs it when CI is
  set up

### Requirement: Verification tool installer

Init and upgrade SHALL write `formal/install-tools.sh`. It SHALL install the reusable workflow's
pinned tool versions into `.specify/tools`, verify every download's checksum and use no package
manager or sudo. The CLI SHALL put `.specify/tools/bin` first on PATH.

- Formal: none (installer behavior, covered by unit tests)
- Implementation: src/actions/install-tools.sh.in
- Implementation: formal/install-tools.sh

#### Scenario: Tampered download

- **WHEN** a tool archive's checksum differs from the pinned value
- **THEN** the installer fails and links nothing into `.specify/tools/bin`

- Verify: test actions::tests::tool_installer_rejects_tampered_downloads
- Verify: test actions::tests::tool_installer_matches_ci_pins

### Requirement: CI for GitHub projects

A first init SHALL install the pinned GitHub Actions workflow when the `origin` remote is on GitHub,
unless `--no-ci` is passed. Later runs SHALL keep the recorded choice, and `upgrade --ci` SHALL add
the workflow.

- Formal: none (file setup behavior, covered by unit tests)
- Verify: test actions::tests::github_projects_get_ci

#### Scenario: GitHub repository

- **WHEN** `specify init` runs in a repository whose origin is on github.com
- **THEN** `.github/workflows/specify.yml` runs the reusable gate, which installs the linked tools
