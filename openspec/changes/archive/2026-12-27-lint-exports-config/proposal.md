# Accept architecture.lintExports in the configuration

The configuration check allowed only `required`, `tool`, `requireNegativeControl`,
`allowCoverageRegression` and `waiver` under `architecture`, so every `lintExports` value, including
`[]` and the documented examples, failed with "invalid architecture.lintExports". `converge` kept
listing `boundaries-export` and the gate never checked exported boundary files for drift.

- `architecture.lintExports` now loads when it is a list of `{ "linter", "path" }` entries with a
  supported linter and a project-relative path.
- Other values fail with the expected shape.

The Cargo.lock dependency binding changes with the version bump to 0.15.5. Behavior bound by Native
Rust implementation is otherwise unchanged.
