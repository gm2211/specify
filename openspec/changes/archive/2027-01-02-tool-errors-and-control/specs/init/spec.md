## MODIFIED Requirements

### Requirement: Verification tool installer

Init and upgrade SHALL write `formal/install-tools.sh`. It SHALL install the reusable workflow's
pinned tool versions into `.specify/tools`, verify every download's checksum and use no package
manager or sudo. The CLI SHALL put `.specify/tools/bin` first on PATH.

- Implementation: src/actions/install-tools.sh.in
- Implementation: formal/install-tools.sh

#### Scenario: Tampered download

- **WHEN** a tool archive's checksum differs from the pinned value
- **THEN** the installer fails and links nothing into `.specify/tools/bin`

- Verify: test actions::tests::tool_installer_rejects_tampered_downloads
- Verify: test actions::tests::tool_installer_matches_ci_pins

#### Scenario: Interrupted install

- **WHEN** an install fails halfway, or an earlier one left a `.specify/tools/bin` wrapper whose
  program is missing
- **THEN** the failed install writes no wrapper
- **AND** `--check` fails and names the broken command, `doctor` counts the tool as missing and the
  next install replaces the wrapper

- Implementation: src/actions/install.rs
- Test-source: src/actions/tests.rs
- Verify: test actions::tests::tool_installer_reports_broken_wrappers
