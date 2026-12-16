---
name: specify-sdd
description:
  Adopt or maintain gm2211/Specify in any language. Use for OpenSpec requirements, evidence
  discovery, formal checks, incremental adoption, and drift between code and specs.
---

Use the project's `./formal/specify` from its root. In the Specify source repository use
`./specify`. For a new installation use the official
[Specify release](https://github.com/gm2211/specify/releases), check the tarball against its
SHA256SUMS, extract it and run `node package/dist/src/cli/index.js` with Node 22+. Avoid unrelated
commands named specify.

1. Read repository instructions. Before editing, run `start "task description"`. Before pushing, run
   `review --base origin/main` against the fetched target. Reconcile every row with the contract and
   named passing tests. Request an independent review for ambiguous behavior. Run `capabilities`,
   then `discover`. Inspect the detected tests, contracts, models and gaps. Treat inferred
   properties as candidates until reviewed.
2. For new adoption follow `guide` and run `init`. For existing installations run `doctor` and
   `status`. Review `upgrade --dry-run` before applying an upgrade with the intended release.
3. For a suspected bug run `investigate --deep`. Confirm intent, reproduce the failure through its
   production caller and keep a passing control. Preview `capture --input finding.json` before
   proposing a change. Use `drift` to review changed paths. For offline HTML walkthroughs, run
   `investigate --walkthrough --deep` and follow the brief.
4. Use the installed CLI's `guide` for current syntax and topics. Start with one behavior, write the
   requirement first, and link evidence from the production path. Run native tests locally, refresh
   configured receipts and run `gate --base <ref> --no-cache` against the target before pushing.
   Quick hooks skip reports. Report proof scope, tests, assumptions and gaps separately. Preserve
   existing checks.
5. After committing, run `pr-spec --base origin/main --format markdown` with the fetched PR target.
   Include the marked output in the PR description even without CI. On updates, save the latest
   description and pass `--body current.md` to refresh the section. Review stdout before publishing
   and preserve unrelated text. Never redirect output into the input file.
