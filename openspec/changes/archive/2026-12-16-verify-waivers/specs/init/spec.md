## MODIFIED Requirements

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
