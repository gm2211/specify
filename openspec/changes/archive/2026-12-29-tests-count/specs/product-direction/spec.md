## ADDED Requirements

### Requirement: Tests count under strict

Under the strict policy a requirement whose linked `Verify:` test passes SHALL count as covered
without a `Formal:` link or a waiver. Only requirements marked as invariants SHALL still need a
formal model. Waivers SHALL be for requirements with neither a test nor a model, and still need
approval.

Source (2026-12-29), Giulio's answer when asked whether a requirement with a linked passing test
should count at strict, with a model needed only for requirements marked as invariants:

> Tests count

- Verify: test strict_gate_counts_a_passing_test

#### Scenario: Tested requirement

- **WHEN** a requirement that is not marked `Invariant: yes` has a passing `Verify: test`
- **THEN** the strict gate needs no model or waiver for it

#### Scenario: Invariant

- **WHEN** a requirement is marked `Invariant: yes`
- **THEN** it needs a `Formal:` link or an approved waiver even with a passing test
