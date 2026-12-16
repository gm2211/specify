# Learn from executions and check reviewed behavior

Start with a customer-visible operation. Collect sanitized observations at the point where callers
can see success or failure, including negative cases from historical incidents. Generate fresh
observations from the build under review in your own test runner. Any language can write JSON Lines.

```sh
specify discover --root examples/observations --observations events.jsonl --format text
specify conform --root examples/observations --observations events.jsonl --rules rules.json --format text
```

The [stock reservation example](../examples/observations/events.jsonl) records three calls in one
cart. Two different stock levels with available inventory produced a reservation. The last call had
no inventory. Discovery proposes a conditional rule for the first two cases. The single refusal
gives too little evidence to infer a refusal rule, so the
[reviewed rules](../examples/observations/rules.json) supply the missing requirement explicitly. To
try a failure, change the last output to `"reserved"` in a copy of the sample. Conformance reports
line 3 and rule 2.

## Compare production behavior with intent

Inspect existing instrumentation, dashboards, alert rules and historical incidents first. Use
authorized read-only access. Specify reads a local export. Keep sensitive records in the
observability system and export only the sanitized fields needed for the claim.

Suppose a structured caller log records one row per completed reservation. This example SQL query
compares outcomes for a single build in a bounded UTC interval. Adapt the names and bind parameters
to your logging system.

```sql
SELECT available, status, COUNT(*) AS calls,
       MIN(completed_at) AS first_seen, MAX(completed_at) AS last_seen
FROM reservation_results
WHERE completed_at >= :start_utc AND completed_at < :end_utc
  AND build_id = :build
GROUP BY available, status;
```

Check for `available = false` with `status = 'reserved'`. Compare counts with a request metric over
the same build and interval to spot missing completions. Check sampling, retries and counter resets
before interpreting differences. Missing or null fields are blind spots. Never turn a metric count
into invented per-call events.

Export actual calls as JSON Lines, keeping both normal and unusual outcomes. Choose one of these
paths.

- **No spec** — run `specify assess --observations events.jsonl`. Omit the requirement when unknown.
  Group events by operation and look for repeated outcomes and exceptions. Propose a falsifiable
  rule with examples. Obtain independent intent before adopting it.
- **Reviewed spec** — map events to requirement IDs and translate the spec into independent rules.
  Run `specify assess --observations events.jsonl --rules rules.json` to investigate gaps. Use
  `conform` for a pass or fail result on the linked sample.

For a discrepancy, check field mapping, deployment revision and rule version first. Minimize the
failing input, replay it through the production caller in a local test and keep a passing control.
For example, reserve at zero stock and then on a fresh cart with one item available. Record expected
and actual results, revision and test command. If confirmed, keep the regression and repeat the
query after deployment. If replay fails to reproduce the discrepancy, preserve the observation and
identify missing context such as concurrent updates.

## Event format

Write one object per line in execution order. Both commands read paths relative to the project root.
Blank lines are ignored. Use `--requirement 'cart/Reserve stock'` to select one exact requirement
ID. The whole file must still be well formed.

```json
{
  "requirement": "cart/Reserve stock",
  "operation": "reserve",
  "trace": "cart-1",
  "input": { "available": false },
  "before": { "stock": 0 },
  "after": { "stock": 0 },
  "output": { "status": "refused" }
}
```

- Supply `requirement`, `operation`, `input` and `output`. Discovery also accepts events without
  `requirement`, grouped under a null requirement per operation. Conformance requires an ID on every
  row.
- Optionally add top-level `"source": "reservation-log"` and `"observedAt": 1767225600`. Use a
  nonempty sanitized source label and nonnegative Unix seconds within the safe integer range.
- Use flat maps of strings, safe integers, booleans or null. Field names begin with an ASCII letter
  or underscore and may also contain digits and hyphens. Use strings for larger integers.
- Include both `before` and `after` for transitions, with at least one field in each. A stateless
  event needs at least one output.
- Set `trace` to correlate transitions. Within a requirement and trace, each new `before` must match
  the preceding `after` exactly, including all keys. Independent traces can interleave. Omit `trace`
  for independent cases. Model concurrent observations in an agreed order before export.

The JSON `observed` summary reports sample count, unlinked count, groups, sources, timestamp
coverage and blind spots. Window start and end are the earliest and latest supplied timestamps, or
null without timestamps. Record the requested interval and deployment separately. Compare the latest
timestamp with your freshness requirement. Partial timestamps and samples cannot establish full
coverage.

## Discovery

Discovery groups events by requirement and operation. It looks for fields whose values agree across
varying inputs and for repeated conditions linked to a fixed outcome. An implication needs two
distinct input or pre-state contexts and a contrasting outcome in another case. Missing fields
disqualify the candidate. The JSON report supplies `support` and `total` counts and flags broken
trace continuity.

A consistent bug can look like an invariant. Check candidates against independent requirements,
examples and incidents. Challenge them with unseen inputs. Record intentional behavior changes in
OpenSpec before implementing them. No candidate becomes a rule automatically.

## Reviewed rules

Use a JSON array. Each rule names a requirement and operation, with optional `when` conditions and
at least one assertion. For example, a refused reservation leaves the stock unchanged.

```json
[
  {
    "requirement": "cart/Reserve stock",
    "operation": "reserve",
    "when": { "input.available": false },
    "forbid": { "output.status": "reserved" },
    "same": { "after.stock": "before.stock" }
  }
]
```

- `when` matches all named `input.*` and `before.*` fields by strict equality. Each premise field
  must exist for that operation. Omitting `when` matches every event for that subject.
- `expect` requires each specified `output.*` or `after.*` field to equal its literal value.
- `forbid` rejects each listed literal value individually. Missing fields fail.
- `same` requires an observed field to match a specified `input.*` or `before.*` field.

All matching rules apply. Each selected rule needs at least one observed trigger, and every selected
event must match a rule. The JSON report lists trigger counts in rule order, including zero for
rules excluded by a filter. Failures reference one-based line and rule numbers when available. No
code in a rule is executed.

`conform` exits 0 only for a nonempty passing selection, and 1 for a mismatch or missing witness. A
successful sample covers the submitted observations. For example, these rules leave the exact
decrement on success unspecified. Review the adapter, coverage and artifact identity separately.
Finite samples cannot establish unbounded liveness or correctness for every input.
