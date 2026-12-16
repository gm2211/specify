# Adopt Specify one behavior at a time

An agent can start with “Use gm2211/Specify here.” Supply
[the portable skill](../skills/specify-sdd/SKILL.md) to an agent without project context. The
official release runs on Node 22+. Application code can use any language. A clean checkout needs
Node, curl, tar and sha256sum or shasum to use the pinned launcher. Its first run downloads and
checks the release. Subsequent runs use its cache.

## Start read-only

Run `specify assess`, `specify discover` and `specify status` before setup. In an installed project
use `./formal/specify`. In Specify itself use `./specify`. Run `guide discover` for instructions and
`capabilities --json` for the installed command and backend registry.

- An empty repository needs an intended outcome and a boundary case.
- For untested code, capture observed behavior with a characterization test. Confirm intent by
  checking decisions and product requirements before treating behavior as a guarantee.
- For existing tests, preserve the runner. Find its JUnit or TAP output, check names and record
  reviewed paths in `formal/specify.json` under `testReports`.
- For a mixed project, review evidence per subsystem. Check assumptions, actual build inputs and
  callers of proved functions. Keep existing external checkers in CI. A file extension alone says
  nothing about the result of a proof.

The inventory samples source and local Git history. Full `discover --json` includes the
cross-project inventory under `inventory` alongside the scoped discovery results. Use
`discover --area path` and `investigate --deep` for a focused investigation. Preview a regression
proposal with `capture --input finding.json` before using `--write`. See
[investigation](investigation.md). Results point to paths and lines or commits. `truncated` signals
a partial result. Heuristics can miss unfamiliar layouts, generated code, hidden directories,
dynamics and external callers. Inspect exclusions before drawing conclusions.

## Demonstrate one improvement

Choose a consequential behavior and trace it from a public caller to an observable outcome. Look for
undocumented invariants, conflicting examples and paths that skip verified functions. Compare
[production observations](observations.md) with the current spec where available. If access or
instrumentation is missing, propose the exact query or signal needed.

Report four things separately. For a stock reservation these could be

- **Intended** — a reviewed requirement forbids reservations when stock is unavailable.
- **Inferred** — the implementation also appears to leave the stock count unchanged.
- **Observed** — three sampled calls include one refusal. Record the time window and omissions.
- **Verified** — a caller test checks the refusal and fails when its guard is removed. Claim this
  only after running both versions.

Close one gap within scope. Reuse a native test, add a boundary case or propose a missing rule for
review. Explain what was previously unknown and what the new evidence establishes. If the evidence
already covers the behavior, explain the limits you checked.

## Set the starting point

`specify init` runs OpenSpec setup when needed. `--skip-openspec` works offline with the current
CLI. The default installs Claude and Codex skills and a managed AGENTS.md section. `--tools none`
keeps portable instructions without vendor skills. Review and commit the installation, including
managed files normally ignored by your team.

Existing projects keep their policy and report settings. With no configuration, initialization
chooses strict for empty projects and incremental for existing work. It creates a lock if missing
and a versioned `formal/specify.baseline.json`. For an older installation, run `baseline` once on a
reviewed clean revision and commit it before starting feature work. Set `policy` explicitly to
`incremental` if desired. Review initial debt carefully. The first snapshot has no trusted
predecessor.

Coverage gaps are fingerprinted per requirement, including scenarios, links and bound file contents.
Only unchanged main-spec gaps can be warnings under incremental policy. Changed requirements and
active proposals must satisfy coverage policy. Existing formal failures, invalid links and red or
absent linked tests still block the full gate. Projects with a baseline also check new and changed
unbound source files under any policy. The gate uses Git tracked and nonignored untracked paths when
available, otherwise the local inventory. Classification is heuristic. Bind important files
explicitly even if discovery missed them. Run CI with `--base origin/main` or the appropriate
reviewed ref to detect rewritten baselines, retired evidence and removed requirements. Local HEAD
alone cannot detect a change already committed.

## Follow one change

1. Run `impact --file src/queue.py` or `impact --base origin/main`. Review inferred imports and
   callers, conflicting tests and unresolved decisions. Confirm the desired behavior.
2. Draft an OpenSpec requirement, using a change proposal for a behavior change. For example,

   ```markdown
   ### Requirement: Reject a full queue

   The API SHALL reject admission when size equals capacity.

   - Decision: docs/adr/queue.md
   - Implementation: src/queue.py
   - Caller: src/api.py
   - Dependency: src/capacity.py
   - Test-source: tests/test_queue.py
   - Formal: none (native I/O boundary tested through the public API)
   - Verify: test test_reject_full_queue

   #### Scenario: Full queue

   - **WHEN** a client enqueues an item at capacity
   - **THEN** the API rejects it and the size stays unchanged
   ```

   Use one root-relative file per binding. Wrap paths containing spaces or extensionless names in
   backticks. Bind every production file to its own obligation with `Implementation:`. A caller or
   dependency edge alone does not discharge its coverage obligation. Use a relevant formal link
   where appropriate. [Verification guidance](formal.md) explains before models, mutation controls
   and code-level contracts.

3. Exercise the public entry point. Check equality and adjacent cases. Mutate the comparison and
   confirm the regression test fails. Restore the condition and rerun the native suite.
4. Run `drift`. Investigate changed or missing inputs in both directions. A failing linked test
   indicates a discrepancy. Decide whether the test, implementation or requirement needs correction.
   Submit a proposal before removing a link, replacing checks or dropping a requirement.
5. Update the lock with `lock` when links change. Use `baseline --refresh` to retire resolved debt.
   This only removes entries. An active proposal can cover changed code before archival, but only
   accepted requirements retire the debt.
6. Run `verify --base origin/main`, the same gate as `gate`. Commit the requirement, implementation,
   tests, lock and baseline changes together. Use `status` and `guide improve` to choose the next
   gap.

When `receipt` is configured, create it after the native reports and reviewed evidence are ready.
See [evidence receipts](receipt.md) and [production impact](impact.md). The gate checks file
contents against the snapshot. It does not establish who ran the tests.

`status`, `impact` and `drift` are advisory. They report the current Git revision, links, test
matches, inferred callers and stale-input hints. They run no verifier. File times and matching names
cannot attest which revision produced a report. Produce reports on the exact CI checkout. A binding
records a claim about a path. Review the path and test its return value independently.

## Keep installations current

After cloning, run `init` to restore a missing local pre-push hook. For a project with `AGENTS.md`
symlinked to `CLAUDE.md`, use `init --agents CLAUDE.md`. Run `doctor` to check the installed copy
against the running CLI. For an update, run the desired new release's `upgrade --dry-run` from the
project root and inspect the plan. Apply with `upgrade`. Review major migrations before passing
`--allow-breaking`. Unknown schema versions, downgrades and customized generated files require
manual resolution. CLI version, installation schema, policy schema and baseline version are tracked
separately.

Compare `capabilities` before and after the upgrade. Run `assess` with the new version and match new
capabilities to project evidence. For example, link a previously unused caller report to a reviewed
rule and demonstrate that a violating sample fails. Keep existing independent checks.

When migrating a v2 drift lock, run `impact --base origin/main`. Normalizing a leading `./` or
recognizing `Caller:` and `Decision:` paths can change recorded links. Use backticks for ambiguous
root filenames such as `Node.js`. Review the matching active or archived OpenSpec change before
running `lock`. Commit the proposal and updated lock together.

`init --ci` adds starter GitHub workflows. Remove the first `# Managed by Specify.` header before
customizing the starter gate in place. Doctor still flags stale pins for manual review. Upgrades
preserve project-owned workflows and include findings in the update PR. For tests, use a
project-owned workflow and pass its report artifact to the [reusable gate](formal.md). The generated
updater checks weekly or on manual dispatch. It previews a verified release on a read-only checkout
and proposes a scoped PR from a separate job when `SPECIFY_UPGRADE_TOKEN` is configured with
contents, workflows and pull request write access. Without that secret it leaves a summary. Review
and merge upgrades normally.

When changing Specify, update the command and backend metadata, guide and fixture expectations
together. Regenerate [the reference](commands.md) with `node scripts/commands.mjs --write`. Run
`npm run quality`, `npm test` and the [self-evaluations](agent-evals.md). Check the shipped skill
copies and metadata with `./specify doctor`.
