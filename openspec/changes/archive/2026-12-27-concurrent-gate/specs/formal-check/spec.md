## MODIFIED Requirements

### Requirement: Quint backends

Verification SHALL use TLC by default, which explores every reachable state, or Apalache with
`backend=apalache`, bounded by `max-steps` (default 10). `mode=simulate` SHALL use Quint's own
runner and require `max-steps`, `samples` and `seed`. Options that do not apply to the chosen
backend or mode SHALL be rejected. The report labels evidence as exhaustive, bounded, simulation, or
proof.

- Formal: none (input/output behavior, covered by unit tests)

#### Scenario: Concurrent projects

- **WHEN** TLC or Apalache translates a Quint model
- **THEN** Specify requests an allocated local endpoint to avoid contention on the default port
- **AND** concurrent runs in one gate never receive the same endpoint

- Verify: test TLC temporal checks
- Verify: test Quint never falls back to a shared server
- Verify: test concurrent_quint_runs_get_distinct_endpoints

#### Scenario: Step bound on TLC

- **WHEN** a TLC link sets `max-steps`
- **THEN** the line is rejected as invalid

- Implementation: src/checks/adapters.rs
