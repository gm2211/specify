## MODIFIED Requirements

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
