# Warn reports changed recorded gaps

Under `warn`, a change to a file bound to a requirement with recorded coverage debt closed the gate
with "New or changed coverage gap", although the policy reports the debt itself as a warning.

- `warn` now lists such a gap as `Changed coverage gap` among the warnings and does not fail on it.
- `incremental`, `strict`, new gaps, unbound sources, lock and weakening checks and waiver approval
  are unchanged.

The Cargo.lock dependency binding changes with the version bump to 0.15.4. Behavior bound by Native
Rust implementation is otherwise unchanged.
