# Design a feature with an agent

Ask “Let me snooze a thread until tomorrow. A mention should bring it back.” The agent can start
with `specify guide --workflow design` in any repository. Read existing behavior with
`specify design --area inbox --format text`. Run `specify init` when you want project setup. Design
itself needs no compiler, model checker or agent-specific integration.

## Explore the decision

Show the smallest example that separates two plausible rules. “A guest mentions you while the thread
is snoozed. Should it return to your inbox?” Save the question with its context. Leave technical
choices out of the conversation unless they affect the answer.

```sh
specify design --area inbox --change wake --save <<'DRAFT'
# Wake a snoozed thread

## Intent
Keep the inbox quiet until a reply needs my attention.

## Alternatives
Wake on any direct mention, or only mentions from teammates.

## Open questions
What happens when a guest mentions me?
DRAFT
```

Exploration can contain questions alone. Each save takes the **complete current draft** for this
change and area. Earlier versions remain under `openspec/changes/wake/iterations/inbox/` for the
next agent. Commit them with the change. Omission drops an idea from the draft and leaves main
requirements intact. Keep the same requirement heading across edits. Use native OpenSpec changes for
renames or removals.

## Propose a rule

Suppose the user answers “Only teammates. Guests can wait.” Record the decision and show both cases.
Move resolved assumptions into explicit decisions with a source. Remove the `## Assumptions` and
`## Open questions` headings once empty.

```sh
specify design --area inbox --change wake --save --propose --format text <<'DRAFT'
# Wake a snoozed thread

## Decisions
User — “Only teammates. Guests can wait.”

### Requirement: Mentions during snooze

Only a direct mention from a teammate SHALL wake a snoozed thread.

#### Scenario: Teammate needs a response

- **GIVEN** a snoozed thread
- **WHEN** a teammate mentions me directly
- **THEN** the thread returns to my inbox immediately

#### Scenario: Guest replies

- **GIVEN** a snoozed thread
- **WHEN** a guest mentions me directly
- **THEN** the thread stays snoozed
DRAFT
```

Review the result together. Change the examples and repeat as needed. Run the same command without
`--save` or `--propose` to resume. Use `--history` for earlier iterations and `--details` for
declared checks. The structural checks catch missing rules, missing steps and differing outcomes for
the same written inputs. A person still judges whether examples capture the intent and cover
important exceptions. Keep existing fenced samples unchanged. Put new code samples in implementation
notes and keep evidence links on single lines in the delta.

## Accept and implement

Use the revision from the reviewed output and the actual decision or review reference. The revision
binds the area, change, iteration, draft and baseline. It identifies content. It cannot authenticate
the reviewer.

```sh
specify design --area inbox --change wake --accept "$revision" --decision 'Only teammates. Guests can wait.'
```

Acceptance creates `openspec/changes/wake/specs/inbox/spec.md`. It leaves main untouched. If main
moves before acceptance, run `--propose` and review again. After acceptance, read the change again.
A stale decision appears alongside a fresh revision when the proposed behavior still matches the
delta. Review the new baseline and evidence, then use `--accept` with the new revision and decision.
This leaves the published file untouched. Reconcile divergent deltas directly in OpenSpec. Existing
evidence links stay on modified requirements. Confirm each still applies. Add new links in the
delta, then validate with `openspec validate wake --type change --strict`. Use the normal OpenSpec
workflow to archive after implementation. A changed rule in the delta appears as active instead of
accepted.

1. Exercise both examples through the actual inbox entry point. Capture the failing case before the
   fix and replay it after. Link each native test with `Verify: test <name>` and configure its JUnit
   or TAP report. Run the project's test command to generate that report.
2. For a state machine, model snooze, wake and expiry. Show the invariant fails under the old
   behavior. Replay model traces against the implementation. State which inputs, callers or delivery
   mechanisms remain outside the checks.
3. Review link changes, run `specify lock` and `specify gate`. Acceptance records intent. Report
   verification outcomes separately.

For existing systems, `specify guide --workflow investigate` starts from a suspected invariant. Use
`--workflow reconcile` when behavior, evidence and intent disagree. Treat observed behavior as a
hypothesis until independent evidence supports it.
