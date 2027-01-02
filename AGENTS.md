# Agent Instructions

## Issue tracking

Tasks are GitHub Issues, managed with the `gh` CLI:

```bash
gh issue list                                       # Find open work
gh issue create --title "..." --body "..."          # File a task
gh issue close <n> --comment "Completed in #<pr>"   # Complete work
```

For follow-up work discovered along the way, file a new issue and reference the parent issue number
(for example "Follow-up to #12") in the body.

## Landing the Plane (Session Completion)

**When ending a work session**, you MUST complete ALL steps below. Work is NOT complete until
`git push` succeeds.

**MANDATORY WORKFLOW:**

1. **File issues for remaining work** - Create GitHub Issues for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished issues, comment on in-progress ones
4. **PUSH TO REMOTE** - This is MANDATORY:
   ```bash
   git pull --rebase
   git push
   git status  # MUST show "up to date with origin"
   ```
5. **Clean up** - Clear stashes, prune remote branches
6. **Verify** - All changes committed AND pushed
7. **Hand off** - Provide context for next session

**CRITICAL RULES:**

- Work is NOT complete until `git push` succeeds
- NEVER stop before pushing - that leaves work stranded locally
- NEVER say "ready to push when you are" - YOU must push
- If push fails, resolve and retry until it succeeds

## Merging: Argos merges, agents do not

GitHub's own checks do not run here, so nothing on GitHub stops a broken merge. Argos does: it runs
this repository's tests, the formal gate and a security review on the exact commit, and merges when
all pass (Giulio, 2027-01-02: every agent that builds locally follows this, in every repository).

1. Before you push, run `scripts/check.sh` and fix what fails.
2. Push your branch and open a pull request that is not a draft.
3. Ask for the merge, then leave it to Argos:
   `gh api -X POST repos/OWNER/REPO/issues/NUMBER/labels -f 'labels[]=argos-merge'`
4. Watch `argos/validate`, `argos/specify-gate` and `argos/security-review` on the commit. If one
   fails, or Argos reports a conflict, fix it on the branch and push again.

Never run `gh pr merge`, call GitHub's merge API or push to `main`, and never post an `argos/*`
status yourself. `.claude/hooks/merge-through-argos.sh` refuses those commands for Claude; other
agents follow the same rule. Only Giulio's own words in your conversation may skip Argos. A status
named `argos/merge-hold` is a deliberate stop: leave it.

## README maintenance

When changing user-visible behavior, check the README against the changed requirements and the real
CLI. Keep the first example short. Review the rendered page at desktop and phone widths, including
the decision table, image contrast, captions and code wrapping. Report any remaining gaps. Run
`npm run lint:readme` for fast feedback. See [maintainer checks](docs/checks.md).

## Build & Test

After `npm ci`, run `npm run check` locally before pushing, even when cloud CI is unavailable. Use
`SPECIFY_BASE` for a fetched target other than `origin/main`. Keep local gate targets in
`scripts/check-gates.mjs` and match them in CI. Quick hooks skip reports. Run the full check on the
revision being pushed and review both gate tables under `reports/`.

For live LemmaScript regressions, put `lsc` and `dafny` on PATH and set `SPECIFY_REAL_LEMMASCRIPT=1`
before `npm test`. Run `npm ci`, `npm run quality`, and `npm test`. Build with `npm run build`. Run
`rustup run 1.99.1 bash scripts/test-quint-connect.sh reports/quint-connect.tap` for the Rust replay
report. With Quint, Lean, Lake, Verus, LemmaScript, Dafny and AEL on PATH,
`./specify gate --format text` gates this repository (write the test report first, as CI does:
`mkdir -p reports && npm test -- --test-reporter=junit --test-reporter-destination=reports/junit.xml`),
then run `bash scripts/observe-exits.sh`, `bash scripts/test-refinement.sh`,
`bash scripts/test-caller-mutations.sh reports/mutations.json` and
`./specify receipt > reports/receipt.json` before the gate.
`./specify formal check --root examples/counter --tool quint` runs the example end to end.

## Adoption and guidance

Run `./specify discover`, `./specify status`, `./specify impact --base origin/main` and
`./specify drift` to review changes. Add `Implementation:` bindings for new production paths. Retire
resolved historical debt with `./specify baseline --refresh`. Never expand the baseline. Keep
command metadata, guide workflows and examples together. Regenerate the command reference with
`node scripts/commands.mjs --write`. After a version change run `./specify upgrade`, check
`./specify doctor` and commit the reviewed installation changes. Run `bash scripts/eval-adoption.sh`
and the fresh-agent trials in `docs/agent-evals.md` before a major release.

## Architecture and scope

Specify is a spec-driven development gate for [OpenSpec](https://github.com/Fission-AI/OpenSpec).
OpenSpec owns the spec format, change proposals, validation and browsing. Specify owns:

- `src/main.rs`, `src/commands.json` and `src/guide.rs` provide command dispatch and guidance.
- `src/spec.rs` reads directives, `src/checks.rs` evaluates the gate, and `src/checks/` runs
  verifiers and handles evidence, caching, locks and reporting.
- `src/actions/` implements setup, upgrades, design, comparisons and finite evidence checks.
- `src/workflow/` handles adoption, discovery, Git drift, investigation and capture.

The CLI compiles `src/formal/verdict.rs` directly. The refinement harness builds a native library
from the same source. Review the mapping from prose and the integration separately. Specify reads
the test reports a project's own test run wrote. It does not run application tests.

Specify's own requirements live in `openspec/specs/`. Update them whenever supported behavior
changes, record explicit user decisions with their exact wording in `product-direction`, and run
`npx @fission-ai/openspec validate --specs --strict`. See `docs/migration-0.8.md` for what was
removed in 0.8.

This repository gates itself under the `strict` policy. Its models are in `formal/` (`Overlay.qnt`,
`Verdict.qnt`, `ManagedRegion.qnt`), each with a before model, and `src/tests.rs` replays the traces
in `formal/traces/` against the code. After changing a model run `./specify trace export`, and after
changing links or properties run `./specify lock`; commit both. CI runs the gate on the repository
root and on `examples/counter`.

<!-- specify:begin:formal-workflow -->

## Formal properties (Specify)

Use `./specify capabilities` and `./specify guide` for current commands and examples. Run
`./specify discover` to inventory existing evidence and `./specify status` to choose one gap. For
“assess this repo using specify”, complete adoption unless the user requests a read-only review. The
`assess` command itself stays read-only. Verify the latest official release archive against
SHA256SUMS, compare capabilities and use that release to preview `upgrade --dry-run`, review and
apply `upgrade`, or run `init` for a new project. Preserve customizations. Adopt applicable features
including CI, hooks and PR previews. Check the installed version and run `doctor`, the full gate
below and report any exclusions with reasons. To bring the project to the current guidance in one
step, run the release's `converge` and repeat until it exits 0. It applies upgrades and
configuration defaults and lists each remaining item with an id and a next command. Use
`converge --verify` to move the gate policy toward strict and `--tighten` once it runs clean.

Install verification tools during onboarding, not later. `init`, `upgrade` and `doctor` list each
required tool under `toolchain`. Run `bash formal/install-tools.sh` to install pinned,
checksum-verified tools into `.specify/tools`, which the CLI puts on PATH. Do not use a package
manager such as brew. If a local install is blocked, keep the requirement, the architecture policy
and the gate policy unchanged. Never make a check optional or add a waiver because a tool is missing
locally. Make sure CI installs the tools (`init --ci` or `upgrade --ci`), and report the blocked
command.

Every production language needs a linter that CI and a hook run. `./specify assess` and
`./specify discover` list each language whose linter is missing or never run, with a setup step. Set
it up and read the linter's output before finishing. Specify does not run linters or read their
output.

Beyond common rules, encode project properties as static checks where the property is structural,
such as "handlers never call the database directly", "only the clock module reads system time" or
"library code never panics". Prefer an AST-based rule over grep: the language's linter configuration
first (Clippy `disallowed-methods`, ESLint `no-restricted-syntax`, Ruff `banned-api`), then a custom
rule (Dylint, a go/analysis analyzer for golangci-lint, an ESLint plugin) or ast-grep and Semgrep
for any language. `./specify assess` lists the mechanism per language under Project rules. Name the
requirement in the rule's message, add a fixture that must fail and one that must pass, and run the
rules with the linter in CI and a hook. Keep the requirement's tests and formal links: Specify does
not read lint results. Record the rule, or `none` with a reason when a linter is not a good fit, as
`staticRule` on each new or changed row of the change review. Generate import boundaries from `.ael`
with `./specify boundaries` rather than writing them by hand. Leave behavior that depends on values
or state to tests and models.

Review architecture separately with `./specify assess`. Model boundaries in `.ael/`, bind production
sources, declare forbidden dependencies and add a negative control in `.ael/control.json`. Check AEL
in CI. For unsupported languages record a reviewed waiver with a reason.

When asked to use, install or upgrade Specify, run `./specify assess` and pursue one important gap
in specification coverage or verification within scope. Check undocumented invariants and paths that
bypass verified functions. Compare available authorized read-only logs, metrics, traces and
incidents against current specs. Run `./specify assess --observations events.jsonl` on sanitized
caller events. With no spec, omit requirement IDs and propose candidates. For linked events add
`--rules rules.json` with reviewed rules. Report intended, inferred, observed and verified behavior
separately, including sample size, freshness, blind spots and what improved. Cite the caller,
observation filename and applicable requirement ID. Label hypotheses explicitly. If telemetry is
missing, propose a query or measurement.

Run `./specify investigate --deep` to examine a suspected bug. Confirm intent, reproduce the
counterexample through a production caller and keep a passing control. Preview
`./specify capture --input finding.json` before writing a proposal. Review changed paths with
`./specify drift`.

After committing, run `./specify pr-spec --base origin/main --format markdown` with the fetched PR
target. Include the marked preview in the PR description even without CI. After pushes, pass
`--body current.md` with the latest description and use the output to update it. Preserve other text
and review the result before publishing.

For an offline HTML walkthrough, run `./specify investigate --walkthrough --deep`. Trace one user
action through requirements, callers and counterexamples. Cite sources, distinguish declared checks
from results and flag evidence gaps.

Use `./specify guide --workflow design` to review contrasting examples, decisions and open
questions. Save Markdown drafts with `./specify design --area <area> --change <name> --save`.
Propose them for review before accepting an agreed revision with its decision source.

Run `./specify start "task description"` before editing. Reconcile each affected behavior with
`./specify review --base origin/main` using the fetched target. Generate a draft with `--template`
and complete the review record (in the reviewRecords folder, else formal/review.json) with specific
reasons and passing test selectors. Investigate new symbols even in linked files. Treat unresolved
rows as open work. Never edit intent to clear review.

Review inferred properties with the owner. Update OpenSpec requirements before changing behavior.
Use `./specify impact --base origin/main` with the project's target branch to find affected
requirements. Link production callers with `Implementation:`, native harnesses with `Test-source:`,
imported contracts with `Dependency:` and tests with `Verify: test`. Attach checked `Evidence:` for
`conform`, `refine` or `mutate`. Include a matching OpenSpec delta in the same diff when changing
intent, selectors, bounds or bindings. A passing `Verify: test` covers a requirement under strict.
Mark a requirement `Invariant: yes` when it must also have a `Formal:` model. Add
`Formal: none (reason)` only to an invariant or a requirement with no test. Delete waivers that
`converge` lists as redundant. Never introduce a verification exemption to silence a finding. For
positive Quint properties include a negative case with `expect=fails`. Distinguish observed results
from hypothetical counterexamples. Run native tests to refresh reports. Regenerate configured
receipts with `./specify receipt` after fresh runs.

Before pushing or finishing, run `./specify gate --base <ref> --no-cache` locally with the target
branch or commit. Quick hooks skip test reports. Do not assume CI will run. Review link changes
before refreshing the lock. Report proof scope, model checks, implementation tests and remaining
gaps separately. Use `./specify doctor` to check installation drift.

<!-- specify:end:formal-workflow -->
