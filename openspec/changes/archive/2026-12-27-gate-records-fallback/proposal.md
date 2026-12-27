# Gate records under a read-only repository

A linked worktree in a sandbox that lets only the worktree be written could not record gate runs:
the notes and the record file live in the Git common directory. The gate warned and kept nothing, so
those runs were missing from `gate-stats`.

- The record now waits in the worktree's Git directory, the user's cache or the worktree.
- The next run that can write the common directory, or `gate-stats`, moves it into the notes.

The Cargo.lock dependency binding changes with the version bump to 0.15.3. Behavior bound by Native
Rust implementation is otherwise unchanged.
