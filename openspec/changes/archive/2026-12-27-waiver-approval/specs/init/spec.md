## MODIFIED Requirements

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
