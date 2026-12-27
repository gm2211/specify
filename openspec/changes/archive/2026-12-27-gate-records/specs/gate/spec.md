## ADDED Requirements

### Requirement: Gate run records

Every `specify gate` run in a Git repository SHALL keep a record in Git. Records MUST NOT hold file
contents or the raw host name, and recording MUST NOT change the verdict.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_run_records_are_written
- Verify: test gate_records_opt_out
- Verify: test gate_recording_never_fails_the_gate

#### Scenario: Two runs on one commit

- **WHEN** the gate runs twice on the same commit
- **THEN** a note under `refs/notes/specify-gate` and a file in the Git common directory keep both
  records, each with its time, commit, branch, hashed host name, version, policy, verdict, wall time
  and failing reason codes with requirement IDs, and no messages

#### Scenario: Opt-out

- **WHEN** `SPECIFY_GATE_RECORD=0` or `gate.record: false` is set
- **THEN** no record is written

#### Scenario: Records cannot be written

- **WHEN** the record cannot be saved or pushed
- **THEN** the gate warns and returns the verdict it reached

- Test-source: tests/records.rs
- Implementation: src/checks/records.rs
- Implementation: src/checks.rs
- Implementation: src/common.rs
- Implementation: src/main.rs

### Requirement: Shared gate records

With `--push-records` or `gate.pushRecords`, the gate SHALL merge the records on `origin` with the
local ones and push `refs/notes/specify-gate`, so that machines pushing at the same time lose no
record.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_records_merge_across_machines
- Implementation: src/checks/records.rs

#### Scenario: Concurrent machines

- **WHEN** two clones push records for the same commit at the same time
- **THEN** the remote holds every record from both

### Requirement: Gate statistics

`specify gate-stats` SHALL fetch the records and report pass rate, failures by reason and p50 and
p95 wall time, overall, by week and by host hash, counting each record once. `--since` SHALL limit
the dates and `--json` SHALL print the numbers as JSON.

- Formal: none (input/output behavior, covered by tests)
- Verify: test gate_stats_aggregate
- Verify: test gate_records_merge_across_machines
- Implementation: src/checks/records.rs

#### Scenario: Same record in two places

- **WHEN** a record is in both the local file and a note
- **THEN** it is counted once
