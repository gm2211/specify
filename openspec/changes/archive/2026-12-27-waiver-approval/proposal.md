# Waivers need approval

`Formal: none (reason)` excused a requirement from modeling, and any agent could add one in its own
pull request. Nothing read the reason.

- A new or changed waiver fails the gate until a reviewer in `waivers.approvers`, read from the
  target branch, approves the pull request. A waiver the target already carries stays approved.
- The reusable workflow reads the reviews in a job that runs no project code, and the pull request
  comment lists every waiver with its approval.
- `converge` reports unapproved waivers.

Projects with no approver configured cannot add waivers through a passing gate. Callers in private
repositories grant `pull-requests: read`.

The Cargo.lock dependency binding changes with the version bump to 0.15.2. Behavior bound by Native
Rust implementation is otherwise unchanged.
