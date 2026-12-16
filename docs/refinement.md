# Check finite input/output cases

Use `specify refine` when a claim has a small, enumerable domain. Review expected outputs
independently of the implementation. Let the project's native tests run the production entry point
on each input and write observations. Specify reads the report without executing project code.

```sh
specify refine --format text
specify refine --root . --contract formal/refinement.json --report reports/refinement.json \
  --requirement 'counter/Reset'
```

The default contract is `formal/refinement.json`. List every case in the domain under an existing
OpenSpec requirement. Include source paths for the implementation, its callers and any relevant
build or test drivers. List the actual build artifacts under test. Both lists must be nonempty. Use
distinct project-relative paths with forward slashes. Files must resolve inside the project.

```json
{
  "version": 1,
  "sources": ["src/counter.c", "tests/observe.c"],
  "artifacts": ["build/counter"],
  "cases": [
    { "requirement": "counter/Reset", "input": false, "expected": false },
    { "requirement": "counter/Reset", "input": true, "expected": false }
  ]
}
```

Write `reports/refinement.json` with the following shape. Replace placeholders with lowercase hex
SHA-256 digests of the exact file bytes. Include precisely the declared sources and artifacts in
`files`. Run against a fresh build and regenerate the report when the inputs change. Make the same
files available to the gate job if it runs separately.

```json
{
  "version": 1,
  "contractSha256": "<contract digest>",
  "files": {
    "src/counter.c": "<source digest>",
    "tests/observe.c": "<driver digest>",
    "build/counter": "<binary digest>"
  },
  "observations": [
    { "requirement": "counter/Reset", "input": true, "actual": false },
    { "requirement": "counter/Reset", "input": false, "actual": false }
  ]
}
```

Each row takes exactly three fields. Inputs and outputs use JSON values. Object key order is
irrelevant. Array order matters. Encode exact decimal quantities and large integers as strings. Use
one row per requirement and input. A tool failure should fail the test job and invalidate the
report. Never substitute a default value for an unavailable observation.

Exit 0 means every selected case matched. A missing input, wrong result or unexpected input fails
the comparison. Duplicate cases, unknown requirements, invalid provenance or an empty selection fail
even if the remaining values agree. The JSON report includes one matching witness per requirement
where available, and counterexamples for missing or incorrect results. Use `--requirement` to narrow
comparison while investigating. Run the full check in CI.

## What Specify checks on itself

```sh
npm run build
bash scripts/test-refinement.sh
./specify refine --format text
```

The [reviewed contract](../formal/refinement.json) enumerates all ten status/expectation pairs and
all fifteen Boolean lists of length zero through three. The [adapter](../scripts/test-refinement.sh)
calls the compiled TypeScript wrappers that invoke the embedded Wasm. Changing the map for
`unavailable` to the code for `holds` produces a counterexample on that specific pair. CI
independently rebuilds the embedded Wasm from Rust and compares bytes.

Agreement covers the listed inputs on the declared build. File hashes detect stale inputs. They
cannot establish that the harness executed honestly, that the case list represents the whole
requirement, or that code downstream consumed the answers. Test those callers separately.
