# Ask an agent for a system walkthrough

> Use Specify to write `walkthrough.html` for an engineer joining this project. Pick the three
> decisions they most need to understand. Trace one request from entry to observable outcome. Show a
> failure the system must prevent, why the design handles it and what is still uncertain. Put source
> locations and evidence behind expandable details. Return the file.

The agent writes the HTML. Specify supplies a read-only brief from the checkout. No initialization,
hosted service or particular agent is required.

```sh
specify investigate --walkthrough --deep --format json
specify investigate --walkthrough --area src/orders --format markdown
```

Use `--requirement` for one contract, `--change` for an active proposal, `--test-report` for a
native report, or `--base origin/main` for changed paths. An area filter can miss a requirement
without explicit file links. Check the full inventory before concluding that a rule is absent. On
large projects, narrow the search if `inventoryTruncated` is true.

The brief lists project-wide requirement removals separately from selected current properties.

## What belongs in the HTML

1. **A decision a reader can explain.** Start with a user action. Draw a small inline diagram of the
   caller, state change and observable result. Read the real files and decision records. Distinguish
   documented rationale from your interpretation.
2. **A promise a reader can challenge.** Pair a normal case with the smallest counterexample. In the
   [worker example](../examples/snooze/openspec/specs/worker/spec.md), one queued job starts when
   awake. Snoozing changes only one input. Removing the guard leaves both models unchanged but
   starts a forbidden job.
3. **A way to check.** Cite requirement IDs, paths, symbols and the inspected revision. Explain what
   was run, the bounds and any missing evidence. `checkoutHead` identifies Git HEAD. Local edits and
   supplied reports may differ. For formal outcomes inspect a separate `specify gate` run. A test
   selector can match multiple names. Read the assertions and follow the caller's result.
4. **A question for review.** What happens to a job already running? If the repo has no contract
   yet, show observed behavior and questions. Keep inferred properties unconfirmed. A walkthrough
   never becomes an accepted requirement by itself.

Use one offline file. Include styles and diagrams inline, escape project text and omit sensitive
material. Check the main reading path, keyboard navigation, narrow screens and print preview. Return
the artifact directly. Keep it out of version control unless the requester wants it tracked.
