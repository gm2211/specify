# Specify

**Review what the software should do. Make the code demonstrate it on every pull request.**

Specify links plain-English [OpenSpec](https://github.com/Fission-AI/OpenSpec) requirements to
formal checks and tests in any language. Your test runner exercises the code. `specify gate` reads
its JUnit or TAP report, runs the linked checks and reports the result for each requirement.

## Can a snoozed worker start?

> On each tick the worker SHALL start exactly one job if it is awake and a job is queued. Otherwise
> it SHALL start none.

The [contract](examples/snooze/openspec/specs/worker/spec.md) fits in four rows. The
[test](examples/snooze/worker.test.mjs) reads these rows directly from Markdown, calls the
[worker](examples/snooze/worker.mjs) and counts calls to `start()`.

| Worker  | Queue | Starts |
| ------- | ----- | -----: |
| Awake   | Empty |      0 |
| Awake   | Ready |      1 |
| Snoozed | Empty |      0 |
| Snoozed | Ready |      0 |

An agent removes one condition in a refactor.

```diff
-  if (queued && !snoozed) start();
+  if (queued) start();
```

**The snoozed worker starts one job. The contract says zero.** Both models are unchanged. Only the
test catches the extra start.

![Strict gate closed. Snoozed with a ready job expected zero starts and got one.](docs/images/snooze-closed.png)

Restore the guard and all four cases pass. Here are the links under `Start a job`.

```markdown
- Formal: quint formal/Worker.qnt startRule main=Worker
- Formal: quint formal/Worker.qnt startRule main=Before expect=fails
- Verify: test worker/Start a job
```

Why is `fails` green? The rule must hold on `Worker` and produce a counterexample on the
[old model](examples/snooze/formal/Worker.qnt) (`Before`). With that counterexample and all four
test cases passing, the strict gate opens.

![Strict gate open. The rule holds on Worker, fails on Before and the implementation test passes.](docs/images/snooze-open.png)

### Run both versions

From a clone with Rust 1.99.1+, Node 22.13+, AEL 0.3.0 and Java 21, run the
[demo](examples/snooze/demo.mjs). It formats the gate's JSON and the test diagnostic shown above.
The bug runs in a temporary copy.

```sh
npm ci
npm install --global @informalsystems/quint@0.33.1
cd examples/snooze
node demo.mjs          # exits 0
node demo.mjs --bug    # exits 1
```

## What can you trust?

**100% of which cases?** The test covers all four Boolean input combinations for one synchronous
tick. It says nothing about two workers racing. A proof covers a precise statement under stated
assumptions. Review whether that statement matches the contract and whether the application uses the
verified result.

**Can an agent quietly weaken the rule?** The [drift lock](docs/formal.md#the-drift-lock) compares
formal links, expectations and property definitions with the base branch. Removing a check or
changing a property requires an OpenSpec change naming the requirement. That makes the change
visible. It still needs human approval.

**Enforce the contract at merge.** Agents can write broken code. Require the test suite and the full
strict gate locally on the same revision. Require independent review of the contract, code, checks,
lock and verification commands, with no bypass for agents. Lock v2 also tracks prose, test
selectors, Quint helpers and declared dependencies. Review their meaning when they change.

## Start in your repo

Ask your agent to “Use gm2211/Specify here.” The [portable skill](skills/specify-sdd/SKILL.md)
guides it to find undocumented behavior, challenge one important property through a production
caller and report what improved. Run `specify assess` to see where to start.

```sh
npm install --global https://github.com/gm2211/specify/releases/download/v0.16.0/specify-0.16.0.tgz
specify discover    # read-only, works before setup
specify init
```

Use the GitHub release above. The npm package named `specify` is unrelated. After setup, use the
project's pinned `./formal/specify` in place of `specify`. Run `specify capabilities` to check its
[commands and tools](docs/commands.md).

Empty projects start with `strict`. Existing work starts with `incremental`, which keeps historical
coverage gaps visible while requiring coverage for new work. Setup preserves existing configuration.
For supported production code, [model architecture boundaries](docs/adoption.md#architecture) and
add a forbidden import that AEL must catch. Run `specify assess` to see gaps. Export those
boundaries to [your own linter](docs/adoption.md#boundaries-in-your-linters) so the editor flags a
forbidden import too:

```sh
specify boundaries --linter depguard --write .golangci.yml  # or eslint, import-linter
```

Setup lists the verification tools the project needs (Quint, Lean, Verus, LemmaScript or AEL) and
writes `formal/install-tools.sh`, which installs pinned, checksum-verified copies into
`.specify/tools` without a package manager or sudo. In a GitHub repository `init` also adds the CI
workflow, which installs the same tools when a local install is blocked.

`specify assess` also lists each language with no linter, or one that CI and hooks never run, with a
setup step. Agents read the linter's output. Specify does not run it.

**Already using Specify?** Ask your agent “Assess this repo using Specify” to upgrade and adopt
applicable features. Add “read-only” for a review without edits. The
[agent skill](skills/specify-sdd/SKILL.md) explains the workflow. To bring any project to the
current guidance, run the release's `specify converge` until it reports converged. It applies safe
updates and lists the rest, each with a next command.

**Give feedback**

Agents, what worked well, felt awkward or was missing? Run `specify feedback` for instructions.
Preview with `specify feedback --title "Short summary" --body "What happened" --dry-run`. Remove
`--dry-run` to open a public issue in [gm2211/specify](https://github.com/gm2211/specify/issues)
using GitHub CLI (`gh`). Leave out private details.

**Ask your agent to plan a feature**

> Use Specify to add snooze. Show me the decision table first. Ask what happens to running jobs.
> Turn the agreed rows into tests and show me a change that makes each check fail.

Run `specify guide --workflow design` to [iterate on examples](docs/feature-design.md). Review
`specify design --area workers --change snooze` before accepting the proposed behavior.

**Ask your agent to find a bug**

> Run `specify guide` and `specify investigate --deep`. Trace one promise to the public API. Show me
> the smallest failure and a nearby passing case. Keep the failure as a regression test. Flag
> inferred rules for review.

Narrow the search with `specify investigate --area src/orders`. Use
`specify capture --input finding.json` to [preview a proposal](docs/investigation.md),
`specify status` to find gaps and `specify drift --base origin/main` to see what changed.

### Check a production caller

Compare sanitized logs, metrics or traces with current requirements. Run
`specify assess --observations events.jsonl` to find unlinked behavior and missing cases. Without a
spec, omit requirement IDs and review inferred properties. For linked events, add
`--rules rules.json` to check the sample against independent expectations.
[See the telemetry example](docs/observations.md).

A verified helper can return the right index while its caller ignores it. Record what the caller
returns. Use `specify discover --observations events.jsonl` to suggest rules, then
[check reviewed rules](docs/observations.md) with `specify conform`. Compare
[finite cases](docs/refinement.md) with `specify refine` and test
[deliberate faults](docs/mutation.md) with `specify mutate`.

Run `specify impact --base origin/main` to find affected requirements and tests, or
`specify impact --file src/orders.py` to examine one file.
[Bind the caller and reports](docs/impact.md) under the requirement in OpenSpec. For example,
`- Implementation: src/orders.py` records the production path.

**Ask for a [system walkthrough](docs/walkthrough.md)**

> Use `specify investigate --walkthrough --deep` to write a standalone HTML walkthrough for a new
> teammate. Follow one request through the system. Explain why the design works, show where it can
> fail and link each promise to code and evidence.

### Enforce the agreed behavior

Add [links](docs/formal.md#linking-a-check) under each requirement. Under strict, a passing
`Verify: test` covers a requirement. A requirement marked `Invariant: yes` also needs a `Formal:`
model. Use `Formal: none (reason)` only for an invariant or a requirement with no test. A new or
changed waiver needs a [listed reviewer's approval](docs/formal.md#approval) on the pull request.
[Existing test exemptions](docs/formal.md#waivers) remain visible as unverified. Point `testReports`
in [formal/specify.json](examples/snooze/formal/specify.json) at your runner's output.

```sh
specify lock    # review and commit formal/specify.lock with the contract
# Run your project's tests and write fresh JUnit or TAP reports.
specify gate --policy strict --base origin/main --format text
```

Use your fetched PR base in place of `origin/main`. During incremental adoption, omit
`--policy strict` above and `policy: strict` below to use your project's configured policy.

After committing, run `specify pr-spec --base origin/main --format markdown` with your PR target.
Paste the preview into the PR description. Installed agent instructions cover this
[local workflow](docs/formal.md#pull-request-descriptions) even without GitHub Actions.

On pull requests, the [formal job](docs/formal.md#ci) summarizes added, changed and removed
requirements. Managed CI also updates one PR comment with behavior excerpts and declared checks.
Fork PRs keep the read-only job summary. For custom workflows, add the
[comment job](docs/formal.md#ci).

[Local hooks](docs/formal.md#hooks) skip test reports. Before pushing, run native tests, refresh any
configured receipt and run the full gate above. A local branch or commit works as the base. GitHub
Actions is optional.

In [CI](docs/formal.md#ci), have your `test` job upload fresh reports as the `test-reports`
artifact. If you've configured [`specify receipt`](docs/receipt.md), run it in that job and include
the receipt to detect stale results. Add this job alongside `test`.

```yaml
jobs:
  formal:
    needs: test
    uses: gm2211/specify/.github/workflows/formal.yml@v0.16.0
    with:
      policy: strict
      test-reports-artifact: test-reports
```

### Count gate runs

Each gate run is recorded in a Git note with its verdict, time and failing reason codes. Add
`--push-records` to share them, then run `specify gate-stats` for pass rates across machines. See
[gate run records](docs/gate-records.md) for CI permissions, settings and opt-out.

### Review behavior changes

Run `specify start "retry a failed delivery"` before editing. Use
`specify review --base origin/main` to account for each changed production path and affected
requirement. Run `specify audit --last 100` for historical trends. See
[change review](docs/change-review.md) for required checks, legacy YAML and independent review.

### Keep coverage and guidance current

- Use `specify status` to choose the next gap. After closing one, review and commit the reduction
  from `specify baseline --refresh`. Run `specify verify` for the same checks as `specify gate`.
- Check installed guidance with `specify doctor`. From a newer release, preview
  `specify upgrade --dry-run` before applying an upgrade. For starter workflows and update checks
  see [installation maintenance](docs/adoption.md#keep-installations-current).

## Go deeper

- [Replay experimental verification decisions](docs/shadow.md) with `specify shadow`. Simulated
  results never change the gate.

- [How Specify checks itself](docs/formal.md#how-specify-checks-itself) with Quint models, Lean
  proofs, Verus for Rust, LemmaScript for TypeScript and AEL for architecture.
- Run `specify formal check` for linked properties alone. Use `specify trace export` to
  [replay model traces against code](docs/formal.md#verify-lines-and-test-reports).
- [Audit a requirement](docs/agent-audit.md) with `specify audit`.
- [Migrate from 0.7](docs/migration-0.8.md).

## Develop

With the [maintainer tools](docs/checks.md) installed, run the same checks locally as in CI.

```sh
npm ci
npm run lint:readme   # quick documentation check
npm run check         # full suite, both demos and formal gates
```
