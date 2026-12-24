## ADDED Requirements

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
