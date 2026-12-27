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

#### Scenario: Pull request reviews

- **WHEN** the workflow runs for a pull request
- **THEN** a separate job with no permissions block, running no project code, reads the reviews with
  the job token and passes them to the gate

- Implementation: examples/linked-tools.rs

### Requirement: Opt-in pull request comment

A separate `gate-comment.yml` workflow, declaring `pull-requests: write`, SHALL post the gate table
(the `specify-gate-table` artifact from `formal.yml`) as one pull request comment and edit it on
later runs. `formal.yml` SHALL keep `permissions: contents: read` and have no comment input. The
comment SHALL show the gate's waiver list outside the folded results.

- Formal: none (GitHub workflow behavior, exercised by CI itself)
- Verify: test ci-workflow/Opt-in pull request comment

#### Scenario: Updated pull request

- **WHEN** a pull request whose caller uses the comment workflow is pushed to again
- **THEN** the existing gate comment is edited rather than a second one added

#### Scenario: Caller without the comment job

- **WHEN** the caller grants only `contents: read` and does not call the comment workflow
- **THEN** the gate runs as before and no comment is posted
