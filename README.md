# Specify

Specify gates [OpenSpec](https://github.com/Fission-AI/OpenSpec) requirements in projects written in
any language. Link the checks that fit each requirement and point `Verify:` at tests in your
project's JUnit or TAP reports. Run `specify gate` locally and in CI.

Specify uses all five verifiers on itself. Quint checks state transitions, Lean proves the rule for
accepting a nonempty list of successful checks, Verus checks the Rust functions that judge results,
LemmaScript verifies the TypeScript policy for failed tests, and AEL checks the boundaries between
the CLI, verification core and project setup. The CLI includes the Rust functions as WebAssembly.
Using it requires Node, with no Rust build in consuming projects.

## Set up a project

```bash
npm install --global https://github.com/gm2211/specify/releases/download/v0.13.0/specify-0.13.0.tgz
specify init    # openspec init, formal/, gate policy, AGENTS.md, Claude Code skill and hooks
specify gate    # checks, coverage policy, Verify test results and the drift lock
```

Then add CI, which installs the linked tools with pinned checksums, runs the gate against the base
branch, and puts the result table in the job summary:

```yaml
jobs:
  formal:
    uses: gm2211/specify/.github/workflows/formal.yml@v0.13.0
```

The npm package named `specify` is unrelated; install from the GitHub release as above, or in a Node
project as a dev dependency: `npm install --save-dev github:gm2211/specify#v0.13.0`. Bumping the tag
is how a project picks up a new Specify.

## Find a behavioral bug with any agent

Ask the agent to run `specify guide` and `specify investigate --deep`. Both work before setup.
Narrow a large repo with `--area src/orders` or review a branch with `--base origin/main`. The
inventory lists unconfirmed leads. Have the agent trace one promise to the production caller,
reproduce a failure and check a nearby passing case. Review the English rule, model and native test
together. [Walkthrough and evidence limits](docs/investigation.md).

## What a link looks like

```markdown
### Requirement: Count reaches the cap

The counter SHALL reach its cap when steps keep being taken.

- Formal: quint formal/Counter.qnt reachesCap temporal main=Counter
- Formal: quint formal/Counter.qnt reachesCap temporal main=CounterBefore expect=fails
```

```text
| Requirement                   | Check                                            | Expect | Result |   |
| counter/Count reaches the cap | quint reachesCap in Counter (temporal, tlc)       | holds  | holds  | ✓ |
| counter/Count reaches the cap | quint reachesCap in CounterBefore (temporal, tlc) | fails  | fails  | ✓ |
```

```markdown
### Requirement: Lease is exclusive

- Formal: quint formal/lease.qnt exclusive
- Formal: quint formal/lease.qnt exclusive main=LeaseBefore expect=fails
- Verify: test lease/Lease is exclusive

### Requirement: CSV export has a header row

- Formal: none (pure input/output, covered by tests)
```

```text
| Requirement                      | Model  | Before model | Test  |
| lease/Lease is exclusive         | 1/1 ✓  | 1/1 ✓        | 1/1 ✓ |
| export/CSV export has a header   | waived | -            | -     |
Gate open: 2/2 checks as expected, 1 waived, policy strict.
```

## Check a production caller

Record what the caller returned. Use an independent requirement to decide what it should have
returned. The native test runner can use any language. Try the stock reservation example:

```sh
specify discover --root examples/observations --observations events.jsonl --format text
specify conform --root examples/observations --observations events.jsonl --rules rules.json
specify impact --base origin/main --format text
```

[Discover and check rules](docs/observations.md), [compare finite cases](docs/refinement.md),
[challenge callers with mutations](docs/mutation.md) and [bind reports to inputs](docs/receipt.md).
See [the development workflow](docs/impact.md) for binding syntax and migration from lock v1.

## What the gate enforces

Under the `strict` policy (the default for new projects; existing projects start with `warn`):

- **Coverage**: every requirement has a `Formal:` link or a `Formal: none (reason)` waiver.
- **Non-vacuity**: every Quint property that must hold is also linked with `expect=fails` on a
  "before" model, so a property that can never fail is caught.
- **Model to code**: every modeled requirement names a test with `Verify:`, and that test passed in
  the project's own JUnit or TAP report. `specify trace export` writes the model's traces for the
  test to replay. Specify reads reports; it never runs tests.
- **No silent weakening**: `formal/specify.lock` records every link and a hash of its property.
  Removing a link, flipping `expect` or editing a property fails against the base branch unless an
  OpenSpec change proposal names the requirement.
- **Agents cannot stop on red**: `specify init` installs a Claude Code Stop hook and a pre-push hook
  that run the gate on changed models.

## What a check can be

- **Invariants and temporal properties**, checked by TLC (every reachable state) by default, or by
  Apalache (bounded) or random simulation.
- **`expect=fails`** keeps a "before" model that must produce a counterexample, so a property that
  can never fail is caught.
- **Lean theorems** with standard axioms. Use `challenge=` to pin definitions and `witness=` for a
  concrete non-vacuity claim.
- **TypeScript contracts** via `- Formal: lemmascript src/policy.ts` with LemmaScript and Dafny.
- **Rust contracts** via `- Formal: verus src/library.rs` for a standalone Verus library.
- **Architecture** via `- Formal: ael .ael` for a project with source bindings in AEL.
- **OpenSpec changes**: the gate checks every active change's delta specs before archive.
- **Counterexamples**: a failing property prints the states that lead to the violation.
- **A Claude Code skill** (`specify-formal-properties`) that `specify init` installs, covering when
  to model a requirement, Quint vs Lean, fairness, before models and conformance tests.

A passing gate covers the linked checks and reports. It cannot establish that a formalization
faithfully captures the English requirement or that every code path satisfies it. See
[formal checks and the gate](docs/formal.md) for the full syntax and
[migration notes](docs/migration-0.8.md) if you used Specify 0.7's own spec format.

## Review claims and reproduce bugs

```sh
specify audit --requirement 'capability/Requirement name' --file src/example.ts --lane breeze --semantics wp --format markdown
```

[Advisory audits](docs/agent-audit.md) prepare independent English review, ClaimCheck mappings and
Meta code-proof briefs locally. Replay findings in the application. Gate evidence comes from linked
checks and test reports.

## Develop

```bash
npm ci && npm run quality
mkdir -p reports
npm test -- --test-reporter=junit --test-reporter-destination=reports/junit.xml
rustup run 1.99.1 bash scripts/test-quint-connect.sh reports/quint-connect.tap
bash scripts/observe-exits.sh
bash scripts/test-refinement.sh
bash scripts/test-caller-mutations.sh reports/mutations.json
./specify receipt > reports/receipt.json
./specify gate --format text --no-cache   # quint, lake, verus, lsc, dafny and ael on PATH
```

Lean Comparator uses Linux bubblewrap by default. See
[trusted local verification](docs/formal.md#approved-lean-claims) before running on macOS.
