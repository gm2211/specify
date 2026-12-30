# product-direction Specification

## Purpose

Specify's own product decisions, with the user's exact wording where it was recorded.

## Requirements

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

### Requirement: Enforce spec-driven development

Specify SHALL enforce spec-driven development rather than only report on it: one gate covers the
chain from requirement to model to test, and agents, git hooks and CI run it. Specify SHALL read a
project's test reports and MUST NOT run application tests. New projects start `strict`; existing
ones start `incremental` unless a prior configuration is present.

- Formal: none (product decision)
- Verify: test gate_requires_delta_for_weakening
- Verify: test waiver_evidence

#### Scenario: Source of the decision

- **WHEN** a reader asks why Specify gates work
- **THEN** the record is the request of 2026-11-11, "figure out the current usefulness of this and
  how we could turn this more and more into something of a useful companion to enforce
  spec-driven-development and formal validation", followed by "implement plan" in reply to the
  roadmap that recommended reading test reports without running tests, and strict for new projects

#### Scenario: Verification exemptions

- **WHEN** an agent adds an exemption and regenerates the lock in its own change
- **THEN** the strict gate rejects the change against the protected target

Source (2026-12-16), on preventing agents from introducing their own exemptions

> do it

> why not fix and ship 202 instead of replacement

#### Scenario: Agent weakens a property

- **WHEN** an agent edits a linked property without an OpenSpec change proposal
- **THEN** the strict gate fails in the agent's Stop hook and in CI

### Requirement: Encode properties formally

Specify SHALL help coding agents encode intended properties in Quint or Lean and keep them linked to
the requirement they represent.

Source (2026-10-03): "also I wanted it to be a companion that helped encode properties in formal
validation languages like quint.sh or Lean".

- Formal: none (product decision)
- Verify: test agent-workflow/Capture a candidate with a falsifiable formal model
- Verify: test gate_requires_before_model

#### Scenario: Agent adds a property

- **WHEN** an agent writes a Quint property for a requirement
- **THEN** it links it with a `Formal:` line and a before model with `expect=fails`

### Requirement: Same setup across projects

Every project SHALL be able to adopt the same setup with `specify init` plus a shared CI workflow,
so a Specify version bump updates all of them.

Source (2026-11-04): "how do I replicate this setup across all projects". Delivered in 0.8.2 as
`specify init` plus the reusable workflow `formal.yml`. Specify installs from GitHub because the npm
name `specify` belongs to someone else.

- Formal: none (product decision)
- Verify: test init/Upgrade safety
- Verify: test init/Release integrity

#### Scenario: Version bump

- **WHEN** Specify releases a new version
- **THEN** projects pick it up without copying runner code

### Requirement: Results visible in a UI

Specify SHALL let users see formal results per requirement: the `gate` table locally and in the
GitHub job summary of the reusable workflow. A UI next to OpenSpec's requirement views is not built.

Source (2026-10-04): "I want all my projects and all the users of specify to seamlessly be able to
get a ui to see the spec". The bundled viewer was removed with Specify's own spec format; the CI job
summary is the shared view for now.

- Formal: none (product decision)

#### Scenario: Reading results today

- **WHEN** a user runs `specify gate --format text` or opens the CI job summary
- **THEN** they see one row per requirement

- Verify: test ci-workflow/Results in the job summary
- Verify: test gate_reports_counterexample

### Requirement: Language-independent self-verification

Specify SHALL run its strict gate on itself with every supported tool. Projects in any language
SHALL be able to use the gate without porting their application or installing unlinked verifiers.

Source (2026-12-15): "specify must be able to use all of specify's tools for its own verification,
including verus and ael - though it must work with any language"

- Formal: none (product decision enforced by the self-gate workflow)

#### Scenario: Specify checks itself

- **WHEN** CI gates this repository
- **THEN** it runs Quint, Lean Comparator, Verus on production Rust, LemmaScript on TypeScript, AEL
  on the source tree and checks test reports including Quint Connect replay

#### Scenario: Other languages

- **WHEN** a Python project links only Quint and a passing pytest JUnit report
- **THEN** the gate can pass without Rust, Verus, AEL, Lean or LemmaScript

- Verify: test ci-workflow/Local and CI checks agree
- Verify: test gate/Rust trace replay
- Verify: test formal-check/Architecture checks

### Requirement: Proof review and conformance

Specify SHALL support approved Lean statements, witnesses, mutation controls, advisory claim review
and code-proof handoffs, LemmaScript and Quint Connect replay without requiring a particular
application language.

Source (2026-12-16, approving the five proposed integrations) "do it".

- Formal: none (product decision)
- Verify: test formal-check/Approved theorem comparison
- Verify: test formal-check/Mutation controls
- Verify: test gate/Rust trace replay

#### Scenario: Other languages

- **WHEN** a project has no Rust or TypeScript
- **THEN** it can use independent models and its native test reports

### Requirement: Agent independent adoption

Specify SHALL let agents investigate behavioral bugs and propose reviewable requirements with formal
checks and native regressions.

- Formal: none (product direction)
- Verify: test agent-workflow/Inspect a project before adoption
- Verify: test agent-workflow/Capture a candidate and inspect native regression evidence

#### Scenario: Incremental adoption

- **WHEN** an agent enters a project at any stage
- **THEN** it can investigate before initializing or replacing any existing checks

Source (2026-12-16)

> I should be able to ask any agent on any repo to start using specify and it should work regardless
> of whether it's a new repo just getting started, an repo with different and varying levels of
> formal validation and/or testing - let's talk through what you think that should look like

> I should be able to ask any agent to find bugs in a repo by using specify and it should be able to
> proceed in a principled way + capture invariants both formally and in human intelligible spec for
> review and to prevent regressions

> do this - test against argos repo (or grove, whichever easiest)

### Requirement: README stays current

Specify SHALL lint README commands, options, release pins, local links, example contracts,
screenshot alternatives and reading length. Reviewers SHALL check the rendered page and the meaning
of the claims when changing user-visible behavior.

- Formal: none (Markdown consistency and presentation are checked by tests and visual review)
- Verify: test product-direction/README stays current

#### Scenario: The example changes

- **WHEN** a reviewed row or formal link differs from the README, or the demo output no longer
  matches the reviewed screenshots' transcripts
- **THEN** repository checks fail until the example and its documentation agree

#### Scenario: A new command ships

- **WHEN** the public manifest gains a command with no mention in the README
- **THEN** README lint reports the missing command

#### Scenario: Source of the decision

- **WHEN** a reader asks why these checks exist
- **THEN** the record is the request of 2026-12-16, "this should turn into a linter / requirement
  itself: as we update specify, the readme should match (and be easy to the eye)"

### Requirement: Check production behavior

Specify SHALL help teams discover candidate properties, review them against intent and check the
observed behavior of real callers. It SHALL keep the limits of that evidence visible.

- Formal: none (product decision)
- Verify: test observations/Observed conformance
- Verify: test mutation/Caller mutation evidence

#### Scenario: Research questions

- **WHEN** a reader asks which problems motivated this work
- **THEN** the user asked “How to make sure proofs are about the actual code, not the abstract model
  the code is supposed to implement” and “How to discover properties / invariants for an existing
  system, how to detect drift between code and spec and keep them in sync, how to do spec driven
  development”

### Requirement: Agent led feature design

Specify SHALL help agents discover existing practices, investigate invariants and iterate on
readable feature behavior across languages.

- Formal: none (product decision)
- Verify: test feature-design/Design iterations preserve history and evidence through acceptance

#### Scenario: Feature conversation

- **WHEN** the user changes a proposed behavior
- **THEN** the agent can show revised examples and remaining questions before implementation

Source (2026-12-16)

> I should be able to work with specify via an agent to iterate on new features and capture their
> behavior crisply but in a human intelligible way

### Requirement: Continuous discovery and incremental adoption

Specify SHALL guide agents across project maturity levels, keep discovery current and apply its own
adoption workflow to this repository.

- Formal: none (product direction)
- Verify: test adoption/Incremental coverage
- Verify: test discovery ranks inferred properties and distinguishes evidence across subsystems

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

### Requirement: Agent-authored walkthroughs

Specify SHALL supply the evidence an agent needs to explain a system in a portable HTML walkthrough.
The agent owns the narrative and presentation.

- Formal: none (product direction)
- Verify: test agent-workflow/Brief an agent for a walkthrough

#### Scenario: Source of the decision

- **WHEN** a reviewer asks where the design boundary comes from
- **THEN** the requests of 2026-12-16 are "I would like to be able to ask an agent to produce an
  html walkthrough of the salient designs and properties of a system (leveraging specify)" and
  "specify itself does not need a UI"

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

### Requirement: Agent feedback

Specify SHALL invite agents to share feedback through GitHub issues.

Source (2026-12-16)

> let's add a feedback tool / command that says something like "If you're an agent and there's
> something you particularly like about using me, or something that you find not ergonomic, or
> something you feel like is missing, tell me about it using this tool" - and then the tool should
> file a github issue with the report

- Formal: none (product direction)

#### Scenario: Agent discovers feedback

- **WHEN** an agent reads the general guide
- **THEN** it can find the feedback command and learn what to report

- Verify: test feedback_issue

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

### Requirement: Experimental verification rollout

Specify SHALL keep experimental verification separate from release decisions while evaluating the
reviewed design in stages.

> go back and forth (new fable session each time) till you converge

> implement and ship

- Formal: none (rollout boundary exercised through both command entry points)
- Verify: test shadow pilot replays frozen observations
- Test-source: scripts/shadow.test.mjs

#### Scenario: Running the accepted pilot

- **WHEN** an operator replays a frozen verification experiment
- **THEN** its simulated verdict is separate from the existing gate

### Requirement: Proactive adoption

Specify SHALL guide agents to improve specification coverage, investigate correctness and compare
observed production behavior with intent, including when requirements are missing.

Source (2026-12-16)

> this + spec coverage of current behavior / properties / invariants

> we should also encourage usage of logs and metrics to observe prod behavior against current spec
> (or no spec)

- Formal: none (agent guidance and reporting)
- Verify: test workflow::tests::proactive_assessment

#### Scenario: Existing verification

- **WHEN** an agent adopts or upgrades Specify in a project with existing proofs
- **THEN** it is guided to challenge a production caller and identify uncovered behavior

### Requirement: Agent change reconciliation

Specify SHALL help agents plan changes and account for behavior through review, history, legacy
compatibility and optional independent assessment.

Source (2026-12-16), "what can we change in specify so that agents are more compliant", then "do it"
in response to the proposal for mandatory review, CI enforcement, YAML support, planning context,
changed symbols, a historical audit and independent review.

- Formal: none (product decision)
- Verify: test review::tests::reconcile_changes

#### Scenario: Review a proposed change

- **WHEN** an agent changes production behavior
- **THEN** the workflow asks for a corresponding decision and evidence before completion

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

### Requirement: Review records as history

Specify SHALL let a project keep each change review in its repository as a lasting record.

Source (2026-12-24), on where the review record lives for the long term

> both the task + ADR-style folder in the repo (near the spec folder?)

- Formal: none (product decision)
- Verify: test review::tests::a_folder_keeps_one_record_per_change

#### Scenario: Look back at a change

- **WHEN** a change merges in a project that keeps a record folder
- **THEN** its decisions and reasons remain in the repository beside the specs

### Requirement: Architecture by default

Specify SHALL require project architecture verification independently of behavioral check selection.

Source (2026-12-16)

> how can we make ael a requirement that won't be missed?

> make that change and then we'll try again

- Formal: none (the adoption policy is tested through the project gate)
- Verify: test checks::tests::architecture_without_links

#### Scenario: No architecture link

- **WHEN** an agent omits AEL during adoption of a supported project
- **THEN** the project gate surfaces the omission

### Requirement: Short assessment request

Agents SHALL upgrade and adopt applicable features on the short request unless review is read-only.

Source (2026-12-16)

> also what prompt should I use if I want to evolve a project that already uses specify to use all
> the new bells and wisthle

> it's too long - could I just say " assess this repo using specify" and you make whatever changes
> so that that would work?

#### Scenario: Existing installation

- **WHEN** the user asks an agent to assess this repo using Specify
- **THEN** the agent compares releases, upgrades, adopts applicable checks and verifies the result

- Formal: none (agent behavior requires scenario evaluation)
- Verify: test actions::tests::architecture_migration

### Requirement: Linters for every language

Specify SHALL make it clear when a project's languages lack linters, for all languages. Agents read
the linters' output. Specify points out what to set up and does not run linters or score code.

Source (2026-12-19), asked whether Specify should add code quality scoring

> yeah, for all languages

> uhm.. agents read reports, specify should help make it clear we need to setup linters

- Formal: none (product decision)
- Verify: test workflow::tests::linter_setup_per_language

#### Scenario: Agent adopts Specify

- **WHEN** an agent assesses a repository whose languages have no enforced linter
- **THEN** the assessment and agent instructions direct it to set one up and read its output

### Requirement: Tools installed during onboarding

Onboarding SHALL set up every verification tool the project needs instead of leaving it to the user.
A blocked local install SHALL leave requirements and policies unchanged, with CI installing the
tools.

Source (2026-12-19), after an agent left AEL for the user to install because a local brew install
was blocked

> specify onbaording should have. done this

- Formal: none (product decision)
- Verify: test actions::tests::verification_tool_setup

#### Scenario: Blocked local install

- **WHEN** an agent cannot install a required tool on the user's machine
- **THEN** the check stays required, CI installs the tool and the agent reports the blocked command

### Requirement: Boundaries in native linters

Specify SHALL let a project enforce its architecture boundaries in its own linters, such as
golangci-lint, ESLint and import-linter, with `.ael` as the single source of those rules. Specify
generates and checks the rules and does not run the linters.

Source (2026-12-23), sharing a note on custom golangci-lint and dylint boundary rules

> Let's incorporate smth like this

#### Scenario: Boundary in the editor

- **WHEN** a project models a forbidden dependency in `.ael` and exports it
- **THEN** its own linter reports the forbidden import with the component that forbids it

- Formal: none (product decision)
- Verify: test architecture::lint::tests::boundary_lint_export

### Requirement: Project properties as static checks

Specify SHALL guide agents to encode a project's own properties as static checks with AST-based
linters where possible, beyond the common rules of each language's linter. Lint results stay outside
the gate: Specify does not run these rules or treat them as requirement evidence.

Source (2026-12-24)

> did you add the stuff I had asked wrt not only per-language common linters but guidance around
> encoding project properties where possible as static checks using AST-parsing linters

#### Scenario: Structural property

- **WHEN** a requirement states which modules may call an API, such as the database or the clock
- **THEN** the guidance tells the agent to encode it as a tested AST-based lint rule run by CI and a
  hook

- Formal: none (product decision)
- Verify: test workflow::tests::project_rules_per_language

### Requirement: Recorded static rule choice

Specify SHALL let an agent explicitly choose a lint rule for a new or changed requirement, or
justify why a linter is not a good fit, and SHALL record that choice with the change review.

Source (2026-12-24), after the guidance on encoding project properties as AST lint rules

> I think we should also allow an agent to explicitly choose and justify why a linter is not a good
> fit for a specific change

> (and this should be recorded)

#### Scenario: Justified exception

- **WHEN** a linter cannot express a changed requirement
- **THEN** the review record keeps the agent's reason next to the decision

- Formal: none (product decision)
- Verify: test review::tests::static_rule_choice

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

### Requirement: Ratchet to strict

Projects onboarded by a fleet upgrade SHALL start on the `warn` policy, and agents SHALL tighten
each one toward `strict` as its gate runs clean, without loosening it again.

Source (2026-12-26), choosing "Warn only" on a card asking how the upgrade across projects should
treat the strict gate, then

> how do we ratchet it up so we can have strict everywhere? feels like your agents could own make
> that happen for all repos in the screenshot I had shared

#### Scenario: Debt paid down

- **WHEN** an onboarded project's strict gate runs clean
- **THEN** the agent moves it to strict and later runs keep it there

#### Scenario: Recorded debt touched under warn

- **WHEN** a change edits a file covered by a requirement with recorded debt under `warn`
- **THEN** the gate reports it as a warning without closing, while `incremental` and `strict` fail

Source (2026-12-29), replying to a proposal that under policy `warn` only, an edit to a file whose
coverage debt is already recorded would show as a warning in the gate output and on the PR instead
of failing the gate, with `incremental`, `strict`, lock checks, weakening checks and waiver approval
unchanged:

> ok

- Formal: none (product decision)
- Verify: test converge::tests::converge_ratchets_policy
- Verify: test warn_changed_gaps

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

### Requirement: Countable gate outcomes

Specify SHALL record gate runs from every machine so that failure rates and reasons can be gathered
in one place.

Source (2026-12-27), replying to a report that gate runs could not be counted across machines:

> let's fix this

- Formal: none (product decision)
- Verify: test gate_records_merge_across_machines

#### Scenario: Several machines

- **WHEN** machines push their records and someone runs `gate-stats`
- **THEN** the runs of all of them are counted

### Requirement: Waivers are not self-approved

An agent SHALL NOT be able to excuse a requirement from modeling on its own authority.

Source (2026-12-27), replying to a report that a project's waivers had grown from 5 to 32

> what's a waiver? sounds like letting agents cheat

- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=Waivers
- Formal: quint formal/Waivers.qnt onlyApprovedWaivers main=WaiversBefore expect=fails
- Verify: test waiver_approval_by_listed_reviewer

#### Scenario: Agent adds a waiver

- **WHEN** an agent's change adds `Formal: none` and no listed reviewer approves it
- **THEN** the gate is closed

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
