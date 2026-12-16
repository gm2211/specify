# Specify

**Review what the software should do. Make the code demonstrate it on every pull request.**

Specify links plain-English [OpenSpec](https://github.com/Fission-AI/OpenSpec) requirements to
formal checks and tests in any language. Your test runner exercises the code. `specify gate` reads
its JUnit or TAP report, runs the linked checks and reports the result for each requirement.

## Can a snoozed worker start a job?

> On each tick, start exactly one job if the worker is awake and a job is queued. Otherwise start
> none.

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

**The code breaks the last row.** Both models are unchanged. Only the test catches the extra start.

![Strict gate closed. Snoozed with a ready job expected zero starts and got one.](docs/images/snooze-closed.png)

Restore the guard and all four cases pass. Here are the links under `Start a job`.

```markdown
- Formal: quint formal/Worker.qnt startRule main=Worker
- Formal: quint formal/Worker.qnt startRule main=Before expect=fails
- Verify: test worker/Start a job
```

Why is `fails` green? The [old model](examples/snooze/formal/Worker.qnt) must produce a
counterexample. If the rule lets that bug through, the gate closes too.

![Strict gate open. The rule holds on Worker, fails on Before and the implementation test passes.](docs/images/snooze-open.png)

### Run both versions

From a clone with Node 22.13+ and Java 21, run the [demo](examples/snooze/demo.mjs). It formats the
gate's JSON and the test diagnostic shown above. The bug runs in a temporary copy.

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
strict gate in CI on the same revision. Require independent review of the contract, code, checks,
lock and CI, with no bypass for agents. Review prose, test selectors and helper code especially
closely. Those can change without touching the lock.

## Start in your repo

```sh
npm install --global https://github.com/gm2211/specify/releases/download/v0.11.3/specify-0.11.3.tgz
specify init
```

Use the GitHub release above. The npm package named `specify` is unrelated. New projects start with
`strict`. Projects with an existing `openspec/` start with `warn` so you can adopt one requirement
at a time.

**Ask your agent to plan a feature**

> Use Specify to add snooze. Show me the decision table first. Ask what happens to running jobs.
> Turn the agreed rows into tests and show me a change that makes each check fail.

**Ask your agent to find a bug**

> Use Specify to find a violation of an existing requirement. Reproduce it through the public API.
> Show me the smallest failing example, then keep it as a regression test. Flag any behavior you
> inferred for my review.

Add [links](docs/formal.md#linking-a-check) under each requirement. Strict mode requires a formal
check and a named test, or an explicit `Formal: none (reason)` waiver. Point `testReports` in
[formal/specify.json](examples/snooze/formal/specify.json) at your runner's output.

```sh
specify lock    # review and commit formal/specify.lock with the contract
# Run your project's tests and write fresh JUnit or TAP reports.
specify gate --policy strict --base origin/main --format text
```

Use your fetched PR base in place of `origin/main`. [Local hooks](docs/formal.md#hooks) skip test
reports. In [CI](docs/formal.md#ci), have your `test` job upload fresh reports as the `test-reports`
artifact, then add this job alongside it.

```yaml
jobs:
  formal:
    needs: test
    uses: gm2211/specify/.github/workflows/formal.yml@v0.11.3
    with:
      policy: strict
      test-reports-artifact: test-reports
```

## Go deeper

- [How Specify checks itself](docs/formal.md#how-specify-checks-itself) with Quint models, Lean
  proofs, Verus for Rust, LemmaScript for TypeScript and AEL for architecture.
- [Replay model traces against code](docs/formal.md#verify-lines-and-test-reports) or
  [audit a requirement with an agent](docs/agent-audit.md).
- [Migrate from 0.7](docs/migration-0.8.md).

## Develop

```bash
npm ci && npm run quality
mkdir -p reports
npm test -- --test-reporter=junit --test-reporter-destination=reports/junit.xml
rustup run 1.99.1 bash scripts/test-quint-connect.sh reports/quint-connect.tap
./specify gate --format text --no-cache   # quint, lake, verus, lsc, dafny and ael on PATH
```

Lean Comparator uses Linux bubblewrap by default. See
[trusted local verification](docs/formal.md#approved-lean-claims) before running on macOS.
