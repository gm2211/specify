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

- Implementation: src/actions/install.rs
- Implementation: src/actions/agents.md.in
- Implementation: src/actions/launcher.sh.in
- Implementation: src/actions/workflow.yml.in
- Implementation: src/actions/updater.yml.in
- Implementation: bin/specify

### Requirement: Pre-push hook

Init SHALL install `.git/hooks/pre-push` running `gate --hook pre-push --changed --skip-verify` when
the project is a git repository with no pre-push hook and no `core.hooksPath`, and SHALL NOT replace
or edit an existing hook.

- Formal: none (file setup behavior, covered by unit tests)
- Implementation: src/actions/install.rs

#### Scenario: Project with its own hook

- **WHEN** a pre-push hook already exists
- **THEN** init leaves it unchanged and reports that the hook was skipped
