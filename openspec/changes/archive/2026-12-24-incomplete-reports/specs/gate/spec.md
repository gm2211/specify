## ADDED Requirements

### Requirement: Unfinished test reports fail verification

A report that shows its run did not finish SHALL fail every `Verify:` link as `incomplete-report`,
whatever other reports hold. `ok` and `not ok` SHALL count only as whole words, and JUnit attributes
SHALL be read in single or double quotes.

- Formal: none (input/output behavior, covered by unit tests)
- Verify: test report_completeness_and_token_boundaries
- Verify: test strict_gate_rejects_incomplete_and_single_quoted_reports
- Implementation: src/checks/evidence.rs

#### Scenario: Signs of an unfinished run

- **WHEN** a report is empty or unreadable, holds a TAP `Bail out!`, a plan that does not match its
  results at some subtest level, a `TAP version` stream without a top-level plan or an open
  diagnostic block, or is JUnit XML with an unterminated testcase, testsuite, comment or CDATA
  section
- **THEN** every link is reported as `incomplete-report`

#### Scenario: The test run stopped early

- **WHEN** one report passes the linked test and another ends in `Bail out!` or short of its plan
- **THEN** the link is reported as `incomplete-report`

#### Scenario: Single-quoted failure

- **WHEN** a JUnit testcase with single-quoted attributes holds a failure
- **THEN** that link is reported as `failed`
