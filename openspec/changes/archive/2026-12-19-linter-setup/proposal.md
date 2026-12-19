# Linter setup

Make it clear when a project's languages lack linters. Discovery and assessment report each
production language as missing, configured or enforced, rank missing and unenforced linters first
and name a setup step. Agent instructions tell agents to set linters up and read their output.
Specify does not run linters or score code.

The new `src/workflow/linters.rs` joins the verification component in `.ael/system.k` next to
`src/workflow/inventory.rs`.
