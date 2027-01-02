# Adopt Specify one behavior at a time

An agent can start with “Use gm2211/Specify here.” Supply
[the portable skill](../skills/specify-sdd/SKILL.md) to an agent without project context. The
official release runs on Node 22+. Application code can use any language. A clean checkout needs
Node, curl, tar and sha256sum or shasum to use the pinned launcher. Its first run downloads and
checks the release. Subsequent runs use its cache.

## Upgrade an existing repository

Ask an agent with the current Specify skill **“Assess this repo using Specify”**. It checks the
latest official release against its checksum, compares capabilities, previews and applies the
upgrade, preserves customizations and adopts applicable features. That includes architecture,
behavioral verification, caller evidence, hooks, CI and PR previews. Expect local gate results and
reasons for exclusions. Add “read-only” to keep a review advisory. Older projects may need the
[current skill](../skills/specify-sdd/SKILL.md) first.

## Verification tools

`init`, `upgrade` and `doctor` list each tool that linked checks and `.ael/` need under `toolchain`,
with whether it is installed locally and whether CI installs it. Install the missing ones with:

```sh
bash formal/install-tools.sh            # every tool the project links
bash formal/install-tools.sh --check    # report only
```

The script downloads the same pinned versions as the [reusable gate](formal.md) for Linux and macOS
on x86-64 and arm64, verifies each checksum and installs into `.specify/tools`, which git ignores
and the CLI puts first on PATH. It never uses sudo, brew or a global npm install. Quint model
checking also needs Java, and Verus needs its Rust toolchain through rustup.

`--check` also reports a wrapper in `.specify/tools/bin` whose program is missing, as an interrupted
install or a moved checkout leaves behind. Run the script again to replace it.

A security policy can still block a local install. Keep the requirement, the architecture policy and
the gate policy unchanged, and rely on CI: `init` adds the workflow when the origin is on GitHub
(`--no-ci` opts out) and `upgrade --ci` adds it later. `doctor` fails while a required tool is
missing both locally and in CI.

## Architecture

Run `./formal/specify assess` for a read-only ownership report. Check `status` for behavioral
coverage alongside architecture. Install AEL 0.3.0 with `bash formal/install-tools.sh ael` and
inspect `ael doc languages`. For Go, Rust, C, JavaScript, TypeScript and Python, review the scaffold
from `init` or `upgrade`. Declare components, use `impl.Bind` to assign production files and add an
explicit `ael.Forbid` between components. See [Specify’s own model](../.ael/system.k). A starter
component alone fails.

In `.ael/control.json` name a production source and a single import that crosses a forbidden
boundary. For example, if server code must never import the secrets implementation directly, use the
project's actual module path in place of the example below.

```json
{
  "source": "internal/server/api.go",
  "import": "import _ \"example.org/project/internal/secrets\""
}
```

The gate checks the original project, then injects that import in a disposable copy. Only
`arch/forbidden-dep` at the injected line counts. A passing control or unrelated failure blocks the
gate. No behavioral link is needed. A `Formal: ael .ael` link also records the model in the
requirement lock. Run `gate --base origin/main --no-cache` after refreshing native reports.

Strict requires complete ownership. Incremental allows reviewed existing files outside AEL's active
scope. Record them once with `baseline --refresh` after modeling. Compare against the target branch.
New or modified gaps fail under incremental and strict. Refresh again as coverage improves. Warn
reports project architecture gaps. It also reports, without failing, a changed coverage gap: a
requirement gap that `formal/specify.baseline.json` already records, after a change to a file bound
to that requirement or to its text. A requirement gap the baseline does not record still fails, as
does a new or changed unbound source. AEL still enforces every active rule. The policy defaults in
`formal/specify.json` are mandatory even for older installations that omit this object.

```json
{
  "architecture": {
    "required": true,
    "tool": "ael",
    "requireNegativeControl": true,
    "allowCoverageRegression": false
  }
}
```

For detected production languages outside AEL's supported set, add `waiver` inside `architecture`
with nonempty `reason` and `reviewedBy`. The waiver applies only to unsupported sources. Review
language detection and omissions manually, especially generated code and unusual extensions.
Ownership alone cannot establish runtime behavior.

### Boundaries in your linters

Export the same forbids to the project's own linter so the editor flags a forbidden import before
the gate does. `.ael` stays the source. Each rule forbids only direct imports, so a gateway such as
a store package that alone may reach the database stays allowed.

```sh
./formal/specify boundaries --linter depguard --write .golangci.yml
./formal/specify boundaries --linter eslint --write .ael/boundaries.eslint.json
./formal/specify boundaries --linter import-linter --write .importlinter
```

A JSON file is written whole. Load it as the options of `import/no-restricted-paths` (or
`import-x/no-restricted-paths`) in `eslint.config.mjs`. Any other file changes only between a
`# specify:begin:boundaries` and a `# specify:end:boundaries` line, indented where the rules belong,
for example under `linters.settings.depguard` in `.golangci.yml`. Go package paths come from the
root `go.mod`. Globs without a literal package or module prefix are skipped and listed. Rust is
never exported: Clippy cannot express module boundaries inside a crate, so AEL enforces them alone.

List each export under `architecture.lintExports` so the gate reports one that drifted from `.ael`.
`--check` gives the same answer locally and exits 1 when the file is stale.

```json
{
  "architecture": {
    "lintExports": [{ "linter": "depguard", "path": ".golangci.yml" }]
  }
}
```

## Linters

`assess` and `discover` report each production language as missing, configured or enforced. A linter
is enforced when a CI workflow or a Git hook reaches it, directly or through package and project
scripts. Specify does not run linters or read their output. Agents read it.

To make the gate require them, set `linters.required`. Under strict and incremental policies a
language without an enforced linter closes the gate. Warn reports it. A language with no usable
linter needs a waiver with a nonempty `reason` and `reviewedBy`, and the target branch must already
carry the same waiver. A waiver added in the change under review does not count.

```json
{
  "linters": {
    "required": true,
    "waivers": [{ "language": "Zig", "reason": "No maintained linter", "reviewedBy": "owner" }]
  }
}
```

### Project properties as lint rules

Common rules catch common mistakes. A project's own structural properties, such as "handlers never
call the database directly", "only `clock` reads system time" or "library code never panics", can
usually be checked from the syntax tree too. Encode each one as a rule in the linter the project
already runs, so the editor and CI report a break on the line that causes it. Use an AST-based rule
rather than grep, which misses aliases and matches comments.

`assess` prints the mechanism for each language on its Project rules line, and `discover` reports it
as `rules`. Reach for the linter's own configuration first, then a custom rule:

| Language   | Configuration                                          | Custom rule                                    |
| ---------- | ------------------------------------------------------ | ---------------------------------------------- |
| Rust       | Clippy `disallowed-methods`, `disallowed-types`        | Dylint library                                 |
| Go         | gocritic ruleguard                                     | go/analysis analyzer as a golangci-lint plugin |
| TypeScript | ESLint `no-restricted-syntax`, `no-restricted-imports` | local ESLint plugin tested with RuleTester     |
| Python     | Ruff `flake8-tidy-imports.banned-api`                  | Pylint or Flake8 plugin                        |
| Any        | ast-grep or Semgrep rule                               | ast-grep or Semgrep rule                       |

For example, a Rust project that reads time only through its clock module:

```toml
# clippy.toml — requirement: Deterministic replay
disallowed-methods = [
  { path = "std::time::SystemTime::now", reason = "Read time through clock::now (Deterministic replay)" },
]
```

Allow the one caller with `#[allow(clippy::disallowed_methods)]` in the clock module. For each rule,
name the requirement in its message, add a fixture that must fail and one that must pass
(`ast-grep test`, `semgrep --test`, RuleTester, a Dylint UI test), and run the rules with the linter
in CI and a hook. Keep the requirement's own tests and formal links, because Specify does not read
lint results. Each new or changed row of the change review records the rule as `staticRule`, or
`none` with the reason a linter is not a good fit. Generate import boundaries from `.ael` with
`specify boundaries` rather than writing them by hand. Leave behavior that depends on values or
state to tests and models.

`converge` lists `project-rules:<language>` until it finds such rules. It recognizes a restriction
or a local plugin in an ESLint, Biome or Oxlint configuration, Ruff `banned-api` or a Pylint or
Flake8 plugin, and Clippy `disallowed-*`, when CI or a hook runs the linter and a test file
exercises the rule. For any other tool, name the rule file as `staticRule` in a change review row.

## Waivers

A requirement with a passing `Verify: test` needs no waiver and no model unless it is marked
`Invariant: yes`. Most adopted requirements therefore need neither. Use `Formal: none (reason)` only
for an invariant without a model or a requirement without a test, and delete the waivers that
`specify converge` lists under `redundant-waivers`. A new or changed waiver needs approval from a
reviewer listed on the target branch, so configure one while adopting:

```json
{ "waivers": { "approvers": ["your-github-login"] } }
```

Merge that first. The adoption change that introduces waivers then needs one approving review, and
later changes only need it when they add or reword a waiver. See [approval](formal.md#approval).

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

Each recorded gap is keyed by its requirement, rule and, for `no-before`, property. Message text is
not part of the key, so a release that rewords a message keeps recorded gaps. Baselines written
before 0.16.1 (version 1) keyed gaps by message. Specify still reads them as the same gaps, and
`upgrade` or `converge` rewrites them to version 2 in place with the same hashes. Commit that
rewrite: the gate accepts it against a base that still has version 1. Do not edit baseline messages
by hand.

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

Run the new release's `converge` from the project root and repeat until it exits 0. It is
idempotent: on a project that already follows the release's guidance it changes nothing and reports
`"converged": true`. Before the project pins the new version, run the release directly, for example
after
`npm install --global https://github.com/gm2211/specify/releases/download/v0.14.2/specify-0.14.2.tgz`
run `specify converge`. The first run moves the pin, so later runs can use
`./formal/specify converge`. `--dry-run` reports what it would apply without writing.

It applies the mechanical steps itself: managed instructions, skills, hooks, the launcher and
workflow pins through `upgrade`, and configuration defaults such as
`"reviewRecords": "openspec/reviews"`. Everything else is a checklist item with a stable `id`, a
`status` (`todo` or `blocked`), a `summary`, the exact `next` command and a `guide` reference:

```json
{
  "version": "0.14.0",
  "installed": true,
  "command": "./formal/specify",
  "converged": false,
  "dryRun": false,
  "applied": [{ "id": "managed-files", "files": ["AGENTS.md"], "from": "0.13.19", "to": "0.14.0" }],
  "remaining": [
    {
      "id": "bind-surface:ios",
      "status": "todo",
      "summary": "No requirement binds any of the 12 production sources under ios.",
      "next": "./formal/specify impact --file <path> for a consequential source under ios, …",
      "guide": "specify guide implement"
    }
  ],
  "advisory": [],
  "next": "./formal/specify impact --file <path> …"
}
```

`remaining` items block convergence: `adopt` when Specify is absent (converge then writes nothing),
`upgrade` or `config` when blocked, `openspec`, `legacy-spec:<path>` for a pre-0.8 `.spec` contract
(see [the 0.8 migration](migration-0.8.md)), `define-requirements`, `bind-surface:<folder>` for a
top folder such as `ios/` or `macos/` that no requirement binds, `linter:<language>`,
`architecture`, `boundaries` for a stale export, `tools` when neither the machine nor CI installs a
required tool, `ci-pins` and `review-records` for a single `formal/review.json`. `advisory` items do
not block: `project-rules:<language>` until the language has tested AST lint rules,
`boundaries-export`, `linters-required`, `invariants` from inferred properties, `coverage` for
unbound files in bound surfaces and `tools` that CI already installs. Exit 0 means converged, exit 1
means items remain.

### Ratchet to strict

`converge` reports the gate policy under `ratchet` with its `stage` and `floor`. `--verify` runs the
gate against `--base` (default `origin/main`) and places the project on the ratchet `warn` →
`incremental` → `strict`. A project whose gate fails at its policy moves to `warn`, which reports
without blocking, and its debt goes into the baseline. A policy whose gate runs clean becomes the
floor, stored as `"ratchet": { "floor": "strict" }` in `formal/specify.json`, and converge never
loosens a policy at or below its floor: a failing gate becomes a required `gate` item instead.
`ratchet.ready` names the tightest policy that runs clean, and `--verify --tighten` moves to it.
Every run also retires fixed debt from an existing baseline, as `baseline --refresh` does. Refresh
native test reports before `--verify` so missing reports do not read as debt.

```sh
./formal/specify converge --verify --base origin/main            # place on the ratchet
./formal/specify converge --verify --tighten --base origin/main  # move up once clean
```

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

`init --ci` adds starter GitHub workflows, the default when the origin is on GitHub. Remove the
first `# Managed by Specify.` header before customizing the starter gate in place. Doctor still
flags stale pins for manual review. Upgrades preserve project-owned workflows and include findings
in the update PR. For tests, use a project-owned workflow and pass its report artifact to the
[reusable gate](formal.md). The generated updater checks weekly or on manual dispatch. It previews a
verified release on a read-only checkout and proposes a scoped PR from a separate job when
`SPECIFY_UPGRADE_TOKEN` is configured with contents, workflows and pull request write access.
Without that secret it leaves a summary. Review and merge upgrades normally.

When changing Specify, update the command and backend metadata, guide and fixture expectations
together. Regenerate [the reference](commands.md) with `node scripts/commands.mjs --write`. Run
`npm run quality`, `npm test` and the [self-evaluations](agent-evals.md). Check the shipped skill
copies and metadata with `./specify doctor`.
