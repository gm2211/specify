# Gate run records

Nobody could say how often the gate fails, or why, across machines. CI ran it for one project, local
runs left nothing behind, and the only statistics lived in a file on one computer.

- Every `specify gate` run adds a compact record to a Git note on `HEAD` and to a local file.
- `--push-records` or `gate.pushRecords` shares the notes through `origin`, merging concurrent
  pushes.
- `specify gate-stats` reports pass rate, failure reasons and wall time by week and host.
- The reusable workflow pushes records from a job that runs no project code.

The Cargo.lock dependency binding changes with the version bump to 0.15.0. Behavior bound by Native
Rust implementation is otherwise unchanged.
