# Static rule choice

Each `new` or `changed` decision in a change review records `staticRule`: the project lint rule file
that enforces the requirement, or `none` when a linter is not a good fit, with a reason. Review and
the gate reject a missing choice, a reason under three words or a named file that does not exist.
The template adds an empty `staticRule` to rows that may record a new or changed contract, and a
trusted reviewer returns the same field. Whether the rule matches the requirement stays with the
reviewer.

`Cargo.lock` records the version bump.
