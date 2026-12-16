## MODIFIED Requirements

### Requirement: OpenSpec formal companion

Specify SHALL be a small formal-check companion to OpenSpec: OpenSpec owns the spec format, and
Specify owns linking requirements to Quint, Lean, LemmaScript, Verus and AEL checks, running them,
and project setup.

Source (2026-11-04, approving the plan "OpenSpec plus a small formal checker"): "so turn specify
into this? how do I replicate this setup across all projects" and "tell the specify coordinator to
do it".

- Formal: none (product decision)

#### Scenario: Actions unavailable

- **WHEN** hosted checks cannot run
- **THEN** local commands remain available per the request of 2026-12-16, "all of specify must work
  even without github actions (via local git hooks? and/or test commands + agent guidance)"

#### Scenario: Removed surface

- **WHEN** a user runs a 0.7 command such as `spec lint`, `view` or `mcp`
- **THEN** Specify exits with an error pointing to the 0.8 migration notes

#### Scenario: New project

- **WHEN** a user wants requirements with formal checks in a new repository
- **THEN** they run `specify init` and add `Formal:` lines under OpenSpec requirements

- Verify: test adoption/Greenfield
- Verify: test init/Portable bootstrap
