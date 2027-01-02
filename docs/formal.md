# Formal checks and the gate

Specify reads `Formal:` and `Verify:` lines under OpenSpec requirements. Projects in any language
can use models, theorems and test reports. For example, a Python project can run
`pytest --junitxml=reports/junit.xml`, link a Quint model and name the relevant test with
`Verify: test`. It needs only Quint and its backend to check that model. Under `strict`, a
requirement with a passing `Verify: test` is covered without a model. Only a requirement marked
`Invariant: yes` must also have a `Formal:` link.

## Linking a check

```markdown
### Requirement: Resumed worker works again

A worker an operator resumed SHALL work again once any snooze on it lapses.

- Formal: quint formal/snooze.qnt eventuallyWorking temporal main=snoozeResume
- Formal: quint formal/snooze.qnt eventuallyWorking temporal main=snoozeBefore expect=fails

#### Scenario: Resume after snooze

- **WHEN** an operator resumes a snoozed worker
- **THEN** it works again once the snooze lapses
```

Grammar, one check per line, whitespace separated (paths cannot contain spaces):

```text
Formal: quint <file> <property> [invariant|temporal] [expect=holds|fails]
              [backend=tlc|apalache] [mode=verify|simulate] [main=<module>]
              [max-steps=N] [samples=N] [seed=N]
Formal: lean  <file> <Namespace.theorem> [challenge=<approved.lean> [witness=<Namespace.theorem>]]
Formal: verus <project-relative-library.rs> [mutation=<recipe.json>]
Formal: lemmascript <standalone.ts>
Formal: ael .ael
```

Write each link as its own list item (`- Formal: …`). Plain consecutive lines are one Markdown
paragraph, and formatters such as Prettier join them; Specify reports joined links as invalid rather
than guessing. Bold (`**Formal:** …`) and backtick-wrapped links also work. Lines inside fenced code
blocks are ignored. A line outside a requirement, or one with an unknown or inapplicable option, is
reported as an invalid check and fails the run.

| Option                   | Default         | Meaning                                                                                      |
| ------------------------ | --------------- | -------------------------------------------------------------------------------------------- |
| `invariant` / `temporal` | `invariant`     | Quint `--invariant` or `--temporal`                                                          |
| `expect`                 | `holds`         | `fails` marks a "before" model or mutation that must produce a counterexample                |
| `backend`                | `tlc`           | `tlc` explores every reachable state; `apalache` is bounded by `max-steps`                   |
| `max-steps`              | `10` (Apalache) | Not allowed with TLC                                                                         |
| `mode=simulate`          |                 | Random traces with Quint's own runner; needs `max-steps`, `samples`, `seed`; invariants only |
| `main`                   | file name       | Quint module to check, for files with several modules                                        |

Only Quint accepts explicit `expect=fails`. A Verus mutation implies a required failure. Both
commands support `--tool` with one of the five names above and an executable override such as
`--verus-bin`, `--ael-bin` or `--lemmascript-bin`. Challenge links use `--lake-bin`.

### Approved Lean claims

```text
- Formal: lean formal/Verdict.lean Verdict.valid_iff challenge=formal/Approved.lean witness=Verdict.exists_valid
```

Review the challenge independently. Lake Comparator compares the named theorem and the definitions
it uses against that challenge. The optional witness is another theorem in both files. Reviewers
must check that its statement establishes the intended premise can hold. In Specify it proves the
existence of a valid list. A proof rewrite can pass while replacing a predicate with `False` fails
even if the theorem text stays identical.

Use two distinct, standalone Lean files that need only the toolchain. Specify copies them into a
temporary Lake project with the caller’s `lean-toolchain` pin when present, fixes the standard axiom
list and requires Comparator acceptance. The default requires Linux with bubblewrap and working user
namespaces. Only for trusted local files on a host without sandbox support, run
`SPECIFY_TRUSTED_LOCAL_LEAN=1 ./specify gate`. This executes Lean code without sandboxing and the
report flags it. The override is ignored when `CI` is set. Ordinary Lean checks still use `lean` and
can use project imports.

### Mutation controls

```text
- Formal: verus src/formal/verdict.rs mutation=formal/empty-run.json
```

The recipe `{"from":"total != 0 && total == passed","to":"total == passed"}` removes the nonempty
guard. Verus must accept the original standalone snapshot and report failed verification conditions
on the temporary mutant. Stale, ambiguous or identical replacements, tool failures and compiler
errors cannot pass. Review the edit to ensure it targets the intended behavior.

### TypeScript contracts

Install LemmaScript 0.6.20 (`lsc`) and Dafny 4.11.0 (`dafny`). Link a standalone module in the
supported TypeScript subset. Specify checks a fresh copy with strict annotations, requires a
postcondition and rejects reported externs and axioms. It requires positive Dafny verification with
no errors. Run the project’s own TypeScript build to reject invalid source. Use top-level functions.
The adapter rejects selective `//@ verify` and class declarations because either can silently omit
contracts from the translated program. Use `lsc` directly for those workflows. This covers the
translated contracts. Test callers and the surrounding application separately. See `tests/cli.rs`
for a live LemmaScript regression with a failing control.

### Advisory review

Use [`specify audit`](agent-audit.md) to prepare evidence and review instructions locally. Agent
interpretations, prepared mappings and preflight checks cannot open the gate.

### What the tools establish

- **Verus** checks a standalone Rust library file with
  `--crate-type=lib --no-cheating --output-json`. Specify requires a successful whole-crate run with
  positive verified count and zero errors. Evidence covers the contracts Verus actually checked in
  that configuration. Ordinary Rust outside verification, external dependencies, compiler behavior,
  and calls from other languages remain outside that result. Keep the crate in one file so the lock
  covers its source. Out-of-line modules (`mod rules;`), file inclusion macros and explicit trust
  exclusions fail the source check. The check recognizes Rust strings and comments but cannot audit
  arbitrary macro expansion. This adapter does not build Cargo workspaces.
- **AEL** checks the declared project architecture in `.ael/` using a strict, noninteractive
  working-tree check. It requires a nonempty model and completed source checks. The
  `--allow-spec-edit` flag permits checking pending rules. Specify checks drift against the base, so
  review rule changes in the PR. AEL sees only bound, supported source structures. The
  [project gate](adoption.md#architecture) requires ownership and a forbidden-import control even
  without an explicit AEL link. A single tool filter still runs project architecture checks.
- **Quint and Lean** check the linked model or theorem. Keep examples and test evidence alongside
  the proofs. Human review establishes whether each contract captures the intended requirement. JSON
  scope remains `formal-models-only` for model-only runs. Runs including Rust, TypeScript or
  architecture checks use `linked-checks-only` and distinguish `rust-verification`, `mutation`,
  `typescript-verification` and `architecture` evidence. Runs with test links alone use
  `test-reports-only`.

### How Specify checks itself

`src/formal/verdict.rs` supplies the production expectation matcher and formal run verdict. Verus
checks their contracts and Lean proves the counting rule for arbitrary finite lists in
`formal/Verdict.lean`. Quint checks the bounded verdict model and tests replay traces through the
same native Rust functions as the CLI. Verus also checks the policy decisions in
`src/formal/policy.rs`. AEL checks module dependencies. Status encoding, counting and propagation
through the caller have separate integration and mutation tests.

From source, use Rust 1.99.1 or newer and run `cargo build --locked`. Packaged Linux and macOS
binaries run without a compiler. Node remains necessary for repository checks and tools such as
OpenSpec and Quint.

The separate [Quint Connect replay](../verification/quint-connect/README.md) samples 256 seeded
traces against the native Rust source and checks that a caller discarding the verdict is detected.
CI feeds the TAP result to the gate alongside JUnit. Replay is sample evidence.

The [shared checks](../scripts/check-core.sh) also record the packaged CLI's exit statuses with a
simulated verifier, compare production verdicts with a finite table and challenge callers with
deliberate faults. The gate checks these reports under their requirements and validates a
[receipt](receipt.md) against the current checkout. The real verifiers run separately.

## Why `expect=fails`

A property that can never fail passes every check. For each Quint property that must hold, keep a
"before" model (the design with the bug) or a deliberate mutation, and link it with `expect=fails`.
If someone later weakens the property, the before model stops failing and `formal check` fails.

## Running

```bash
specify gate                              # the full verdict; see "The gate" below
specify formal check                      # only the checks: JSON when piped, a table on a terminal
specify formal check --format text        # requirement → result table
specify formal check --tool quint         # only Quint links
specify formal check --change add-cap     # include an OpenSpec change's delta specs
specify formal check --root path/to/repo --timeout-ms 300000 \
  --quint-bin quint --lean-bin /path/to/lean
```

`formal check` exits 0 only when at least one check ran and every check matched its expectation.
Requirements without a `Formal:` line are listed so missing coverage stays visible. When a property
expected to hold fails, the report prints the counterexample states.

## The gate

`specify gate` is the command agents, hooks and CI run. It runs every link in the main specs and in
each active OpenSpec change. The policy in `formal/specify.json` controls enforcement.

```json
{ "policy": "strict", "testReports": ["reports/junit.xml"] }
```

| Rule           | Fails when                                                                                   |
| -------------- | -------------------------------------------------------------------------------------------- |
| Coverage       | A requirement has no `Verify: test`, `Formal:` link or waiver, an invariant has no model or  |
|                | waiver, or a requirement has both a waiver and links                                         |
| Waivers        | A waiver is new or changed and no listed reviewer approved it                                |
| Before models  | A Quint property with `expect=holds` has no `expect=fails` link in the same requirement      |
| Test evidence  | A requirement lacks a selector or approved exemption, or its test is missing, skipped or red |
| Bound evidence | A declared path is missing, a linked evidence check fails or the configured receipt is stale |
| Drift lock     | `formal/specify.lock` is missing or stale, or a link was weakened without a change proposal  |

Under `strict` each rule fails the gate. Under `warn` (the default without a config file) these
rules produce warnings. Failed formal checks and malformed links block all policies. Under
`incremental` only unchanged coverage gaps recorded in the baseline get a warning. Missing or
failing linked tests still block the full gate.

`specify init` preserves existing settings. For first-time setup it selects `strict` in an empty
project and `incremental` for existing work, an existing `openspec/` directory or an incomplete
scan. With a baseline, new or changed source files need an `Implementation:` link under any policy.
See [incremental adoption](adoption.md) for review and retirement rules.

```bash
specify gate --format text                 # traceability table, then every reason it is closed
specify gate --changed                     # skip unchanged Quint and Lean links
specify gate --base origin/main            # compare the lock with another ref (default HEAD)
specify gate --skip-verify                 # leave test results out (before the tests have run)
specify gate --test-report a.xml,b.tap     # instead of testReports in the config
specify gate --policy warn
specify gate --no-cache                    # re-run every check, ignoring cached passes
specify gate --jobs 1                      # one check at a time (default: one per core, at most 8)
```

### Waivers

Since 0.16.0 a passing `Verify: test` covers a requirement under `strict`. It needs no `Formal:`
link and no waiver:

```markdown
- Verify: test rejects duplicate delivery
```

Mark a requirement that states a property which must always hold, such as "a job never runs twice",
as an invariant. An invariant needs a `Formal:` link, or a reviewed waiver while the model is
missing. A passing test alone does not cover it:

```markdown
- Invariant: yes
- Formal: quint formal/jobs.qnt runsOnce main=Jobs
- Formal: quint formal/jobs.qnt runsOnce main=JobsBefore expect=fails
- Verify: test runs each job once
```

The line is `Invariant: yes` (or `no`) on its own list item under the requirement. Removing it is a
weakening and needs a change proposal, like removing a link.

A waiver, `Formal: none (reason)`, is for an invariant without a model or a requirement without a
test. A waiver beside a `Verify: test` on a requirement that is not an invariant is redundant: the
gate warns with the count, its JSON lists them under `redundantWaivers`, and `specify converge`
lists them as the `redundant-waivers` advisory. Delete those lines and run `specify lock`. Deleting
a waiver needs no approval.

Since 0.13.6, strict mode requires a passing named test even when modeling is waived. To migrate,
run `specify status`, link real JUnit or TAP cases, add missing tests, and include the matching
OpenSpec delta before refreshing the lock. Incremental projects can retire existing baseline
findings over time. Do not expand the baseline to silence new findings.

#### Approval

A change cannot excuse a requirement from modeling on its own. Adding a `Formal: none` waiver,
replacing a requirement's formal link with one, or changing a waiver's reason closes the gate until
a reviewer approves it. A waiver the target branch already carries is approved. List the reviewers
in the configuration:

```json
{ "waivers": { "approvers": ["your-github-login"] } }
```

The list is read from the target branch, so merge it before the first change that needs it. With no
list there, a new waiver cannot pass.

In the reusable workflow, an approver approves the pull request and then re-runs all jobs. The
approval covers the waivers in the commit it was given on: editing a reason afterwards needs a new
one, and a dismissed review or a later change request withdraws it. A private repository grants
`pull-requests: read` to the job that calls `formal.yml`.

GitHub does not let authors approve their own pull request. When agents open pull requests under the
approver's account, open them under a separate account or a bot, or have the approver merge the
waiver past the failed check, after which the target carries it.

Outside a pull request the gate reports a new waiver as needing approval. It fails under `strict`
and `incremental` and warns under `warn`. Git hooks only warn, so that the branch can be pushed and
reviewed. With `--base HEAD`, the default, a committed waiver already counts as present. The pull
request comment lists every waiver with its reason, marks new and changed ones and shows their
approval. `specify converge` lists unapproved waivers as an advisory.

A previously reviewed `Verify: none (reason)` on a waived requirement is **unverified**. It cannot
accompany tests or model links. Strict and incremental gates reject new exemptions, including active
changes. The target's v2 lock must already contain the same exemption, modeling waiver, intent and
reviewed inputs. A proposal and a regenerated local lock cannot authorize it.

Run CI with a protected target revision as `--base` and enforce the gate independently of the
author. The local default `HEAD` checks working changes only. Git history alone does not identify a
human reviewer. If no trusted exemption exists, supply test evidence.

### Verify lines and test reports

```markdown
- Verify: test lease/Lease is exclusive
```

The link passes when a test case whose name contains that text passed, and none with that text
failed, in the JUnit XML or TAP files listed in `testReports`. The name is a substring match, so use
one that only the intended test carries: if that test is deleted, another whose name contains the
same text still satisfies the link. Put the requirement id in the test name. Specify never runs your
tests: have the test run write a report first (for Node's runner,
`node --test --test-reporter=junit --test-reporter-destination=reports/junit.xml`; the directory
must exist).

A report from a run that did not finish fails every `Verify:` link as `incomplete-report`: an empty
or unreadable file, a TAP `Bail out!`, a plan that does not match its results, a `TAP version`
stream without its plan, or unterminated JUnit XML. Write each run's report to a fresh file.

A conformance test should replay what the model does. `specify trace export` samples traces from
every Quint model that a requirement expects to hold and writes them as
[ITF](https://apalache-mc.org/docs/adr/015adr-trace.html) JSON under `formal/traces/<module>/`. The
seed is fixed and timestamps are removed, so the files are reproducible; commit them, and keep them
out of formatters. The test reads each state and asserts the implementation agrees. See
`src/tests.rs` in this repository for three examples.

```bash
specify trace export --traces 10 --max-steps 20 --seed 1
```

### Evidence from production callers

Use [`Implementation:` and `Test-source:` bindings](impact.md) to record the actual production path
and the test that exercises it. Add an `Evidence:` line for a native report and a reviewed plan. For
instance, Specify tests whether its CLI propagates the verified verdict to its exit code.

```markdown
- Evidence: conform formal/exit-rules.json reports/exit.jsonl
```

Your test job captures [observations](observations.md), [finite cases](refinement.md) or
[mutations](mutation.md) in any application language. The gate checks those recorded executions
against reviewed expectations. If you configure a [receipt](receipt.md), create it in the same job
after the reports and transfer all of them together. The receipt can detect changes after capture.
It cannot establish that the test exercised the right implementation.

### Caching and concurrency

Verus, LemmaScript, Lean Comparator and AEL run uncached even with `--changed`. A passing Quint or
ordinary Lean result is stored under `.specify/cache/gate` (the directory ignores itself) and is not
run again while the check, every `.qnt` and `.lean` file under the root (plus the Lean project
files) and the tool's `--version` output stay the same. Failing, erroring and timed-out checks are
never cached, so they always run again. The rest run concurrently, one per core and at most eight,
reported in link order; `--jobs <n>` sets the number and `--jobs 1` runs them one at a time. Each
Quint run gets its own Apalache server endpoint, and the first run that needs Apalache or the Quint
evaluator downloads it while the other runs that need it wait, so concurrent and serial runs reach
the same verdicts. `--no-cache` ignores the cache; a tool whose `--version` fails is never cached.

### The drift lock

`specify lock` writes `formal/specify.lock`: for each requirement its waiver, or each link with its
expectation and a hash of the property's text (for a Quint `val`, `def` or `temporal`, the whole
definition up to the next declaration, blank lines included). Verus and LemmaScript cover the entire
linked file and any mutation recipe. Lean covers the entire file, including local definitions and
proof edits, or the entire approved challenge for Comparator. Imported dependencies are outside that
hash. When upgrading from 0.10, review existing Lean files, name affected requirements in an
OpenSpec delta, then regenerate the lock. For AEL it covers files under `.ael/` except generated
`.gen/` and the root `.gitignore`. Commit the lock. The gate fails when the lock does not match the
specs, and compares the specs with the lock at the base ref. Each of these is a weakening:

- a requirement or link that had a check is removed (`requirement-removed`, `link-removed`),
- links are replaced by a waiver (`waived`),
- `expect` changes (`expect-flipped`),
- the property's text changes (`definition-changed`; an edit cannot be told apart from a weakening),
- a `Verify:` selector or test report path is removed or changed (`tests-changed`).

[Lock v2](impact.md) also tracks changes to intent, tests, reviewed plans, bindings, declared
dependencies, whole Quint files and exploration parameters. Review and regenerate v1 locks once.

A Quint link covers its file and every file that one reaches through `import ... from "path"`, so
helpers, initialization and transitions are included. Files outside the project root are recorded as
`missing` and their edits go unnoticed; vendor them inside the project. A model that gains these
entries on upgrade reports `model-changed` once, so name its requirements in an OpenSpec delta.

To upgrade a version 1 lock, review the models, bounds, tests and intent by hand, run `specify lock`
and merge it. Until the base has a version 2 lock, the gate warns that it cannot compare them.

A weakening requires an active or archived OpenSpec delta that names the requirement and changes in
the same diff. Locally the default base is `HEAD`. Use `--base origin/main` to include committed
changes. For pull requests the reusable workflow compares the proposed merge against its first
parent, the base revision used for that merge.

### Hooks

`specify init` can install two hooks. Both run `gate --changed --skip-verify`.

- When Claude Code is selected, `init` adds a Stop hook to `.claude/settings.json` (`--hook stop`).
  A closed gate exits 2 so the agent receives the report and can keep working. The hook blocks only
  once per attempt to finish. Run the full gate separately before pushing.
- `init` adds `.git/hooks/pre-push` (`--hook pre-push`) only in a local `.git` directory without a
  custom pre-push hook or `core.hooksPath`. Otherwise add the command to your own hook.

In hook mode a missing tool only produces a warning. For local enforcement, put the following
sequence in your project’s check command. Stop on any failure. Run it against the outgoing revision
before pushing, even when no CI is configured.

1. Run native tests and write fresh reports to the configured paths.
2. Regenerate any configured evidence and [receipt](receipt.md).
3. Run `./formal/specify gate --base <ref> --no-cache` with a local target branch or commit. Keep
   the project policy and omit hook mode, change filters and report skips.

With `--change <name>`, requirements that the change adds or modifies replace the main spec's links,
and requirements it removes disappear from the report. Use it to check a proposal before
`openspec archive`.

For a Lean project with imports, run through Lake so the caller's compiled dependencies are found:

```bash
lake env specify formal check --tool lean
```

Each run of the gate is also [recorded in a Git note](gate-records.md), which `specify gate-stats`
counts. `--push-records` shares the records through `origin`.

## Pull request descriptions

`specify init` and `specify upgrade` install PR guidance in the managed instructions and selected
agent skills. It works without GitHub Actions. After committing, use the fetched PR target to
generate a description or refresh one you already have.

```bash
specify pr-spec --base origin/main --format markdown
specify pr-spec --base origin/main --body current.md --format markdown > updated.md
```

The command compares the target's merge base with committed HEAD. It ignores working tree changes.
For updates, save the latest description as `current.md`. Review `updated.md` before using it as the
PR body. The command appends a marked section or replaces the existing one, preserving other text.
Duplicate or incomplete markers cause an error. Use separate files for input and output. The command
makes no network requests and never publishes the result.

## CI

```yaml
jobs:
  formal:
    uses: gm2211/specify/.github/workflows/formal.yml@v0.16.3
    with: # all optional
      root: .
      tools: auto
      policy: '' # strict, incremental or warn (empty uses formal/specify.json)
      test-reports-artifact: '' # artifact holding the reports that Verify lines read
      test-reports-path: reports # where it is extracted, under the root
      specify-ref: v0.16.3 # keep equal to the tag above
      cache: true # reuse passing checks between runs (actions/cache); false re-runs everything
```

On pull requests, the job summary starts with a count chart and up to six requirement previews.
Compare the proposed merge to its first parent under the selected root. New requirements show
behavior, edits show before and after excerpts or changed declarations, and removals show the old
rule. Active proposals are labeled separately. Archived copies are ignored. Code examples come from
backticks in the spec. A declared check does not establish that it passed.

Managed CI includes the comment job after an upgrade. For custom workflows, pin both workflows and
the CLI to the same release. The job that runs the gate keeps `permissions: contents: read` and
uploads the table as the `specify-gate-table` artifact. Grant `contents: write` on the calling job
to also [push gate run records](gate-records.md#ci). To also post it as one pull request comment
(edited on every run), add a second job that calls `gate-comment.yml`; that workflow declares
`pull-requests: write` itself, so the caller grants it to that job only and the gate job stays
read-only:

```yaml
jobs:
  formal:
    uses: gm2211/specify/.github/workflows/formal.yml@v0.16.3
  comment:
    needs: formal
    if: always() && github.event_name == 'pull_request'
    permissions: { pull-requests: write }
    uses: gm2211/specify/.github/workflows/gate-comment.yml@v0.16.3
```

Fork pull requests skip posting. The comment links to the run and folds gate results below the
preview. Tables over 30,000 bytes stay in the run. Missing write permission leaves the job summary
available and does not change the gate outcome.

The workflow installs Specify from GitHub. Default `tools: auto` uses the same OpenSpec parser as
the gate to install only tools linked in the main specs and active changes. A single explicit tool
also filters the gate. A comma-separated list installs those tools and checks all links. For Lean
projects with a `lakefile`, it builds the project and runs under `lake env`. The workflow runs
`specify gate`, with the pull request's base branch as `--base`, and writes the table and failures
to the log and the job summary. To change a tool version, override the version and its checksum
inputs together.

For `Verify:` lines, upload the test report from your test job and name the artifact:

```yaml
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: npm ci && npm test # writes reports/junit.xml
      - uses: actions/upload-artifact@v4
        with: { name: test-reports, path: reports/junit.xml }
  gate:
    needs: test
    uses: gm2211/specify/.github/workflows/formal.yml@v0.16.3
    with: { test-reports-artifact: test-reports }
```

## Tools

Install the tools yourself; Specify does not download them. TLC and Apalache need Java 17 or newer.
Quint may download Apalache or TLC jars on first use. Both backends use Apalache, including
compilation to TLA+ for TLC. Specify requests a fresh local server port for each verification.
Apalache may bind a temporary server; run checks only on trusted models and in an environment whose
network exposure is acceptable.

Lean checks compile the named file and inspect the theorem's transitive axioms. `propext`,
`Classical.choice` and `Quot.sound` are accepted; `sorry` and custom axioms fail.

Validated with Quint 0.33.1 (Apalache 0.62.4; TLC and Apalache backends), Lean 4.35.0, Verus
0.2026.11.02.8bf68ee and AEL 0.3.0. Unrecognized tool output is reported as an error, never as a
pass.

## Example

[`examples/counter`](../examples/counter) has an OpenSpec spec with invariant, temporal, bounded,
simulated and Lean links, including before models that must fail:

```bash
specify formal check --root examples/counter --tool quint --format text
```
