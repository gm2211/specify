# Detect stale test reports

An evidence receipt records the files present when the native test job finished. Enable it in
`formal/specify.json` alongside the project's report paths.

```json
{
  "policy": "strict",
  "testReports": ["reports/results.tap"],
  "receipt": "reports/receipt.json"
}
```

Run the project's tests and evidence adapters in a clean checkout. Once they have succeeded, capture
the receipt **in that same job**, before publishing reports to another job.

```sh
./specify receipt > reports/receipt.json
./specify gate
```

For a separate gate job, transfer the receipt alongside the original reports. Use the same checkout
and report paths. When a file changes, rerun the native jobs before generating a fresh receipt.

The receipt includes the selected test report paths and SHA-256 digests of the following files.

- `formal/specify.json` and `formal/specify.lock`
- The configured test reports
- Every `spec.md` under the main specs and active changes, including removal-only deltas
- Each `Implementation:`, `Test-source:` and `Dependency:` file and both files in each `Evidence:`
  link

Use project-relative file paths with forward slashes. Symlinks must resolve inside the project. The
gate rebuilds this inventory from the checkout. Missing, extra or changed files invalidate the
receipt. Changing the selection of test reports also invalidates it.

A receipt detects changes after capture. It cannot establish which program produced a report,
whether the job ran, or whether a requirement names every dependency. Keep receipt generation in a
trusted job and review the file links when production behavior changes.
