---
name: specify-formal-properties
description:
  Link Quint, Lean, LemmaScript, Verus and AEL checks for OpenSpec requirements with Specify. Use
  for feature design, bug investigation and adoption, or when a requirement involves state,
  concurrency, retries, ordering, permissions or liveness and should be model-checked, or when
  adding, changing or debugging a `Formal:` link or a `specify formal check` failure.
---

# Formal properties for OpenSpec requirements

Specify links formal models to OpenSpec requirements and runs them. Requirements live in
`openspec/specs/<capability>/spec.md`; models and proofs live in `formal/`. Keep model, theorem,
Rust contract and architecture evidence separate. A passing check covers only its stated scope. Your
job is to make the model faithful, make the property non-vacuous, and tie the model to the code.

## Before implementation

- Start with `specify guide --workflow adopt` in unfamiliar projects. Choose `design`,
  `investigate`, `develop` or `reconcile` for the task at hand.
- For feature discussions, show one plain rule and contrasting examples per decision. Keep
  assumptions and open questions separate. Use `specify design --area <area> --change <name> --save`
  with Markdown on stdin. Add `--propose` for review. Accept only agreed behavior with
  `--accept <revision> --decision <quote-or-reference>`. Check the delta against production paths.
  For bug investigations run `specify guide`, then `specify investigate --deep`, optionally with
  `--area` or `--base`. Treat observations as hypotheses. Trace the production caller, reproduce a
  counterexample and a passing control, then preview `specify capture --input finding.json`. Confirm
  the English rule and formal assumptions independently. Use `specify status --change <id>` for
  reported tests and `specify drift` to review changes after acceptance.
- For a system walkthrough, run `specify investigate --walkthrough --deep --format json`. Follow the
  brief to author one offline HTML file. Read the production caller and tests, explain design
  choices through one user action, and pair each important property with a counterexample. Cite
  sources, label inferred intent and evidence limits, and open the file to check readability before
  handoff.

- Run `specify impact --base origin/main` to find affected requirements. Bind callers with
  `Implementation:`, native harnesses with `Test-source:` and imported contracts with `Dependency:`.
  Review `discover` candidates against independent intent. Attach checked `Evidence:` lines for
  `conform`, `refine` or `mutate`. Regenerate configured receipts after fresh native runs. Change
  intent, selectors, bounds or bindings through a matching OpenSpec delta in the same diff.

## 1. Decide whether a requirement needs a model

Model a requirement when bugs would come from interleavings or long histories: state machines,
retries and timeouts, locks and leases, queues, permissions that change over time, "eventually"
promises. Skip pure input/output behavior; ordinary tests cover it better.

Pick the tool:

| Need                                                      | Tool                      | Link                                             |
| --------------------------------------------------------- | ------------------------- | ------------------------------------------------ |
| Something bad never happens (safety)                      | Quint invariant           | `- Formal: quint formal/x.qnt safe`              |
| Something good eventually happens (liveness)              | Quint temporal + fairness | `- Formal: quint formal/x.qnt progress temporal` |
| A property of a function or data structure for all inputs | Lean theorem              | `- Formal: lean formal/X.lean X.theorem`         |
| Contracts on executable Rust in a standalone library      | Verus                     | `- Formal: verus src/library.rs`                 |
| Contracts on standalone TypeScript functions              | LemmaScript and Dafny     | `- Formal: lemmascript src/policy.ts`            |
| Declared source architecture                              | AEL                       | `- Formal: ael .ael`                             |

Choose only applicable tools. Projects in any language can link models and JUnit or TAP reports.
Verus covers the contracts it checks. AEL checks bound architecture. Neither guarantees that every
caller respects a requirement. Review the contracts and test the integration.

## 2. Write the Quint model

- Start from the requirement text and its scenarios. List every assumption the model makes in a
  comment at the top (bounds, which actors exist, what the environment may do).
- Keep state finite: small constants (`pure val MAX = 3`), bounded sets. TLC, the default backend,
  explores every reachable state and must terminate.
- Model the environment's freedom honestly: crashes, duplicate or reordered messages, an attacker's
  actions. A model that leaves them out proves less than it appears to.
- One action per real operation, combined in `step` with `any { ... }`.
- Invariants are `val`; temporal properties are `temporal` and almost always need fairness:
  `temporal progress = weakFair(step, vars) implies eventually(done)`. Without fairness, stuttering
  forever is a legal behavior and every "eventually" fails.

## 3. Make the property non-vacuous

A property that can never fail passes every check. For each property that must hold, keep a "before"
model that must fail:

- If you are fixing a bug, model the old behavior in a second module (e.g. `CounterBefore`) and link
  it with `expect=fails`. This proves the property catches the bug.
- Otherwise, add a module with one deliberate mutation (drop a guard, skip a step) and link it with
  `expect=fails`.

```markdown
### Requirement: Resumed worker works again

...

- Formal: quint formal/snooze.qnt eventuallyWorking temporal main=Snooze
- Formal: quint formal/snooze.qnt eventuallyWorking temporal main=SnoozeBefore expect=fails
```

Never flip `expect`, weaken a property, or shrink constants just to make a check pass. If a check
fails, either the model or the code is wrong; find out which.

## 4. Link and run

- One list item per link, under the `### Requirement:` it encodes. Plain consecutive lines get
  joined by Markdown formatters, and Specify rejects joined links.
- Options: `invariant|temporal`, `expect=holds|fails`, `backend=tlc|apalache` (Apalache needs
  `max-steps=N`), `mode=simulate max-steps=N samples=N seed=N` for quick random traces,
  `main=<module>`.
- Run `specify formal check --format text --tool quint` while iterating on one model, and
  `specify gate --format text` before finishing. The gate also checks every active OpenSpec change's
  delta specs.
- A requirement that should not be modeled gets `- Formal: none (<reason>)`. Under the strict policy
  a requirement with neither a link nor a waiver fails the gate.
- Read a counterexample from the trace Quint prints: it is a sequence of states leading to the
  violation. Explain it in plain words before changing anything.

## 5. Tie the model to the code

The model and the code drift unless a test pins them together, and the gate requires it:

1. Run `specify trace export`. It writes ITF traces of each model under `formal/traces/<module>/`
   (JSON: `states` is a list of variable assignments; sets are `{"#set": [...]}`, tuples
   `{"#tup": [...]}`, big integers `{"#bigint": "3"}`). Commit them.
2. Add a conformance test to the project's normal test suite that reads every state of every trace
   and asserts the real implementation agrees with it. Put the requirement id in the test name.
3. Link it under the requirement: `- Verify: test <requirement id>`.
4. Make the test run write a JUnit or TAP report at a path listed in `testReports` in
   `formal/specify.json`. Specify reads the report; it does not run the tests.

## 6. Lock, and never weaken silently

After adding or changing links or properties, run `specify lock` and commit `formal/specify.lock`.
The gate compares it with the base branch. Removing a link, replacing links with a waiver, flipping
`expect`, or editing a linked property fails unless an OpenSpec change proposal names that
requirement in its delta specs. If a property really must change, write the proposal first.

## 7. Lean theorems

- State the theorem with explicit premises; keep it public and fully qualified.
- `sorry` and custom axioms fail the check; `propext`, `Classical.choice` and `Quot.sound` are
  allowed.
- For a Lake project, run `lake build` first and then `lake env specify formal check --tool lean`.

- For standalone files, add `challenge=formal/Approved.lean witness=X.exists_valid`. Review the
  challenge and ensure the witness exercises the intended premise. Lake Comparator runs with Linux
  bubblewrap by default. Preserve sandboxing for untrusted files.
- For ordinary Lean links, the lock covers the whole source file. Review imported definitions
  separately.

## 8. Review the claim and test the caller

- Use `specify audit --requirement 'capability/Title' --file path --format markdown`. Give a fresh
  reviewer only the formal claim and definitions. Compare their reading to the original prose
  separately. For a Dafny file add `--lemma Name --format json --fields claimcheck.mapping` to
  prepare a ClaimCheck mapping. Check provider scope before sharing code.
- For Meta code-proof use `--lane breeze --semantics wp` for sequential functions, `sc` for
  sequential consistency or `--lane flight` for a call graph. Follow the installed skill's
  preflight. Replay candidate counterexamples on unchanged source. Keep advisory work separate from
  gate results.
- For a standalone Rust file add `mutation=formal/guard.json` with a unique literal `from` and
  replacement `to`. Require the original to verify and the mutant to fail verification. Use Quint
  Connect or native tests to exercise how callers use results. Link JUnit or TAP reports under
  `Verify:`.
