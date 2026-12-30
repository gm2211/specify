# Tests count under strict

Strict needed a `Formal:` link or a `Formal: none` waiver on every requirement, and new waivers need
a reviewer's approval. Large projects have hundreds of requirements that already have passing tests,
so strict asked for hundreds of models or approved waivers. Giulio decided that tests count.

- A requirement with a `Verify: test` link is covered under strict. The gate still checks that the
  test passes.
- `Invariant: yes` under a requirement marks a property that also needs a `Formal:` link, or a
  reviewed waiver while the model is missing. Removing the marker is a lock weakening.
- A waiver beside a `Verify: test` on a requirement that is not an invariant is redundant. The gate
  warns and lists it under `redundantWaivers`, and `converge` lists a `redundant-waivers` advisory.
  Deleting the waiver needs no approval.
- The coverage rule is a Verus-checked function in `src/formal/policy.rs`, which the Coverage policy
  requirement now links instead of a waiver.

The Cargo.lock dependency binding changes with the version bump to 0.16.0. Behavior bound by Native
Rust implementation is otherwise unchanged.

Adding the two functions changes `src/formal/policy.rs`, which adoption/Incremental coverage also
links, and the `src/verdict.rs` re-export that formal-check/Expected outcomes depends on. Their
behavior is unchanged.
