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

## Merging

Agents may merge their own PRs in this repository once CI is green and no review threads are open,
without asking first (Giulio, 2026-11-04: "do it all, merge without asking for specify").

## README maintenance

When changing user-visible behavior, check the README against the changed requirements and the real
CLI. Keep the first example short. Review the rendered page at desktop and phone widths, including
the decision table, image contrast, captions and code wrapping. Report any remaining gaps. Run
`npm run lint:readme` for fast feedback. See [maintainer checks](docs/checks.md).

## Build & Test

After `npm ci`, run `npm run check` locally before pushing, even when cloud CI is unavailable. Use
`SPECIFY_BASE` for a fetched target other than `origin/main`. Keep core checks in the shared script
and formal jobs in the CI workflow.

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
`node --import tsx src/cli/guidance-docs.ts --write`. After a version change run
`./specify upgrade`, check `./specify doctor` and commit the reviewed installation changes. Run
`bash scripts/eval-adoption.sh` and the fresh-agent trials in `docs/agent-evals.md` before a major
release.

## Architecture and scope

Specify is a spec-driven development gate for [OpenSpec](https://github.com/Fission-AI/OpenSpec).
OpenSpec owns the spec format, change proposals, validation and browsing. Specify owns:

- `src/formal/`: reading `Formal:` and `Verify:` lines under OpenSpec requirements (`openspec.ts`),
  running Quint, Lean, LemmaScript, Verus and AEL (`quint.ts`, `lean.ts`, `verus.ts`, `ael.ts`,
  `process.ts`), and the requirement → result report (`check.ts`, `report.ts`).
- The gate (`gate.ts`): one verdict over the checks, the coverage policy (`policy.ts`, `config.ts`),
  test reports for `Verify:` lines (`verify.ts`), and the drift lock (`lock.ts`, `git.ts`).
  `trace.ts` extracts counterexamples and exports ITF traces.
- `src/init/` and `src/cli/commands/init.ts`: `specify init` runs `openspec init`, creates `formal/`
  and its policy file, manages one AGENTS.md region, and installs the Claude Code Stop hook and a
  pre-push hook (`hooks.ts`).

Each result covers the checked model, theorem, executable Rust or TypeScript contracts or declared
architecture. When changing `src/formal/verdict.rs` regenerate the embedded module with
`scripts/build-verdict.sh`. CI verifies the bytes against the source. Review the mapping from prose
and the integration separately. Specify reads the test reports a project's own test run wrote; it
does not run application tests.

Specify's own requirements live in `openspec/specs/`. Update them whenever supported behavior
changes, record explicit user decisions with their exact wording in `product-direction`, and run
`npx @fission-ai/openspec validate --specs --strict`. See `docs/migration-0.8.md` for what was
removed in 0.8.

This repository gates itself under the `strict` policy. Its models are in `formal/` (`Overlay.qnt`,
`Verdict.qnt`, `ManagedRegion.qnt`), each with a before model, and `src/formal/conformance.test.ts`
replays the traces in `formal/traces/` against the code. After changing a model run
`./specify trace export`, and after changing links or properties run `./specify lock`; commit both.
CI runs the gate on the repository root and on `examples/counter`.

<!-- specify:begin:formal-workflow -->

## Formal properties (Specify)

Use `./specify capabilities` and `./specify guide` for current commands and examples. Run
`./specify discover` to inventory existing evidence and `./specify status` to choose one gap. Run
`./specify investigate --deep` to examine a suspected bug. Confirm intent, reproduce the
counterexample through a production caller and keep a passing control. Preview
`./specify capture --input finding.json` before writing a proposal. Review changed paths with
`./specify drift`.

For an offline HTML walkthrough, run `./specify investigate --walkthrough --deep`. Trace one user
action through requirements, callers and counterexamples. Cite sources, distinguish declared checks
from results and flag evidence gaps.

Use `./specify guide --workflow design` to review contrasting examples, decisions and open
questions. Save Markdown drafts with `./specify design --area <area> --change <name> --save`.
Propose them for review before accepting an agreed revision with its decision source.

Review inferred properties with the owner. Update OpenSpec requirements before changing behavior.
Use `./specify impact --base origin/main` with the project's target branch to find affected
requirements. Link production callers with `Implementation:`, native harnesses with `Test-source:`,
imported contracts with `Dependency:` and tests with `Verify: test`. Attach checked `Evidence:` for
`conform`, `refine` or `mutate`. Include a matching OpenSpec delta in the same diff when changing
intent, selectors, bounds or bindings. Explain any `Formal: none` waiver. For positive Quint
properties include a negative case with `expect=fails`. Distinguish observed results from
hypothetical counterexamples. Run native tests to refresh reports. Regenerate configured receipts
with `./specify receipt` after fresh runs.

Run `./specify gate` before finishing. Review link changes before refreshing the lock. Report proof
scope, model checks, implementation tests and remaining gaps separately. Use `./specify doctor` to
check installation drift.

<!-- specify:end:formal-workflow -->
