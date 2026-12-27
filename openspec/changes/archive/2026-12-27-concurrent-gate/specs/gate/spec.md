## MODIFIED Requirements

### Requirement: Checks run concurrently

The gate SHALL run up to `--jobs` checks at the same time, by default one per available core and at
most eight, and report them in link order. `--jobs 1` SHALL run them one at a time. Concurrent
checks SHALL reach the same verdicts as serial ones.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Mixed results

- **WHEN** one of several concurrent checks fails
- **THEN** each result is reported at its link's position

#### Scenario: Default concurrency

- **WHEN** the gate runs without `--jobs` on a machine with four cores
- **THEN** up to four checks run at once, with the same results as `--jobs 1`

#### Scenario: Empty Quint home

- **WHEN** several Quint verify checks run concurrently before Apalache has been downloaded
- **THEN** the first one downloads it while the others that need it wait, and none fails for an
  overlapping install
- **AND** the same holds for the evaluator that the Rust simulator downloads

- Implementation: src/checks/runner.rs
- Verify: test concurrent_quint_runs_match_serial_runs
- Verify: test default_jobs_uses_available_cores

#### Scenario: Edited model

- **WHEN** any model file changes, or the tool version differs
- **THEN** every check runs again

- Verify: test gate_cache_tracks_models_and_filters_failed_runs
