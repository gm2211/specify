# Change review Specification

## Purpose

Help agents reconcile changed code with intended behavior before merging.

## Requirements

### Requirement: Account for changed behavior

Specify SHALL require a decision per production path and affected requirement. The full gate SHALL
enforce the target's review policy and reject stale decisions, unrelated edits and unsupported
claims of passing tests. Independent findings SHALL remain advisory.

- Formal: none (Git snapshots, native reports and reviewer integration)

#### Scenario: An existing file gains a new action

- **WHEN** a mapped file changes and only an unrelated requirement is updated
- **THEN** the file still needs an explicit decision and supporting evidence

#### Scenario: Review a push

- **WHEN** the hosted workflow checks a push with a previous commit and review enabled
- **THEN** the gate compares the proposed tree with that commit

#### Scenario: New edits after review

- **WHEN** a reviewed implementation changes again
- **THEN** the previous comparison digest cannot approve it

- Implementation: src/review.rs
- Implementation: src/review/signals.rs
- Implementation: .github/workflows/formal.yml
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/main.rs
- Implementation: src/workflow/debt.rs
- Test-source: src/review/tests.rs
- Verify: test review::tests::reconcile_changes
- Verify: test ci-workflow/Base ref and test reports
- Test-source: scripts/readme.test.mjs

### Requirement: Static rule choice

A review decision of `new` or `changed` SHALL record `staticRule` with a `rule` and a `reason`. The
rule SHALL name an existing project lint rule file that enforces the requirement, or `none` when a
linter is not a good fit. Specify SHALL check that the choice and its reason are present and that a
named file exists, and SHALL leave whether the rule matches the requirement to the reviewer.

- Formal: none (presence and file checks on the review record)

#### Scenario: Rule recorded

- **WHEN** a changed requirement is enforced by an ast-grep rule in `lint/once.yml`
- **THEN** the decision records that path and a reason, and review passes once the file exists

#### Scenario: Linter not a good fit

- **WHEN** an agent decides a changed requirement depends on runtime state
- **THEN** the decision records `none` with that reason, and review keeps it in the record

#### Scenario: Choice missing

- **WHEN** a new or changed decision has no staticRule, a reason under three words or a missing file
- **THEN** review and the gate report the row as incomplete

- Implementation: src/review.rs
- Test-source: src/review/tests.rs
- Verify: test review::tests::static_rule_choice

### Requirement: Review as factory evidence

A review record SHALL stay valid while the compared file contents and affected requirements are
unchanged, whatever the base commit. The gate SHALL validate a record the caller names outside the
tree exactly as a committed one. A trusted reviewer MAY author every decision, and its record SHALL
be written only after passing the same validation. A project MAY keep one record per change in a
configured folder.

- Formal: none (Git snapshots, native reports and reviewer integration)

#### Scenario: The target moves on

- **WHEN** the target gains commits that touch neither a reviewed file nor an affected requirement
- **THEN** the existing record still matches the comparison
- **AND** a target edit to a reviewed file or its requirement makes the record stale
- **AND** with a legacy catalog any requirement edit makes the record stale

#### Scenario: A factory supplies the record

- **WHEN** the caller passes the gate an absolute path to a record outside the tree
- **THEN** the gate validates that record against the comparison and the test reports
- **AND** without that option the gate still requires the committed record

#### Scenario: A reviewer authors the decisions

- **WHEN** review runs with a trusted reviewer and `--decide`
- **THEN** the reviewer receives the rows without any implementer decision
- **AND** Specify writes the record only if every row passes validation
- **AND** a comparison with no rows needs no reviewer call

#### Scenario: A folder of records

- **WHEN** `reviewRecords` names a folder and a change is reviewed
- **THEN** review and the gate use the record in that folder whose digest matches the comparison
- **AND** records of earlier changes stay in place and approve nothing else
- **AND** a reviewer-authored record is written there under its digest

- Implementation: src/review.rs
- Test-source: src/review/tests.rs
- Verify: test review::tests::unrelated_merges_keep_a_review_fresh
- Verify: test review::tests::a_folder_keeps_one_record_per_change
- Verify: test review::tests::reviewer_authors_a_record_outside_the_tree

### Requirement: Plan and audit changes

Specify SHALL rank relevant requirements for a task and summarize first-parent history or selected
merge commits, distinguishing spec edits, model edits and possible gaps. Review, planning and
history SHALL support selected legacy YAML directories without migration. Historical file counts
MUST NOT be presented as semantic compliance.

- Formal: none (Git history and spec format interoperability)

#### Scenario: Existing project

- **WHEN** an agent selects a legacy catalog and a series of merge commits
- **THEN** the audit distinguishes changes in the selected catalog from other paths

- Implementation: src/review/catalog.rs
- Implementation: src/review/history.rs
- Implementation: src/commands.json
- Implementation: src/actions/agents.md.in
- Implementation: skills/specify-sdd/SKILL.md
- Test-source: src/review/tests.rs
- Verify: test review::tests::history_and_context
