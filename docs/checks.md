# Maintainer checks

Run `npm ci` and `npm run check` from the repository root. The full check needs Node 22.13+, Rust
1.99.1 with Clippy and rustfmt, Quint 0.33.1, Java 21, Lean with Lake, Verus, AEL, LemmaScript and
Dafny. See [CI tool versions](../.github/workflows/formal.yml) and
[Lean sandbox requirements](formal.md#approved-lean-claims). Fetch `origin/main` first or set
`SPECIFY_BASE` to a local base ref. Tool and dependency downloads can require network access.

Local checks and GitHub Actions both run `npm run check:core`. It runs quality checks, verifies the
native Rust build and Dafny lemma, writes fresh JUnit and Rust replay reports, validates OpenSpec
and runs both README demos. It captures CLI observations, finite cases, mutation results and an
evidence receipt. Local checks then read the formal jobs from [ci.yml](../.github/workflows/ci.yml)
and run the gates without cache against the checkout. GitHub installs pinned tools and runs the CLI
built from the tested revision in separate jobs. Artifact uploads, hosted runner setup and release
publishing remain GitHub-specific.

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
