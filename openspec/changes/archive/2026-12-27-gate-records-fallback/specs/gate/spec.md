## ADDED Requirements

### Requirement: Gate records wait for a writable repository

When the Git common directory cannot take a gate record, the record MUST be kept elsewhere and moved
into the notes by a later run or `gate-stats`, without losing or doubling it.

#### Scenario: Read-only common directory

- **WHEN** the gate runs in a linked worktree whose common directory is read-only
- **THEN** it keeps the record in the worktree's Git directory, the user's cache or the worktree's
  `.specify/cache`, in that order, and warns where

#### Scenario: Collection

- **WHEN** a later gate run or `gate-stats` can write the common directory
- **THEN** the waiting records of every worktree are appended to the notes and removed from where
  they waited, and an interrupted collection repeats without doubling a record

- Formal: quint formal/GateRecords.qnt noneLostOrDoubled main=GateRecords
- Formal: quint formal/GateRecords.qnt noneLostOrDoubled main=GateRecordsBefore expect=fails
- Verify: test gate_records_wait_while_the_common_directory_is_read_only
- Implementation: src/checks/records.rs
