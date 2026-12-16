# Formal models

Choose checks for the requirements in `openspec/specs/`. Link each one from the requirement it
encodes, one list item per check:

    - Formal: quint formal/example.qnt someInvariant
    - Formal: quint formal/example.qnt eventuallyDone temporal expect=holds
    - Formal: quint formal/example_before.qnt eventuallyDone temporal expect=fails
    - Formal: lean formal/Example.lean Example.someTheorem
    - Formal: lean formal/Proof.lean P.valid challenge=formal/Approved.lean witness=P.exists_valid
    - Formal: lemmascript src/policy.ts
    - Formal: verus src/library.rs
    - Formal: verus src/library.rs mutation=formal/guard.json
    - Formal: ael .ael
    - Formal: none (pure input/output, covered by tests)
    - Verify: test <name of the conformance test>

Any implementation language can use OpenSpec and JUnit or TAP. Only link tools that apply. Verus
checks contracts in a Rust library. AEL checks declared architectural boundaries. LemmaScript checks
standalone TypeScript contracts through Dafny. Select an independent Lean challenge and witness for
claims whose assumptions could be empty. Mutation recipes replace a unique string (from) with
another (to) in a temporary copy.

`specify.json` sets the gate policy (`strict` or `warn`) and the test reports to read.
`specify.lock` records every link; update it with `specify lock` and commit it. Run `specify gate`
from the project root.
