<!-- Generated from CLI guidance. Run node scripts/commands.mjs --write to refresh. -->

# Specify command reference

## Start using Specify in any repository

1. Prefer the project’s pinned launcher. Substitute it for `specify` in the examples. Run
   `specify capabilities --format json` to check the installed interface.
2. Run `specify assess` before setup and after upgrades. Investigate one high-impact gap in
   specification coverage, correctness or production behavior. Inspect authorized logs, metrics,
   traces and incidents. Use `specify assess --observations events.jsonl` with sanitized exports.
   Add `--rules rules.json` for linked events with independent rules. Report intended, inferred,
   observed and verified behavior separately and show what improved or remains unknown.
3. Check the Linters line of `specify assess`. Every production language needs a linter that CI and
   a hook run. For each language listed as missing or configured, set one up with the suggested step
   and read its output before finishing. Specify does not run linters or read their output.
4. Start read-only with `specify discover`. Map the whole project, then choose one behavior to
   improve. Run `specify guide discover` to compare existing evidence and identify gaps.
5. To bring a project to the current guidance, run the release's `specify converge` and repeat until
   it reports converged. It applies upgrades and configuration defaults itself and lists each
   remaining step with an id and a next command. Work through `remaining` first, then review
   `advisory`.
6. If setup is missing, review the proposed scope before `specify init`. Keep existing test, proof
   and CI workflows. For an initialized project, check `specify doctor`.
7. Use `specify guide implement` before changing behavior, `specify guide verify` before merging and
   `specify guide improve` to reduce coverage gaps over time.
8. For guidance based on this checkout, use a project workflow such as
   `specify guide --workflow design`. Choose a topic or a workflow in each invocation.
9. Report the intended behavior, production path, checks actually run, assumptions and missing
   evidence. Include the next highest-risk gap.
10. Agents, did something in Specify work especially well, feel awkward or seem missing? Run
    `specify feedback` to see how to share a public issue with gm2211/specify. Leave out private
    details.

Related commands include `specify assess`, `specify discover`, `specify doctor`, `specify guide`,
`specify capabilities`, `specify feedback`, `specify converge`.

## Find valuable properties without assuming existing behavior is correct

1. Run `specify assess` to inspect project architecture. Bind supported production code, declare
   forbidden dependencies and prove an injected forbidden import is caught. Strict and incremental
   gates require AEL independently of requirement links.
2. Run `specify discover` before writing files. Inspect repository instructions and map each
   subsystem to its entry points, languages, specs, tests, CI jobs, reports and proofs. Check scan
   omissions manually.
3. Run `specify assess` before setup and after upgrades. Investigate one high-impact gap in
   specification coverage, correctness or production behavior. Inspect authorized logs, metrics,
   traces and incidents. Use `specify assess --observations events.jsonl` with sanitized exports.
   Add `--rules rules.json` for linked events with independent rules. Report intended, inferred,
   observed and verified behavior separately and show what improved or remains unknown.
4. For an offline HTML walkthrough use `specify investigate --walkthrough --deep`. Trace one user
   action, cite sources and separate declared checks from results.
5. Use `specify investigate` for suggested counterexamples and evidence gaps. For a focused review,
   try `specify investigate --area src` or `specify investigate --changed` in Git. If discovery is
   partial, narrow the area or use `specify discover --deep`.
6. With sanitized JSON Lines observations from the production caller, run
   `specify discover --observations events.jsonl` separately. Review support counts, missing cases
   and trace continuity. A repeated bug can look like an invariant. Check each candidate against
   independent intent and unseen cases.
7. For an empty project, start from a user goal and one observable success and failure scenario. For
   untested code, characterize a high-risk path before refactoring it.
8. For tested code, reuse native tests and reports. For partially verified systems, inspect proof
   assumptions, model boundaries and production callers. In mixed repositories, choose the approach
   independently per subsystem.
9. Trace each candidate to sources. Keep intended requirements and decisions separate from observed
   behavior, inferred invariants, contradictions and unknowns. Look at bug fixes, rejected inputs,
   assertions, schemas, retries and state changes.
10. Prioritize severity, frequency of change and missing evidence. Try to falsify a candidate with a
    boundary case and an independent oracle. For example, a duplicate delivery test suggests
    idempotence. Check whether the guarantee survives a process restart and whether the requirement
    actually promises that.
11. Record the evidence location, affected code, proposed statement and uncertainty. Show the
    current result, intended result and any hypothetical failing result separately. Test equality
    and neighboring inputs at boundaries. Resolve conflicting intent with an authoritative decision
    before promoting a hypothesis into an OpenSpec requirement.
12. Report a repository-wide map and a short ranked backlog. Adopt one requirement with its evidence
    first. Keep unrelated gaps visible.

Related commands include `specify assess`, `specify discover`, `specify investigate`,
`specify status`, `specify init`, `specify audit`.

## Change the requirement and its production implementation together

1. Run specify start "task description" to find candidate requirements and callers.
2. Run `specify impact` and trace the affected path from public entry point through the decision to
   its observable effects. Check callers, alternative implementations and data conversions.
3. For new behavior, write a testable OpenSpec requirement and scenarios first. For changed intent,
   open a change proposal naming the affected requirement. Include edge cases, exclusions and
   expected failures. Validate the specs with OpenSpec.
4. Inspect current requirements with `specify design --area queue --details`. Use
   `specify guide --workflow design` to iterate on Markdown drafts, review the behavior diff and
   record the decision for the exact proposed revision.
5. When a requirement states a structural property, such as which modules may call the database,
   which functions may read the clock or which code may panic, also encode it as an AST-based lint
   rule. Run `specify assess` for the mechanism per language under Project rules. Prefer the
   linter's own configuration, such as Clippy `disallowed-methods` or ESLint `no-restricted-syntax`,
   then a custom rule (Dylint, a go/analysis analyzer, an ESLint plugin) or ast-grep and Semgrep.
   Name the requirement in the rule message, add a failing and a passing fixture and run the rule
   with the linter in CI and a hook. Keep the requirement's tests: Specify does not read lint
   results. Record the rule file, or `none` with a reason when a linter is not a good fit, as
   `staticRule` on each new or changed row of formal/review.json. Generate import boundaries from
   `.ael` with `specify boundaries`.
6. Map the requirement to the real path with `- Implementation: src/queue.py`. Record related files
   under Test-source, Caller, Dependency and Decision as applicable. Inspect how the checked
   decision reaches users.
7. Add a native regression that fails on the old path. Use a stable report name and add
   `- Verify: test rejects duplicate delivery` under the requirement. Run the project’s own test
   command.
8. For a newly discovered rule, save the output of `specify guide --format json --fields template`
   as `finding.json`. Replace the example with the original revision, reproduction, control case and
   expected and observed results. Preview `specify capture --input finding.json`. Review the draft
   before running `specify capture --input finding.json --write` to create an OpenSpec proposal. For
   existing requirements, use a MODIFIED delta and preserve prior evidence.
9. A passing `Verify: test` covers the requirement under strict. Choose a Formal link from
   `specify guide verify` when it adds confidence. Mark a requirement `- Invariant: yes` when it
   states a property that must always hold; an invariant needs a Formal link, and a test alone does
   not cover it. Use `- Formal: none (reason)` only for an invariant you cannot model yet or a
   requirement with no test, and delete waivers that `specify converge` lists as redundant. Keep
   each link on its own list item. Use project-relative paths.
10. Prefer contracts on the actual implementation. For a model, document the state and action
    mapping and replay traces through the production API. Test propagation of the result through
    callers, including a deliberately wrong return value.
11. Implement the smallest change, rerun the regression and inspect the final diff for untracked
    behavior changes. Update the lock after reviewing link and property changes.
12. Reconcile each production change with specify review --base origin/main before the full gate.
    Use audit --last 100 for historical trends.

Related commands include `specify design`, `specify impact`, `specify capture`,
`specify formal check`, `specify trace export`, `specify lock`, `specify start`, `specify review`.

## Check the evidence behind each requirement

1. Use the project’s native runner in any language. Write fresh JUnit XML or TAP reports for this
   revision and configure testReports in `formal/specify.json`. Specify reads these reports and does
   not run application tests.
2. Check the exact test names and assertions. A matching name alone cannot show that the production
   path ran. Exercise both a success and a counterexample.
3. Under strict, a requirement is covered by a passing `Verify: test`, a Formal link or, for a
   requirement with no test, a reviewed `Formal: none (reason)` waiver. A requirement marked
   `- Invariant: yes` also needs a Formal link or a reviewed waiver. The gate and `specify converge`
   list waivers that a test already makes redundant; delete them and run `specify lock`.
4. Choose evidence that could falsify the claim. Compare recorded executions against independent
   rules with `specify conform --observations events.jsonl --rules rules.json`. For a finite
   decision, run `specify refine` against reviewed cases. For integration faults, run
   `specify mutate` against native observations from the original and changed caller.
5. Link native evidence under the corresponding requirement. Use one list item per check, such as
   `- Evidence: conform rules.json events.jsonl`,
   `- Evidence: refine formal/refinement.json reports/refinement.json` or
   `- Evidence: mutate formal/mutations.json reports/mutations.json`. Keep Formal and Verify links
   for their own checks.
6. Review the English requirement against the checked statement, inputs, assumptions and observable
   output. Try a mutation that should violate it. Every positive Quint property needs a matching
   `expect=fails` control on the same property.
7. For changed Quint models run `specify trace export` and replay the traces in native tests. After
   reviewing changes to intent, selectors, links, properties, dependencies or report paths, run
   `specify lock` and commit the lock. Compare drift with the intended Git base.
8. When a receipt path is configured, save the JSON output of `specify receipt` at that path in the
   native test job after all reports are complete. Transfer the receipt with those reports. Rerun
   the jobs if inputs change.
9. Run `specify verify` without filtering for the final verdict. Resolve missing tools, missing
   reports, unexpected outcomes and drift. Never weaken a property, flip expectations or remove
   links just to pass.
10. After committing, run `specify pr-spec --base origin/main --format markdown` with the actual PR
    target. Include the output in the PR description. Refresh with `--body current.md` after pushes,
    preserving other text.
11. Separate proof outcomes, exhaustive finite checks, bounded or sampled runs, architecture checks,
    native tests, advisory findings and unverified assumptions. Include scope, bounds, skipped or
    cached checks and counterexamples.
12. Use `specify shadow --policy-file examples/shadow/policy.json --input examples/shadow/run.json`
    to replay simulated claim decisions separately from the gate.

Related commands include `specify verify`, `specify gate`, `specify formal check`,
`specify conform`, `specify refine`, `specify mutate`, `specify receipt`, `specify pr-spec`,
`specify drift`, `specify audit`, `specify shadow`.

## Expand coverage without freezing existing behavior

1. Review `specify status` and `specify drift` regularly and on each change. Revisit candidates
   after incidents and fixes. Treat mismatches as questions about intent before editing a spec.
2. Keep strict enforcement where it already works. Initial setup selects strict for empty projects
   and incremental for existing projects. Review the new baseline and lock before committing them.
   Setup preserves existing configuration. For a legacy project using warn, review gaps, run
   `specify baseline` if needed and set policy to incremental in `formal/specify.json`.
3. Incremental policy accepts unchanged baseline gaps. New or changed gaps block. For an unbound
   production file, use `specify impact --file src/queue.py` to trace the behavior. Add
   `- Implementation: src/queue.py` to the relevant requirement, close its coverage gaps and
   exercise the actual change.
4. Missing or failing Verify results and failed formal checks still block a full incremental gate.
   Check report paths and exact test names, rerun native tests and fix failures. The baseline cannot
   excuse them.
5. Run `specify baseline --refresh` after resolving debt. Inspect and commit the reduction. If
   refresh rejects growth, fix each new gap and retry. Preserve the previous baseline for
   comparison.
6. Before pushing, run native tests locally, refresh configured receipts and run specify gate --base
   <ref> --no-cache. Quick hooks skip reports. CI is optional. Move to strict policy when historical
   gaps are closed. Recheck mappings after refactors, especially wrappers, generated code and proof
   assumptions.
7. For upgrades, use the new release CLI directly, bypassing the old pin. Run `specify doctor`,
   preview `specify upgrade --dry-run` and review the managed diff before applying it. Check the
   pinned launcher and rerun verification. Then run `specify converge` until it exits 0, working
   through each remaining item it lists. Run `specify converge --verify` to place the gate policy on
   the ratchet toward strict, and `--tighten` once `ratchet.ready` is tighter than the policy.

Related commands include `specify status`, `specify drift`, `specify baseline`, `specify gate`,
`specify gate-stats`, `specify doctor`, `specify upgrade`, `specify converge`.

## Guide topics

- `specify guide general` — Start using Specify in any repository
- `specify guide discover` — Find valuable properties without assuming existing behavior is correct
- `specify guide implement` — Change the requirement and its production implementation together
- `specify guide verify` — Check the evidence behind each requirement
- `specify guide improve` — Expand coverage without freezing existing behavior

## Project workflows

Choose one workflow for instructions with a read-only inventory of the project.

- `specify guide --workflow adopt`
- `specify guide --workflow design`
- `specify guide --workflow investigate`
- `specify guide --workflow develop`
- `specify guide --workflow reconcile`

## Commands

Global options include `--format`, `--output-format`, `--fields`, `--json`, `--quiet`, `-q`.

### specify init

Set up OpenSpec, formal/, the gate policy, agent instructions and hooks

- **When** After discovery, when the repository needs its first setup.
- **Prerequisites** A writable root. Install OpenSpec or allow npx to run it for a new project.
- **Examples** `specify init`
- **Evidence** Reports setup paths, hook installation and required verification tools with their
  install command.
- **Limits** Writes project files. Existing specs still need coverage review.
- **On failure** Check OpenSpec availability, file permissions and existing hooks before retrying.
- `--root` — Project root containing openspec/ (default: current directory)
- `--agents` — Agent instruction file (default AGENTS.md under the root)
- `--tools` — Tools passed to `openspec init --tools` (default claude,codex)
- `--openspec-bin` — OpenSpec executable (default openspec on PATH, else npx)
- `--skip-openspec` — Do not run openspec init
- `--ci` — Install the pinned GitHub Actions workflow (default when origin is on GitHub)
- `--no-ci` — Do not install the GitHub Actions workflow on first setup

### specify design

Read behavior, iterate on Markdown drafts and publish a reviewed OpenSpec delta

- **When** Exploring or agreeing on behavior before implementing it.
- **Prerequisites** An area name. To save, supply a change name and a complete Markdown draft on
  stdin.
- **Examples** `specify design --area queue --details`
- **Evidence** Reviewed behavior, revision history and declared evidence. Acceptance records a
  decision for a specific revision.
- **Limits** Only accept after an explicit decision. Declared links still need verification.
- **On failure** Resolve assumptions, inspect the latest diff and propose again when the baseline
  changes.
- `--root` — Project root containing openspec/ (default: current directory)
- `--area` — OpenSpec capability
- `--change` — Change name, required for writes
- `--save` — Read a complete Markdown draft from stdin
- `--propose` — Propose the saved draft for review
- `--accept` — Accept the current proposed revision by digest
- `--decision` — User decision or review reference for acceptance
- `--history` — Show earlier iterations
- `--details` — Show evidence declarations separately

### specify audit

Prepare an offline advisory review of requirements, claims and code or summarize Git history

- **When** The translation from prose to a proof or test needs an independent challenge.
- **Prerequisites** For history use --last or --commits in a Git checkout. Otherwise select a
  requirement for proof review.
- **Examples** `specify audit --requirement queue/Delivery` `specify audit --last 100`
- **Evidence** A review prompt and, with suitable inputs, a mapping for external review.
- **Limits** Advisory only. The handoff runs no external reviewer and supplies no gate evidence.
  History measures changed artifacts and candidates, never semantic compliance.
- **On failure** Check the requirement ID, file and lemma. Reproduce findings with native tests.
- `--root` — Project root containing openspec/ (default: current directory)
- `--requirement` — OpenSpec capability/requirement
- `--file` — Project-relative source file
- `--lane` — Meta code-proof lane (breeze or flight)
- `--semantics` — Breeze semantics (wp or sc)
- `--lemma` — Dafny lemma for ClaimCheck
- `--spec` — Legacy .spec directory relative to the project root
- `--base` — Fetched Git target or commit
- `--last` — Audit N first-parent commits, including the starting revision
- `--commits` — Project file of merge commit IDs, one per line, in review order

### specify conform

Check recorded executions against reviewed rules

- **When** A reviewed rule can be checked against real inputs, outputs or state transitions.
- **Prerequisites** Ordered JSON Lines events from the production boundary and independent JSON
  rules.
- **Examples** `specify conform --observations events.jsonl --rules rules.json`
- **Evidence** Matching rule counts and failures for the supplied observations.
- **Limits** The sample covers only the recorded cases. Missing triggers and uncovered events fail
  the check.
- **On failure** Inspect the event and rule numbers, check trace continuity and reproduce mismatches
  through the caller.
- `--root` — Project root containing openspec/ (default: current directory)
- `--requirement` — OpenSpec capability/requirement
- `--observations` — Recorded JSON Lines events
- `--rules` — Reviewed rules file

### specify refine

Compare actual outputs with reviewed finite cases

- **When** A decision has a small domain or a reviewed set of critical inputs.
- **Prerequisites** A reviewed case list, declared sources and build artifacts, and a digest-bound
  native report.
- **Examples** `specify refine --contract formal/refinement.json --report reports/refinement.json`
- **Evidence** Matched cases, witnesses and counterexamples for the declared build inputs.
- **Limits** Agreement covers the listed inputs. The runner and completeness of the case list need
  independent review.
- **On failure** Rebuild stale inputs. Inspect missing cases and replay wrong results through the
  production entry point.
- `--root` — Project root containing openspec/ (default: current directory)
- `--requirement` — OpenSpec capability/requirement
- `--report` — Native report relative to root
- `--contract` — Approved cases file (default formal/refinement.json)

### specify mutate

Check caller mutations against the reviewed inventory

- **When** Checking whether tests detect a caller ignoring or misusing a verified result.
- **Prerequisites** A reviewed mutation plan and a native report with input hashes and original and
  mutated observations.
- **Examples** `specify mutate --plan formal/mutations.json --report reports/mutations.json`
- **Evidence** Each recorded case is classified as killed, survived or inconclusive.
- **Limits** The native harness performs mutations. This check reads the report and cannot attest
  which binary ran.
- **On failure** Verify the original control and predicted violation. Strengthen the test when a
  relevant mutation survives.
- `--root` — Project root containing openspec/ (default: current directory)
- `--requirement` — OpenSpec capability/requirement
- `--report` — Native report relative to root
- `--plan` — Mutation inventory (default formal/mutations.json)

### specify receipt

Write a JSON snapshot of native evidence and declared inputs to stdout

- **When** Transferring completed test reports to a separate verification job or guarding against
  stale inputs.
- **Prerequisites** Configure receipt in formal/specify.json. Produce the lock, linked inputs and
  native reports first.
- **Examples** `specify receipt`
- **Evidence** A file inventory and digests to save at the configured receipt path for gate
  comparison.
- **Limits** A receipt can detect later changes. It cannot establish who ran a test or validate
  missing dependencies.
- **On failure** Investigate changed inputs, rerun the native jobs and regenerate the receipt in the
  same trusted job.
- `--root` — Project root containing openspec/ (default: current directory)

### specify formal check

Run the formal checks linked from OpenSpec requirements

- **When** Developing one property or evaluating an OpenSpec change before merging it.
- **Prerequisites** A Formal link under a requirement and its selected toolchain.
- **Examples** `specify formal check --tool lean`
- **Evidence** Linked outcomes, expectations, evidence scopes and uncovered requirements.
- **Limits** A filtered run omits other tools. Run the gate for policy, reports and drift.
- **On failure** Distinguish tool errors from violations. Inspect the failing obligation or
  counterexample.
- `--root` — Project root containing openspec/ (default: current directory)
- `--change` — Include an OpenSpec change: its delta specs override the main specs
- `--tool` — Filter by tool (quint, lean, lemmascript, verus, ael)
- `--timeout-ms` — Deadline per check, 1–600000 milliseconds (default 60000)
- `--quint-bin` — Quint executable (default quint on PATH)
- `--lean-bin` — Lean executable (default lean on PATH)
- `--lake-bin` — Lake Comparator executable (default lake on PATH)
- `--lemmascript-bin` — LemmaScript executable (default lsc on PATH)
- `--verus-bin` — Verus executable (default verus on PATH)
- `--ael-bin` — AEL executable (default ael on PATH)

### specify gate-stats

Pass rate, failure reasons and wall time from gate run records

- **When** Finding how often the gate fails, why, and how long it takes across machines.
- **Prerequisites** A Git repository with gate run records. Records from other machines must be
  pushed to origin.
- **Examples** `specify gate-stats --since 2026-01-01` `specify gate-stats --json`
- **Evidence** Counts from local notes, fetched notes and the local record file, by reason, week and
  host hash.
- **Limits** Counts only recorded runs. Opted-out, unpushed and older-release runs are missing, and
  records are not authenticated.
- **On failure** Fetch from origin, check gate.record and gate.pushRecords, and confirm that CI may
  write contents.
- `--root` — Project root inside the Git repository (default: current directory)
- `--since` — Count runs on or after this UTC date (YYYY-MM-DD)

### specify gate

One verdict: formal checks, coverage policy, Verify test results and the drift lock

- **When** Before pushing locally and when enforcing requirements in CI.
- **Prerequisites** Current linked artifacts, configured tools, fresh native reports and the review
  base for comparison.
- **Examples** `specify gate --policy strict --no-cache`
- **Evidence** One policy verdict over selected checks, expected outcomes, tests, native evidence,
  receipt and lock.
- **Limits** Partial checks and hook tolerances can omit evidence. A pass applies only to the
  covered claims.
- **On failure** Repair the cause or propose a reviewed requirement change. Preserve negative
  controls and required checks.
- `--push-records` — After the run, merge and push gate run records (refs/notes/specify-gate) to
  origin
- `--root` — Project root containing openspec/ (default: current directory)
- `--policy` — strict, incremental or warn (default: formal/specify.json, else warn)
- `--changed` — Skip unchanged Quint and ordinary Lean links
- `--base` — Git ref the drift lock and --changed compare against (default HEAD)
- `--skip-verify` — Skip reported test outcomes, native evidence reports and receipt comparison
- `--no-cache` — Re-run every check instead of reusing cached passing results
- `--jobs` — Checks to run at the same time (default: one per core, at most 8; 1 runs them in order)
- `--test-report` — Comma-separated JUnit XML or TAP files (default: config)
- `--decisions` — Change review record or folder of records: project-relative, or absolute for one
  kept outside the tree (default reviewRecords, else formal/review.json)
- `--hook` — stop or pre-push: report on stderr; a missing tool does not block
- `--tool` — Filter by tool (quint, lean, lemmascript, verus, ael)
- `--timeout-ms` — Deadline per check, 1–600000 milliseconds (default 60000)
- `--quint-bin` — Quint executable (default quint on PATH)
- `--lean-bin` — Lean executable (default lean on PATH)
- `--lake-bin` — Lake Comparator executable (default lake on PATH)
- `--lemmascript-bin` — LemmaScript executable (default lsc on PATH)
- `--verus-bin` — Verus executable (default verus on PATH)
- `--ael-bin` — AEL executable (default ael on PATH)

### specify lock

Snapshot requirements, links and reviewed inputs in formal/specify.lock

- **When** Intent, checks, reviewed dependencies, evidence bindings or report paths have changed.
- **Prerequisites** Review the diff and name affected requirements in the OpenSpec change proposal.
- **Examples** `specify lock`
- **Evidence** A new formal/specify.lock snapshot for comparison and commit.
- **Limits** A snapshot records inputs. It cannot demonstrate correctness or approve a change.
- **On failure** Check link syntax and paths. Resolve unexpected deletions before committing the
  lock.
- `--root` — Project root containing openspec/ (default: current directory)

### specify boundaries

Export the forbidden dependencies in .ael as rules for ESLint, golangci-lint depguard or
import-linter

- **When** Surfacing architecture boundaries in the editor and the project's own lint run, so a
  forbidden import fails before the gate.
- **Prerequisites** Model components and forbids in .ael/ and install AEL. For depguard, declare the
  module in go.mod at the root.
- **Examples** `specify boundaries --linter eslint --write .ael/boundaries.eslint.json`
  `specify boundaries --linter depguard --write .golangci.yml`
  `specify boundaries --linter import-linter --check .importlinter`
- **Evidence** Linter rules derived from AEL's map: one zone, depguard rule or forbidden contract
  per component and forbidden component. Rust is never exported and stays on AEL.
- **Limits** Only direct imports are forbidden, as in AEL, so a permitted gateway component stays
  allowed. Globs without a literal package or module prefix are skipped with a reason. Specify does
  not run the linter.
- **On failure** With --check, exit 1 means the file is stale: run the same command with --write and
  review the diff. List the file under architecture.lintExports so the gate catches drift.
- `--root` — Project root containing .ael/ (default: current directory)
- `--linter` — eslint (import/no-restricted-paths zones), depguard or import-linter
- `--write` — Write the rules: a .json file whole, any other file between # specify:begin:boundaries
  and # specify:end:boundaries lines
- `--check` — Exit 1 when the file differs from the rules .ael implies
- `--ael-bin` — AEL executable (default: ael)

### specify trace export

Write ITF traces of the Quint models for conformance tests to replay

- **When** Adding a model or updating the implementation replay after model changes.
- **Prerequisites** Quint and at least one linked model expected to hold.
- **Examples** `specify trace export --traces 3 --seed 1`
- **Evidence** Sampled ITF traces written to disk for replay.
- **Limits** Export alone exercises no production code and samples only some behaviors.
- **On failure** Check the model entry point, initial states and tool diagnostics. Keep a failing
  trace as a regression.
- `--root` — Project root containing openspec/ (default: current directory)
- `--out` — Output directory (default formal/traces)
- `--traces` — Traces per model (default 10)
- `--max-steps` — Steps per trace (default 20)
- `--seed` — Random seed (default 1)
- `--quint-bin` — Quint executable (default quint on PATH)

### specify assess

Rank specification and verification gaps against observed behavior and inspect project architecture
coverage

- **When** When using, installing or upgrading Specify, even before setup.
- **Prerequisites** Read access. Optionally provide sanitized JSON Lines and independently reviewed
  rules.
- **Examples** `specify assess --format text`
  `specify assess --observations events.jsonl --rules rules.json`
- **Evidence** Requirement links, inferred properties, telemetry leads, sample bounds and optional
  finite rule results.
- **Limits** No live telemetry access or formal execution. An ID match alone cannot establish
  conformance.
- **On failure** Exit 1 for failed sample checks. Inspect the cited lines, reproduce through a
  caller and keep a passing control.
- `--root` — Project root containing openspec/ (default: current directory)
- `--observations` — Sanitized JSON Lines events, optionally without requirement IDs
- `--rules` — Reviewed JSON rules. Requires observations with requirement IDs.

### specify discover

Inventory the project or infer candidate rules from recorded executions

- **When** Starting in a new or unfamiliar repository, including an empty one.
- **Prerequisites** Read access to the project root. No prior Specify setup required.
- **Examples** `specify discover` `specify discover --observations events.jsonl`
- **Evidence** Repository signals or observed relationships with support counts and trace
  discontinuities.
- **Limits** Use inventory options separately from recorded events. Neither establishes intent or
  proves that checks pass.
- **On failure** Confirm the project root and inspect unrecognized build, spec and test conventions
  manually.
- `--root` — Project root containing openspec/ (default: current directory)
- `--area` — File or directory under the project root
- `--changed` — Inspect changed and untracked paths
- `--base` — Git base for change review (implies --changed)
- `--deep` — Expand the bounded inventory and candidate search
- `--observations` — Recorded JSON Lines events
- `--requirement` — Filter recorded events by requirement. Requires --observations.

### specify status

Inspect current coverage and remaining gaps

- **When** Resuming work or choosing the next requirement to adopt.
- **Prerequisites** Project files and an optional requirement ID to narrow the review.
- **Examples** `specify status`
- **Evidence** An overview of existing links and gaps.
- **Limits** Inventory alone cannot tell whether a test exercises the intended behavior.
- **On failure** Verify the selected requirement and review malformed or absent links.
- `--root` — Project root containing openspec/ (default: current directory)
- `--base` — Git ref for change comparison (default HEAD)
- `--requirement` — OpenSpec capability/requirement
- `--test-report` — Read this native JUnit or TAP report instead of configured reports
- `--change` — Overlay an active OpenSpec change

### specify impact

List affected requirements, drift and unmapped files

- **When** Planning edits and again after reviewing the final diff.
- **Prerequisites** A change comparison or a project-relative file to investigate.
- **Examples** `specify impact --file src/queue.py`
- **Evidence** Affected requirements, tests to rerun and gaps in the available mapping.
- **Limits** Indirect callers and unlinked sources may be missed.
- **On failure** Check the base ref and path. Trace indirect effects through callers and tests
  manually.
- `--root` — Project root containing openspec/ (default: current directory)
- `--base` — Git ref for change comparison (default HEAD)
- `--requirement` — OpenSpec capability/requirement
- `--file` — Project-relative source file

### specify pr-spec

Render a reviewable OpenSpec diff for a pull request description

- **When** After committing changes, before opening or updating a pull request.
- **Prerequisites** Git history with the target branch available locally.
- **Examples** `specify pr-spec --base origin/main --format markdown`
  `specify pr-spec --body current.md --format markdown`
- **Evidence** A Markdown preview of committed requirement and check changes from the merge base to
  HEAD.
- **Limits** Ignores uncommitted work. Does not run checks, edit files or contact GitHub.
- **On failure** Fetch the target history and repair malformed or duplicate PR markers.
- `--root` — Project root containing openspec/ (default: current directory)
- `--base` — Fetched PR target (default origin/main)
- `--body` — Existing Markdown description file to refresh on stdout

### specify drift

Look for discrepancies between requirements and implementation evidence

- **When** After changes to code, requirements, checks or their mappings.
- **Prerequisites** Current project files and a suitable review base.
- **Examples** `specify drift`
- **Evidence** Drift signals for review.
- **Limits** A clean comparison cannot establish semantic equivalence.
- **On failure** Identify the intended behavior, reproduce the discrepancy and fix code or propose a
  spec change.
- `--root` — Project root containing openspec/ (default: current directory)
- `--base` — Git ref for change comparison (default HEAD)
- `--requirement` — OpenSpec capability/requirement

### specify guide

Get a finding template, topic instructions or a project-aware workflow

- **When** Starting work or choosing how to investigate, implement or verify a requirement.
- **Prerequisites** Only the Specify CLI.
- **Examples** `specify guide discover`
- **Evidence** Instructions and examples for the selected task.
- **Limits** Guidance does not modify the repository or verify claims.
- **On failure** Run the guide without a topic to list available topics.
- `topic` — Optional guide topic. Omit when selecting a project workflow.
- `--root` — Project root containing openspec/ (default: current directory)
- `--workflow` — Project workflow (adopt, design, investigate, develop, reconcile)

### specify investigate

Prioritize counterexample searches using evidence, gaps and Git changes

- **When** Prioritizing behaviors to challenge before or after a change.
- **Prerequisites** Read access to the project. Include a change or native test report to focus the
  investigation.
- **Examples** `specify investigate --requirement queue/Delivery`
- **Evidence** A prioritized review of requirements, candidate properties, test results and Git
  drift.
- **Limits** A lead needs independent confirmation. No test or verifier is executed.
- **On failure** Check the selected requirement and change. If history is unavailable, inspect the
  affected files directly.
- `--root` — Project root containing openspec/ (default: current directory)
- `--area` — File or directory under the project root
- `--changed` — Inspect changed and untracked paths
- `--base` — Git base for change review (implies --changed)
- `--deep` — Expand the bounded inventory and candidate search
- `--requirement` — OpenSpec capability/requirement
- `--test-report` — Read this native JUnit or TAP report instead of configured reports
- `--change` — Overlay an active OpenSpec change
- `--walkthrough` — Prepare an evidence brief for an agent to write an offline HTML walkthrough

### specify capture

Preview or write an OpenSpec proposal for a regression

- **When** A reproduced regression reveals a missing requirement.
- **Prerequisites** Adapt the finding template from the guide. Include intent, reproduction, control
  and existing evidence files.
- **Examples** `specify capture --input finding.json`
- **Evidence** A preview of the proposal and added requirement. Opt in to write a new OpenSpec
  change.
- **Limits** The draft cannot validate the finding, run checks or modify an existing requirement.
- **On failure** Check paths, change IDs and evidence links. For an existing requirement, propose a
  MODIFIED delta retaining prior links.
- `--root` — Project root containing openspec/ (default: current directory)
- `--input` — JSON finding file, see specify guide
- `--write` — Write a new proposal and delta without replacing existing requirements

### specify feedback

Tell Specify maintainers what worked well, felt awkward or was missing

- **When** An agent has a concrete example to share. Run specify feedback alone for instructions.
- **Prerequisites** Posting requires GitHub CLI (gh) authenticated on github.com.
- **Examples** `specify feedback` `specify feedback --title "$title" --body "$body" --dry-run`
- **Evidence** Returns the created issue URL. A preview shows the repository, title and body.
- **Limits** Supplying both fields posts a public issue to gm2211/specify unless you use --dry-run.
  Omit private details.
- **On failure** Check gh auth status and existing issues before retrying.
- `--title` — Issue summary
- `--body` — Feedback in Markdown
- `--dry-run` — Preview without contacting GitHub

### specify capabilities

List supported commands, parameters, guide topics and formal tools

- **When** An agent needs to discover the installed interface or diagnose outdated instructions.
- **Prerequisites** Only the Specify CLI.
- **Examples** `specify capabilities --format json`
- **Evidence** The command and backend registry shipped with this version.
- **Limits** Support in the CLI does not imply the tools are installed in the project.
- **On failure** Check the resolved executable and version, then inspect project setup with doctor.

### specify doctor

Inspect the project’s Specify installation

- **When** After setup, before upgrading or when agent instructions look outdated.
- **Prerequisites** Read access to the project root.
- **Examples** `specify doctor`
- **Evidence** Diagnostics for managed instructions, skills, hooks, version pin, CI and required
  verification tools.
- **Limits** Healthy setup says nothing about requirement coverage or correctness.
- **On failure** Use the new release CLI directly to preview an upgrade. Review changed files before
  applying it.
- `--root` — Project root containing openspec/ (default: current directory)

### specify converge

Bring the project to the current Specify guidance and list what still needs an agent

- **When** After a Specify release, when adopting Specify, or to check that a project follows
  current guidance. Rerun until it reports converged.
- **Prerequisites** Read access to the project root. Run the release you want to converge to, such
  as the pinned ./formal/specify after bumping its version.
- **Examples** `specify converge` `specify converge --dry-run --format text`
  `specify converge --verify --tighten --base origin/main`
- **Evidence** The files it updated (managed instructions, skills, hooks, version pin, configuration
  defaults) and a checklist of remaining and advisory items, each with a stable id, status, next
  command and guide. With --verify, the ratchet stage and whether the strict and incremental gates
  run clean.
- **Limits** It applies only mechanical steps. Migrating legacy contracts, binding surfaces,
  linters, architecture models and invariants stay with the agent. Converged does not mean
  requirements are complete or correct.
- **On failure** Exit 1 lists remaining items. Do the first item's next step, then rerun. A blocked
  upgrade names the conflict to resolve or the migration to review.
- `--root` — Project root (default: current directory)
- `--dry-run` — Report what would be applied without writing
- `--allow-breaking` — Allow a breaking upgrade after reviewing its migration
- `--verify` — Run the gate to place the project on the policy ratchet: a failing strict project
  without a strict floor moves to warn with its debt in the baseline
- `--tighten` — With --verify, move the policy up to the tightest level whose gate runs clean and
  record it as the floor
- `--base` — Git ref the verification gate compares against (default: origin/main)
- `--test-report` — Test report for the verification gate, in addition to configured testReports
- `--no-cache` — Rerun every check in the verification gate

### specify upgrade

Refresh managed project guidance

- **When** The installed CLI has changed or managed instructions are stale.
- **Prerequisites** An initialized project. Review local edits and any breaking changes first.
- **Examples** `specify upgrade --dry-run`
- **Evidence** A preview or result of updating managed files. A version 1
  formal/specify.baseline.json is rewritten to version 2 with the same gaps and hashes.
- **Limits** Downgrades and unknown schemas are refused. Check custom instructions, hooks and CI
  separately.
- **On failure** Resolve customization conflicts and review the migration before allowing a breaking
  update.
- `--root` — Project root containing openspec/ (default: current directory)
- `--dry-run` — Preview changes without writing
- `--allow-breaking` — Allow a breaking migration
- `--ci` — Install the pinned GitHub Actions workflow, which installs verification tools

### specify baseline

Record existing gaps for incremental enforcement

- **When** Adopting Specify in a repository with known historical coverage gaps.
- **Prerequisites** Review current gaps and decide which can be tracked temporarily.
- **Examples** `specify baseline`
- **Evidence** A snapshot of existing debt in formal/specify.baseline.json for future comparisons.
  Each coverage gap is keyed by requirement, rule and property, not by its message, so reworded
  messages keep recorded gaps.
- **Limits** Recorded gaps remain unverified. Refresh only removes resolved debt and rejects growth.
  It reads a version 1 baseline (keyed by message, before 0.16.1) as the same gaps and writes
  version 2.
- **On failure** Inspect the diff and resolve new gaps before explicitly refreshing reviewed debt.
- `--root` — Project root containing openspec/ (default: current directory)
- `--refresh` — Remove resolved debt from an existing baseline

### specify verify

Run the gate using the project’s verification policy

- **When** Checking a completed change after refreshing native reports.
- **Prerequisites** The same tools, linked inputs and reports as gate.
- **Examples** `specify verify --no-cache`
- **Evidence** The gate verdict and its supporting results.
- **Limits** This alias for gate reads existing test reports. Run the native test suite separately.
- **On failure** Identify the failing requirement and fix the implementation, evidence or tooling
  before retrying.
- `--root` — Project root containing openspec/ (default: current directory)
- `--policy` — strict, incremental or warn (default: formal/specify.json, else warn)
- `--changed` — Skip unchanged Quint and ordinary Lean links
- `--base` — Git ref the drift lock and --changed compare against (default HEAD)
- `--skip-verify` — Skip reported test outcomes, native evidence reports and receipt comparison
- `--no-cache` — Re-run every check instead of reusing cached passing results
- `--jobs` — Checks to run at the same time (default: one per core, at most 8; 1 runs them in order)
- `--test-report` — Comma-separated JUnit XML or TAP files (default: config)
- `--hook` — stop or pre-push: report on stderr; a missing tool does not block
- `--tool` — Filter by tool (quint, lean, lemmascript, verus, ael)
- `--timeout-ms` — Deadline per check, 1–600000 milliseconds (default 60000)
- `--quint-bin` — Quint executable (default quint on PATH)
- `--lean-bin` — Lean executable (default lean on PATH)
- `--lake-bin` — Lake Comparator executable (default lake on PATH)
- `--lemmascript-bin` — LemmaScript executable (default lsc on PATH)
- `--verus-bin` — Verus executable (default verus on PATH)
- `--ael-bin` — AEL executable (default ael on PATH)

### specify shadow

Replay simulated verification claims without changing the gate

- **When** Evaluate a frozen pilot run against its separate policy.
- **Prerequisites** Two version 1 JSON files. See docs/shadow.md.
- **Examples**
  `specify shadow --policy-file examples/shadow/policy.json --input examples/shadow/run.json`
- **Evidence** Reports each simulated claim, reason and aggregate status.
- **Limits** Local replay cannot authenticate observations or confer proof credit.
- **On failure** Exit 10 means invalid input. Inspect status after a successful replay.
- `--policy-file` — Frozen claim policy JSON
- `--input` — Recorded observation JSON

### specify start

Find requirements, callers, constraints and tests for a task

- **When** Before implementation.
- **Prerequisites** OpenSpec requirements or a legacy --spec directory. Review needs an explicit Git
  base.
- **Examples** `specify start dispatch`
- **Evidence** Requirement locations and declared checks.
- **Limits** Candidate matches need human review. No application tests are run.
- **On failure** Check the catalog, base revision and reported gaps.
- `--root` — Project root
- `--spec` — Legacy .spec directory relative to the project root

### specify review

Reconcile changed production files with requirements and test results

- **When** Before pushing and in CI.
- **Prerequisites** OpenSpec requirements or a legacy --spec directory. Review needs an explicit Git
  base.
- **Examples** `specify review --base origin/main`
  `specify review --base origin/main --reviewer /opt/review/adapter --decide --decisions /tmp/review.json`
- **Evidence** Digest-bound decisions and native report matches.
- **Limits** Candidate matches need human review. No application tests are run.
- **On failure** Check the catalog, base revision and reported gaps.
- `--root` — Project root
- `--spec` — Legacy .spec directory relative to the project root
- `--base` — Fetched Git target or commit
- `--template` — Emit a blank decision record for the current comparison
- `--decisions` — Review record or folder of records: project-relative, or absolute for one kept
  outside the tree (default reviewRecords, else formal/review.json)
- `--test-report` — Comma-separated native test reports
- `--reviewer` — Absolute executable for independent review: advisory findings, or decisions with
  --decide
- `--decide` — Have --reviewer author every decision and write the validated record to --decisions
- `--timeout-ms` — Reviewer deadline, 1–600000 milliseconds (default 120000)

## Formal tools

Use these links under the corresponding OpenSpec requirement. Adapt paths and identifiers to your
project.

### quint

Explore a state machine for safety or progress violations

- **When** Ordering, retries or concurrency can break a requirement.
- **Prerequisites** Quint, a model with finite constants and the selected checker. State fairness
  assumptions for liveness.
- **Examples** `- Formal: quint formal/Queue.qnt noLoss`
  `- Formal: quint formal/Queue_before.qnt noLoss expect=fails`
- **Evidence** TLC explores reachable states for those constants. Apalache bounds the steps.
  Simulation samples traces.
- **Limits** Each result covers the model. Replay traces against the production entry point to check
  the mapping.
- **On failure** Minimize the counterexample and reproduce it in a native test. Ensure the before
  model violates the same property.

### lean

Prove a theorem about an explicit mathematical statement

- **When** A claim needs induction or holds over an unbounded domain.
- **Prerequisites** Lean with built imports. For independent comparison, use Lake Comparator and a
  reviewed challenge and witness.
- **Examples** `- Formal: lean formal/Queue.lean Queue.noLoss`
  `- Formal: lean formal/Queue.lean Queue.noLoss challenge=formal/Approved.lean witness=Queue.example`
- **Evidence** The named theorem, its statement and axioms, or comparison against the challenge.
- **Limits** Review assumptions, definitions and the correspondence with executable code. Use
  trusted inputs.
- **On failure** Check the statement, imports, axiom report and witness. Resolve mismatches before
  changing the challenge.

### lemmascript

Check contracts on executable TypeScript with Dafny

- **When** A production decision fits the supported TypeScript subset.
- **Prerequisites** LemmaScript (lsc), Dafny and a standalone module with contracts.
- **Examples** `- Formal: lemmascript src/policy.ts`
- **Evidence** Verification of the supported module translation and its contracts.
- **Limits** Callers, runtime data and the translation remain trust boundaries.
- **On failure** Separate unsupported syntax from failed obligations. Test input validation and
  return values at the caller.

### verus

Check contracts on Rust code with Verus

- **When** A Rust library implements the decision that needs a proof.
- **Prerequisites** Verus and a standalone library. For a negative control, supply a unique
  replacement recipe.
- **Examples** `- Formal: verus src/policy.rs`
  `- Formal: verus src/policy.rs mutation=formal/guard.json`
- **Evidence** Verification of linked Rust contracts. Mutation checks first verify the original and
  then require rejection of the edit.
- **Limits** Trusted code, build integration and use of the result by callers need separate checks.
- **On failure** Inspect the failed obligation. If the mutation survives, check its relevance and
  strengthen the contract.

### ael

Enforce architectural decisions across modules

- **When** A requirement restricts dependencies or component boundaries.
- **Prerequisites** AEL with a configured .ael project and bindings to the relevant files.
- **Examples** `- Formal: ael .ael`
- **Evidence** A strict check of the declared architectural constraints.
- **Limits** Unbound files, dynamic behavior and function semantics remain outside this check.
- **On failure** Inspect the reported dependency and binding coverage. Test a forbidden edge before
  trusting the rule.
