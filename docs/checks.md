# Maintainer checks

Run `npm ci` and `npm run check` from the repository root. The full check needs Node 22.13+, Rust
1.99.1 with Clippy and rustfmt, ShellCheck, Quint 0.33.1, Java 21, Lean with Lake, Verus, AEL,
LemmaScript and Dafny. See [CI tool versions](../.github/workflows/formal.yml) and
[Lean sandbox requirements](formal.md#approved-lean-claims). Fetch `origin/main` first or set
`SPECIFY_BASE` to a local base ref. Tool and dependency downloads can require network access.

Local checks and GitHub Actions both run `npm run check:core`. It runs quality checks, verifies the
native Rust build and Dafny lemma, writes fresh JUnit and Rust replay reports, validates OpenSpec
and runs both README demos. It captures CLI observations, finite cases, mutation results and an
evidence receipt. Local checks use the targets in `scripts/check-gates.mjs`. README lint compares
them with the checked-in workflows. No Actions service, token or artifact download is required. Both
gates run uncached and write Markdown tables to `reports/gate-self.md` and
`reports/formal-example.md`. Either failure fails the command.

## Without GitHub Actions

Run `SPECIFY_BASE=main npm run check` before pushing from a clean checkout when your target is a
local branch named `main`. Use the actual target commit for other branches. Share the tables and
fresh reports with reviewers. The quick pre-push hook skips reports and tolerates missing tools. For
optional live agent trials see [agent evaluations](agent-evals.md).

Run `npm run pack:local` from the tested checkout. It builds a release for the current host, checks
both entry points and writes the tarball and `SHA256SUMS` under `dist/local/<OS>-<architecture>/`.
From that directory, verify against the trusted checksum and install locally with
`shasum -a 256 -c SHA256SUMS` then `npm install --global ./specify-<version>.tgz`. Repeat on each
supported host for local distribution. Keep host packages separate.

The pinned project launcher normally downloads a GitHub release on first use. To use a trusted
matching host package instead, seed a fresh cache from the package directory before running the
launcher. Keep this cache setting for hooks and agent sessions too.

```sh
export XDG_CACHE_HOME="$(mktemp -d)"
version=$(specify --version)
dest="$XDG_CACHE_HOME/gm2211/specify/$version"
mkdir -p "$dest"
tar -xzf "specify-$version.tgz" -C "$dest"
```

GitHub release publishing and PR comments are optional hosting integrations.

## Reviewing README changes

Run `npm run lint:readme` for fast feedback. It also runs in `npm run quality` and the repository
pre-push hook. For branch pushes the hook checks a temporary snapshot of the outgoing commit, so
uncommitted edits cannot hide stale documentation. Limit each paragraph to 65 words and each code
block to 12 lines. Keep a single title and use headings in order. Use descriptive alt text. Preview
the rendered page on a narrow screen and a desktop. Check that labels and outcomes are legible
without relying on color.

For user-visible changes, compare the README with the affected requirements. Confirm that the
English promise, the cases tested and the remaining gaps agree. A lint pass cannot judge intent or
readability.

If demo output changes, run `node demo.mjs` and `node demo.mjs --bug` from `examples/snooze`.
Capture both terminals, including the commands. Compare each PNG under `docs/images` with its plain
output and update the matching transcript and SHA-256 in `snooze.json`. The live check compares the
actual output and exit codes. The hash detects image replacement. Human review connects the pixels
to the transcript.

## Release pins

Run `scripts/bump-version.sh` to update the package, lockfile, install command and workflow
references together. When the pre-push hook automatically bumps an unchanged patch on a clean
branch, it stops after amending the commit. Push again so Git sends the new commit.
