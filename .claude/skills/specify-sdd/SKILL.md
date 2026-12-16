---
name: specify-sdd
description:
  Use when asked to use, set up or upgrade gm2211/Specify in any language. Discover undocumented
  behavior and invariants, compare production logs and metrics with OpenSpec requirements, and
  strengthen tests and formal verification.
---

Use the project's `./formal/specify` from its root. In the Specify source repository use
`./specify`. For a new installation use the official
[Specify release](https://github.com/gm2211/specify/releases), check the tarball against its
SHA256SUMS, extract it and run `node package/dist/src/cli/index.js` with Node 22+. Avoid unrelated
commands named specify.

For “use Specify”, setup and upgrades, go beyond installation unless the user limits scope. Find one
consequential behavior, improve its specification coverage or checks, and show what changed. If
blocked, name the missing decision or evidence and the smallest useful next check.

1. Read repository instructions. Before editing, run `start "task description"`. Before pushing, run
   `review --base origin/main` against the fetched target. Reconcile every row with the contract and
   named passing tests. Request an independent review for ambiguous behavior. Run `capabilities`,
   then `discover`. Inspect the detected tests, contracts, models and gaps. Treat inferred
   properties as candidates until reviewed.
2. For new adoption follow `guide` and run `init`. For existing installations run `doctor` and
   `status`. Review `upgrade --dry-run` before applying an upgrade with the intended release.
3. Run `assess` with the current release. On upgrade compare old and new capabilities against
   existing evidence. Prioritize contradictions, undocumented invariants and production paths that
   can bypass a verified function. In an empty project start with contrasting examples.
4. Look for instrumentation, dashboards, alerts and incidents. Use authorized read-only logs,
   metrics and traces. Map observable outcomes to requirements. For sanitized caller events run
   `assess --observations events.jsonl`. Without a spec, omit requirement IDs and propose
   hypotheses. For linked events add `--rules rules.json` with independently reviewed rules. Record
   window, build, sample size, freshness and blind spots. Cite the caller, observation filename and
   applicable requirement ID. Label hypotheses explicitly. If data is missing, propose a query or
   measurement. Aggregate metrics alone cannot reconstruct individual calls.
5. For a suspected bug run `investigate --deep`. Confirm intent, reproduce the failure through its
   production caller and keep a passing control. Preview `capture --input finding.json` before
   proposing a change. Use `drift` to review changed paths. For offline HTML walkthroughs, run
   `investigate --walkthrough --deep` and follow the brief.
6. Use the installed CLI's `guide` for current syntax and topics. Start with one behavior, write the
   requirement first, and link evidence from the production path. Run native tests locally, refresh
   configured receipts and run `gate --base <ref> --no-cache` against the target before pushing.
   Quick hooks skip reports. Report proof scope, tests, assumptions and gaps separately. Preserve
   existing checks. Separate intended behavior, inferred hypotheses, observed executions and
   verified results. Never promote a repeated observation into a requirement without review.
7. After committing, run `pr-spec --base origin/main --format markdown` with the fetched PR target.
   Include the marked output in the PR description even without CI. On updates, save the latest
   description and pass `--body current.md` to refresh the section. Review stdout before publishing
   and preserve unrelated text. Never redirect output into the input file.
