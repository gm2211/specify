# Boundary lint export

Export the forbidden dependencies modeled in `.ael` as native rules for ESLint
(`import/no-restricted-paths` zones), golangci-lint depguard and Python import-linter, so editors
and the project's own lint run report a boundary break before the gate does. A new
`architecture.lintExports` setting makes the gate report exports that drifted from `.ael`. Rust
stays on AEL because Clippy configuration cannot express in-crate module boundaries.

`src/architecture/**` joins the verification component in `.ael/system.k`, and `Cargo.lock` records
the version bump.
