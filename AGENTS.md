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

OpenSpec (`openspec/`) holds the requirements. Specify runs the checks linked to them and gates the
work on the result.

- Start with `specify guide --workflow adopt` in unfamiliar projects. Choose `design`,
  `investigate`, `develop` or `reconcile` for the task at hand.
- For feature discussions, show one plain rule and contrasting examples per decision. Keep
  assumptions and open questions separate. Use `specify design --area <area> --change <name> --save`
  with Markdown on stdin. Add `--propose` for review. Accept only agreed behavior with
  `--accept <revision> --decision <quote-or-reference>`. Check the delta against production paths.
- Run `./specify guide` and `./specify investigate --deep` to investigate behavior. Confirm intent,
  reproduce through the caller and keep a passing control. Preview
  `./specify capture --input finding.json` before writing a proposal. Use `./specify drift` to
  review changed paths.
- For an HTML walkthrough, run `./specify investigate --walkthrough --deep`. Use the brief to write
  one offline HTML file. Trace a real user action through design choices, requirements, callers and
  counterexamples. Cite sources, distinguish declared checks from results, and flag gaps.
- Link a model under the `### Requirement:` it encodes, one list item per check (formatters join
  plain lines):
  - `- Formal: quint formal/<model>.qnt <property> [invariant|temporal] [expect=holds|fails] [backend=tlc|apalache] [main=<module>]`
  - `- Formal: lean formal/<File>.lean <Namespace.theorem>`
  - `- Formal: lean formal/P.lean P.valid challenge=formal/Approved.lean witness=P.example` compares
    standalone proofs and a witness with a reviewed challenge.
  - `- Formal: lemmascript src/policy.ts` checks standalone TypeScript contracts via Dafny.
  - `- Formal: verus src/lib.rs mutation=formal/guard.json` checks a single replacement after
    verifying the original.
  - `- Formal: verus <source.rs>` checks a standalone Rust library with Verus contracts.
  - `- Formal: ael .ael` checks project architecture with AEL in strict mode.
  - `- Formal: none (<reason>)` waives a requirement that should not be modeled, such as pure
    input/output behavior.
- Paths are relative to the project root. Keep models and proofs in `formal/`.
- For every Quint property that must hold, link the same property on a "before" model or mutation
  with `expect=fails`, so a property that can never fail is caught.
- Write liveness as a temporal property with fairness (`weakFair`). TLC is the default backend and
  explores every reachable state within the model's constants; `backend=apalache` is bounded by
  `max-steps`.
- Tie each model to the code: write a conformance test that replays the traces from
  `./specify trace export` against the implementation, and name it under the requirement with
  `- Verify: test <test name>`. Specify reads the test reports listed in `formal/specify.json`; it
  does not run tests.
- Run `./specify gate` before finishing. Under the `strict` policy it fails when a check differs
  from its expectation, a requirement has neither a link nor a waiver, a Quint property has no
  `expect=fails` link, a `Verify:` test is missing or red, or `formal/specify.lock` is out of date.
- After changing links or properties, run `./specify lock` and commit `formal/specify.lock`.
  Removing a link, flipping `expect` or editing a linked property needs an OpenSpec change proposal
  that names the requirement; never do it just to make a check pass.
- Run `specify impact --base origin/main` to find affected requirements. Bind callers with
  `Implementation:`, native harnesses with `Test-source:` and imported contracts with `Dependency:`.
  Review `discover` candidates against independent intent. Attach checked `Evidence:` lines for
  `conform`, `refine` or `mutate`. Regenerate configured receipts after fresh native runs. Change
  intent, selectors, bounds or bindings through a matching OpenSpec delta in the same diff.
- Use `specify audit` for independent claim review or a Meta code-proof handoff. Replay findings in
  native tests. Keep advisory output separate from gate evidence.
- Use any application language. Report model results, checked Rust and TypeScript contracts, static
boundaries and tests separately. None certifies the application as a whole.
<!-- specify:end:formal-workflow -->
