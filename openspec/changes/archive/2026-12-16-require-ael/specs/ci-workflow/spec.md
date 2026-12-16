## MODIFIED Requirements

### Requirement: Reusable workflow

The workflow SHALL install `specify-ref` and gate `root` with the requested policy and timeout. All
active changes run. Auto installs linked tools. A single tool filters behavioral checks. A list
installs the selected tools and gates all links. A configured `.ael/kcl.mod` SHALL always select
AEL.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Verify: test ci-workflow/Reusable workflow

#### Scenario: Minimal adoption

- **WHEN** a repository adds a job with `uses: gm2211/specify/.github/workflows/formal.yml@<tag>`
- **THEN** its linked checks, policy and lock are gated on every CI run

- Implementation: examples/linked-tools.rs

### Requirement: Checksum-pinned tools

The workflow SHALL install pinned versions of Quint and LemmaScript (registry tarballs, sha512),
Apalache, which also provides TLC (sha256), Lean, Dafny, Verus and AEL (release archives, sha256)
when selected, and MUST fail before running checks when a download does not match its checksum.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Verify: test ci-workflow/Checksum-pinned tools
- Implementation: scripts/install-ael.sh

#### Scenario: Tampered download

- **WHEN** a downloaded archive's checksum differs from the pinned value
- **THEN** the job fails at the install step
