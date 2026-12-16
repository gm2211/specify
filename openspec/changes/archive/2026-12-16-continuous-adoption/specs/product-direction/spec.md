## ADDED Requirements

### Requirement: Continuous discovery and incremental adoption

Specify SHALL guide agents across project maturity levels, keep discovery current and apply its own
adoption workflow to this repository.

- Formal: none (product direction)

#### Scenario: Adoption decisions

- **WHEN** deciding how to onboard projects
- **THEN** honor these user decisions recorded on 2026-12-16

> I should be able to ask any agent on any repo to start using specify and it should work regardless
> of whether it's a new repo just getting started, an repo with different and varying levels of
> formal validation and/or testing - let's talk through what you think that should look like

> B with incremental from A

> how do we make sure this skill is kept up to date as other features are added or changed?

> do it all, including the discovery and incremental adoption workflow we discussed. make sure
> specify uses all of this on itself, get fable to review, iterate and merge

## MODIFIED Requirements

### Requirement: Enforce spec-driven development

Specify SHALL enforce spec-driven development rather than only report on it: one gate covers the
chain from requirement to model to test, and agents, git hooks and CI run it. Specify SHALL read a
project's test reports and MUST NOT run application tests. New projects start `strict`; existing
ones start `incremental` unless a prior configuration is present.

- Formal: none (product decision)

#### Scenario: Source of the decision

- **WHEN** a reader asks why Specify gates work
- **THEN** the record is the request of 2026-11-11, "figure out the current usefulness of this and
  how we could turn this more and more into something of a useful companion to enforce
  spec-driven-development and formal validation", followed by "implement plan" in reply to the
  roadmap that recommended reading test reports without running tests, and strict for new projects

#### Scenario: Agent weakens a property

- **WHEN** an agent edits a linked property without an OpenSpec change proposal
- **THEN** the strict gate fails in the agent's Stop hook and in CI
