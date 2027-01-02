# Explain tool failures, notice project rules and keep Python projects in the control

Three problems found while adopting 0.16.1.

- A model that Quint rejected, or a Quint wrapper pointing at a missing program, both read "Quint
  returned an unrecognized result". LemmaScript's "could not inspect the linked source" hid its
  error too. Messages now quote the tool's error, and say when the tool itself is broken.
- The installer went on after a failed `npm install` and wrote a wrapper to a program that was never
  installed, and `--check` and `doctor` accepted it. Installers now stop at the first failure, and
  both report a broken wrapper.
- `converge` listed `project-rules:<language>` without looking for rules. It now recognizes tested
  rules in an enforced linter, or a rule recorded as `staticRule`.
- The negative control copied the project without `pyproject.toml`, so AEL could not resolve sibling
  Python imports and accepted the forbidden one. The copy now keeps it, and `pnpm-workspace.yaml`
  and `.ignore`, which AEL also reads.

The Cargo.lock dependency binding changes with the version bump to 0.16.3.
