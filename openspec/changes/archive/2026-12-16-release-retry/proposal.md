# Release retry

Re-run a failed release automatically when a job was cancelled before it ran, as happened twice for
the macOS arm64 build of 0.13.11 when no hosted runner picked it up. Stop after the third attempt
and never retry real build failures.
