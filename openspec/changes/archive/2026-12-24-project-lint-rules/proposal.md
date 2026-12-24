# Project properties as lint rules

Guide agents to encode a project's own structural properties, beyond common per-language rules, as
AST-based lint rules in the linter the project already runs. `assess` and `discover` name the
mechanism for each production language (for example Clippy `disallowed-methods` or a Dylint library
for Rust, a go/analysis analyzer for Go, ast-grep or Semgrep for any language). The installed agent
instructions, the skill, the `implement` guide and the adoption guide say when to write such a rule
and how to test it. Specify still does not run linters or read their output, and lint rules are not
requirement evidence.

`Cargo.lock` records the version bump.
