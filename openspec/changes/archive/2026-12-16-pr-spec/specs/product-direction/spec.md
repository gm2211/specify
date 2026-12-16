## ADDED Requirements

### Requirement: Reviewable feature specs

Specify SHALL make new behavior and changes to existing behavior easy to review in pull requests.

Source (2026-12-16)

> I want PRs for repos using specify to have a quick high-level (ideally with charts, tiny code
> snippets, properties, ...) easy to digest spec for new features or spec changes for modifications
> to be included in pull requests

- Formal: none (reviewer comprehension requires human review)

#### Scenario: Review a feature

- **WHEN** a reviewer opens a pull request with a new requirement
- **THEN** the preview describes the feature and its declared checks

Source (2026-12-16)

> (could also be specify having skills / tools / hooks / ... and settings those up in repos)

- Verify: test ci-workflow/Pull request spec preview

## MODIFIED Requirements

### Requirement: Native Rust implementation

Specify SHALL implement the existing command and verification behavior in Rust.

Source (2026-12-16)

> rewrite all of specify's typescript to rust while preserving its spec

- Formal: none (implementation language and integration are checked by the build and native tests)
- Implementation: src/main.rs
- Implementation: src/actions.rs
- Implementation: src/workflow.rs
- Dependency: Cargo.lock
- Test-source: tests/cli.rs

#### Scenario: Existing users

- **WHEN** a project runs the native CLI with its existing requirements and reports
- **THEN** the CLI preserves command names, output formats, evidence rules and exit statuses

- Verify: test formal-check/Verus process exit
- Verify: test gate_hook_exit_contract
