# Quint Connect verdict replay

[Quint Connect 0.1.2](https://docs.rs/quint-connect/0.1.2/quint_connect/) generates fresh traces
from [`formal/Verdict.qnt`](../../formal/Verdict.qnt) and compares every step against a driver that
compiles [the production verdict source](../../src/formal/verdict.rs) natively. The driver passes
the selected status and expectation to `matches_expectation` and uses its returned flag to calculate
the counts passed to `valid_run`. Quint Connect compares the resulting flags and run verdict against
the model. The fixed seed covers all ten expectation/status pairs, empty initial states, passing and
failing runs of lengths one through three, and completion.

The negative control still calls `valid_run` and forces the replay caller to report every nonempty
run as valid. It requires Quint Connect to reject that state with a state mismatch. The native test
covers the Rust functions and the replay caller. The repository's
[TypeScript conformance tests](../../src/formal/conformance.test.ts) separately exercise the
production WebAssembly adapters.

With Quint 0.33.1 and Rust 1.99.1 on `PATH`, run from the repository root.

```sh
bash scripts/test-quint-connect.sh
bash scripts/test-quint-connect.sh reports/quint-connect.tap
```

The runner uses `cargo test --locked` and selects the TypeScript simulator bundled with Quint for
trace generation. It writes one TAP result named `gate/Rust trace replay` to standard output or the
given report path and returns a nonzero status if setup or replay fails. Set `CARGO_TARGET_DIR` to
retain the Cargo build cache between runs. The default target directory is temporary.
