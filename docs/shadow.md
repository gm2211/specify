# Replay a verification decision

Run this experiment from a Specify checkout or the extracted release package.

```sh
bin/specify shadow --policy-file examples/shadow/policy.json --input examples/shadow/run.json
```

The sample expects a withdrawal to leave the balance unchanged on denial or overdraft. The caller
depends on the balance claim. Both pass in the [simulated run](../examples/shadow/run.json). In a
copy of that file, change the first control's `kind` to `timeout` and replay with `--input` pointing
to the copy. The balance claim becomes inconclusive with reason `control`. The caller becomes
inconclusive with reason `premise`.

Exit 0 means replay completed, including a simulated violation. Invalid input exits 10. Inspect
`status`, `claims[].scope` and `claims[].reason`. Every report carries `mode: shadow`,
`trust: simulated` and `proofCredit: false`. Keep using `specify gate` for project decisions. Shadow
reads two local files. It never runs commands from either file.

## Version 1 inputs

- Keep the [policy](../examples/shadow/policy.json) separate from observations. Give one requirement
  a versioned ID and a nonempty list of unique claims. Each pins a target, property, callers, input
  domain, semantics, tool, options, build, dependencies, harness, required premises and negative
  control. The pilot models `kani@<pin>` with `exhaustive` and `verus@<pin>` with `deductive`. Pins
  in examples are illustrative. Keep `trust` empty. Unchecked exemptions are unsupported.
- Supply one observation per claim with the exact policy entry, tree and run ID. The fixture
  describes isolation, coverage, reachability, domain checks, caller discovery, unwinding,
  contradictory witnesses and a replay command. Only a production subject with status `proved` can
  satisfy a claim. Exhaustive checks require successful unwinding. All-caller scope requires a
  complete inventory. A named scope covers only listed callers.
- The original must pass and an isolated negative control must yield a counterexample for the named
  property and mutation. A solver failing to prove a postcondition alone cannot supply this witness.
  Premises must be satisfied for identical domains, semantics, builds and dependencies. Cycles
  remain inconclusive.
- A bound counterexample yields `violated`. Otherwise any unresolved claim yields `inconclusive`.
  Only all satisfied claims yield `satisfied`. Duplicate or unexpected observations invalidate the
  inventory. Unknown fields are rejected.

## Admission blockers

A run may carry `provenance` and each observation a `binding`. Every claim then reports
`admission.eligible` and `admission.blockers`. Blockers are `provenance`, `output` (tool output not
isolated from project writes), `protected` (observations not from a protected per-property store),
`assumptions` (not all discharged), `corpus` (locked-control, mutation and repair corpus incomplete),
`binding` (observation digests for tree, dependency closure, toolchain and caller inventory differ
from the run's) and `decision` (claim not satisfied). The top-level `admission.creditEnabled` is
always false: no proof path is enabled until the corpus passes. Rust with Kani and Verus is the
first pilot. CrossHair (search only) and Nagini (needs checked translation) stay unsupported and
advisory, and the policy is rejected.

## Evidence limits

Local users control both files. They can fabricate any observation, including isolation. No fixture
authenticates a run, discovers callers, checks code equivalence or establishes a real proof. The CLI
replays decisions on those facts. No live backend earns credit here.

Current Verus integration checks whole-crate totals. LemmaScript checks translated Dafny results.
Neither summary alone establishes the exact checked production caller and its obligations. JUnit and
TAP reports and drift receipts remain separate evidence. Live admission requires a protected policy,
immutable build inputs, independent result capture, justified toolchain differences and individual
property binding. A translated proof also needs checked agreement with production semantics.

Run `npm test` for the frozen scenarios through the native and packaged commands. The cases exercise
decision logic using synthetic observations. They measure no prover's ability to detect bugs.
