# Worker Specification

## Purpose

Give a reviewer the complete decision table for one scheduler tick.

## Requirements

### Requirement: Start a job

On each tick the worker SHALL start exactly one job if it is awake and a job is queued.
Otherwise it SHALL start none.

| Worker  | Queue  | Starts |
| ------- | ------ | -----: |
| Awake   | Empty  |      0 |
| Awake   | Ready  |      1 |
| Snoozed | Empty  |      0 |
| Snoozed | Ready  |      0 |

- Formal: quint formal/Worker.qnt startRule main=Worker
- Formal: quint formal/Worker.qnt startRule main=Before expect=fails
- Verify: test worker/Start a job

#### Scenario: A job arrives during snooze

- **WHEN** the worker is snoozed and the queue has work
- **THEN** the next tick makes zero calls to start a job
