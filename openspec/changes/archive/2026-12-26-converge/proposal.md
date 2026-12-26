# Converge

`specify converge` brings a project to the running release's guidance in one repeatable step. It
upgrades managed files and the version pin, adds configuration defaults such as `reviewRecords`, and
lists what needs an agent's judgment as a checklist with stable IDs and next commands: adoption,
legacy `.spec` contracts, unbound surfaces, linters, architecture, boundary exports, verification
tools, workflow pins and review records. It exits 0 only when nothing remains, and a second run
changes nothing. New installations start with `reviewRecords` set to `openspec/reviews`. Specify
moves its own review record into that folder.

`Cargo.lock` records the version bump.

`.ael/system.k` assigns `src/actions/converge.rs` to the CLI component, which may depend on both
setup and verification. The review folder default lives in setup so setup does not depend on the
CLI.
