## ADDED Requirements

### Requirement: Idempotent convergence

Specify SHALL let an agent bring any project up to the latest guidance with one idempotent command
that applies mechanical steps and lists judgment calls.

Source (2026-12-26)

> make sure they are up-to-date with the latest specify guidance (including any spec migration +
> addition of invariants, linters, ...)

> ideally all of this would be possible with an idem-potent command/tool driven by an agent.

- Formal: none (product decision)
- Verify: test converge::tests::converge_is_idempotent

#### Scenario: Fleet upgrade

- **WHEN** an agent runs `converge` on a project that already follows the current guidance
- **THEN** nothing changes and the project reports converged
