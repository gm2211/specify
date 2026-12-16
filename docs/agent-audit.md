# Advisory agent audits

Use `specify audit` to prepare a review of the gap between an OpenSpec requirement, its formal
links, and source code. It reads the project locally and writes a handoff to stdout. It completes
when the handoff has been prepared. Run `specify gate` separately for gate results.

```sh
specify audit --root . --format markdown
specify audit --root . --requirement 'capability/Requirement title' --file src/example.ts
```

Use `--requirement` to select the exact OpenSpec ID printed in the unfiltered report. The report
includes the requirement prose and scenarios, the matching `Formal:` and `Verify:` references,
waivers, and SHA-256 fingerprints for readable input files. The source path is relative to `--root`.
A hash describes the actual working-tree bytes, including a file with local changes. The handoff
includes its available files and records unresolved linked artifacts.

## Independent English round trip

Give the first reviewer the named declaration or property and the definitions needed to understand
it. Preserve the formal language, options, and scope. Keep the requirement and any revealing
comments out of that review. Ask for a literal description of what it guarantees, under what
assumptions, and for which cases. A separate reviewer then compares that account to the original
requirement and its scenarios. Record omitted cases, stronger assumptions, weak outcomes, and
vacuity against the source locations and hashes. Treat expected-failure links as negative controls.
A check passing and the two readings agreeing are distinct observations.

## ClaimCheck for Dafny

The published ClaimCheck file-mode CLI consumes a JSON array of `{requirement, lemmaName}` objects
and extracts named declarations from the supplied `.dfy` file. Review the mapping and the named
lemma before starting ClaimCheck. Its two model passes can send the selected lemma and requirement
to the caller-configured provider. Supply a file with a unique unqualified declaration name and keep
the original requirement out of its comments. Specify prepares the mapping locally. The caller runs
ClaimCheck and reviews the resulting `confirmed`, `disputed`, or error entries as advisory findings.
Dafny verification is a separate operation.
[ClaimCheck CLI and backends](https://github.com/metareflection/claimcheck)

The bundled sample pairs a full clamp requirement with a Dafny lemma that covers only the lower
bound. Run from this repository with ClaimCheck already installed.

```sh
./specify audit --root examples/audit \
  --requirement 'clamp/Clamp preserves the range' \
  --file formal/Clamp.dfy --lemma LowerBound \
  --format json --fields claimcheck.mapping > claimcheck-mapping.json

claimcheck --mapping claimcheck-mapping.json --dfy examples/audit/formal/Clamp.dfy --json
```

Use the independent review steps above for linked Quint, Lean, Verus, and AEL artifacts.

## Meta code-proof

Give the generated Markdown brief to an agent with Meta's `code-proof` skill installed. Use Breeze
for a few functions and select `wp` for sequential source or `sc` for sequentially consistent
concurrency. Use Flight for a call graph, shared state, or a protocol that needs a tested language
semantics and an approved property. The brief includes the selected lane and preflight arguments
once it has the required source scope and choices. Follow the upstream preflight and lane rules.
[Meta code-proof agent skill](https://github.com/facebookresearch/code-proof/tree/main/skills/code-proof)

```sh
./specify audit --root examples/audit \
  --requirement 'clamp/Clamp preserves the range' \
  --file clamp.mjs --lane breeze --semantics wp \
  --fields codeProof.prompt --format text
```

For a native replay in the sample, the following command imports only the bundled pure function. The
scenario expects `10` for the lawful input `11`. The sample prints `11` because it omits the upper
clamp.

```sh
node --input-type=module -e 'import { clamp } from "./examples/audit/clamp.mjs"; console.log(clamp(11))'
```

A full Breeze report records the encoding, approximations, theorem or model counterexample, and
correspondence evidence. A Flight report also records translator, pinned semantics, and toolchain
provenance. Confirm a source defect only after a lawful witness produces the violation on the
unchanged original source in an authorized isolated harness, subject to the lane's replay rules. If
the replay cannot be completed, record what was observed and what remains open.

## Reviewing Specify itself

```sh
./specify audit --requirement 'formal-check/Report and exit status' \
  --file src/formal/verdict.rs --lane breeze --semantics wp --format markdown

dafny verify formal/Verdict.dfy
./specify audit --requirement 'formal-check/Report and exit status' \
  --file formal/Verdict.dfy --lemma RunAcceptance --format json --fields claimcheck.mapping
```

The Dafny lemma covers the numeric acceptance rule under a count constraint. The full requirement
also covers output formatting, tool filtering and missing links. A reviewer should flag those
omissions. The Verus link, Lean challenge, witness and trace tests each supply separate evidence.
