## ADDED Requirements

### Requirement: Factory change review

Specify SHALL let a software factory produce the change review as evidence without slowing merges.

Source (2026-12-16)

> I don't wanna slow down my factory, but it feels like we want to do something, maybe we need a
> first class integration with Argos (our software factory)

Source (2026-12-18)

> the spec has to be committed though

- Formal: none (product decision)
- Verify: test review::tests::reviewer_authors_a_record_outside_the_tree

#### Scenario: A factory reviews a change

- **WHEN** a factory reviews a branch whose spec delta is committed with the code
- **THEN** its own reviewer can supply validated decisions without committing the record
