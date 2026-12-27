# Gate run records

Every `specify gate` run keeps one compact record, so you can see how often the gate fails and why.
This covers local runs, hooks and CI. `specify verify` records too. The gate probes that `converge`
runs do not.

## What a record holds

One JSON line with these fields. Empty fields are left out.

- `time`, a unique `id`, `commit`, `branch`, `project` (the folder within the repository), `ci` and
  `hook`
- `host`, a hash of the host name, never the name itself
- `version`, `policy`, `pass` and `ms` (wall time)
- `partial`, the flags that skipped work (`changed`, `skip-verify`, `tool`)
- `failures`, a list of reason `code`s with the requirement `id` when there is one

Failure messages, tool output and file contents are never recorded. Branch names and requirement IDs
are, so anyone who can read the repository can read them once pushed.

## Where records are stored

- A Git note on the commit under `refs/notes/specify-gate`. Several runs on one commit all stay.
- `specify-gate.jsonl` in the Git common directory, shared by all worktrees, as a fallback.

A run outside a Git repository is not recorded. If a record cannot be written or pushed, the gate
warns and its verdict and exit code stay the same.

### Read-only common directory

A sandbox that lets only a linked worktree be written leaves the Git common directory read-only. The
record then waits in the first of these that takes it:

1. `specify-gate.jsonl` in the worktree's own Git directory,
2. a file per repository in `$XDG_CACHE_HOME/specify`, or `~/Library/Caches/specify` on macOS and
   `~/.cache/specify` elsewhere,
3. `.specify/cache/specify-gate.jsonl` in the worktree, which Git ignores.

The next gate run that can write the common directory, or `gate-stats`, appends the waiting records
of every worktree to the notes and empties the files. A record is never counted twice. Records in
the third place are lost if the worktree is removed before they are collected.

## Turn on sharing

Records stay on the machine until pushed. Push after one run, or set it for every run in
`formal/specify.json`.

```sh
specify gate --push-records
```

```json
{ "gate": { "pushRecords": true } }
```

The push fetches the remote notes, merges them with `git notes merge -s cat_sort_uniq` and pushes
`refs/notes/specify-gate` to `origin`, retrying if another machine pushed first. It skips Git hooks.
Releases before 0.15.1 reject the `gate` key, so update the project's pinned version first.

To have `git fetch` bring notes in without overwriting unpushed ones, run this once per clone.

```sh
git config --add remote.origin.fetch '+refs/notes/specify-gate*:refs/notes/remotes/origin/specify-gate*'
```

## CI

The reusable workflow pushes records from a separate `records` job, which runs no project code. The
job that runs the gate keeps a read-only token. Grant write access on the calling job.

```yaml
jobs:
  formal:
    permissions:
      contents: write
    uses: gm2211/specify/.github/workflows/formal.yml@v0.15.1
```

Without that grant, including on pull requests from forks, the records job logs one line and passes.
Set `push-records: false` to turn it off.

## Read the numbers

```sh
specify gate-stats
specify gate-stats --since 2026-01-01 --json
```

`gate-stats` fetches the notes and reports the pass rate, failing runs by reason and by check, and
p50 and p95 wall time, overall, by week (starting Monday, UTC) and by host hash. Records are not
authenticated, so treat them as operational data rather than evidence.

## Opt out

Set `SPECIFY_GATE_RECORD=0`, or commit this to `formal/specify.json`.

```json
{ "gate": { "record": false } }
```

The environment variable wins over the file. `SPECIFY_GATE_PUSH_RECORDS` overrides `pushRecords` the
same way.
