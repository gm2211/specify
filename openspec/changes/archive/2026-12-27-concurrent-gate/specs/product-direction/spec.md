## ADDED Requirements

### Requirement: Concurrent checks by default

The gate SHALL run several checks at once by default instead of one at a time, as long as concurrent
runs reach the same verdicts as serial ones.

Source (2026-12-27), asked whether to change the default of `--jobs 1` after the full gate took 292
s with `--jobs 1` and 105 s with `--jobs 8`, with identical results

> Raise the default

#### Scenario: Gate without options

- **WHEN** an agent runs the gate without `--jobs`
- **THEN** checks run concurrently and the verdicts match a `--jobs 1` run

- Formal: none (product decision)
- Verify: test concurrent_quint_runs_match_serial_runs
