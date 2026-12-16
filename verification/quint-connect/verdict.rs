// The same source that scripts/build-verdict.sh compiles into the production WebAssembly.
#[allow(unexpected_cfgs)]
#[path = "../../src/formal/verdict.rs"]
mod verdict;

use quint_connect::runner::{run_test, Config, RunConfig};
use quint_connect::{switch, Driver, Result, State, Step};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::Path;

const TRACE_COUNT: usize = 256;
const TRACE_STEPS: usize = 4;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
#[repr(u32)]
enum Expectation {
    Holds = 0,
    Fails = 1,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "lowercase")]
#[repr(u32)]
enum Status {
    Holds = 0,
    Fails = 1,
    Error = 2,
    Timeout = 3,
    Unavailable = 4,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct VerdictState {
    last_expect: Expectation,
    last_status: Status,
    last_ok: bool,
    oks: Vec<bool>,
    valid: bool,
}

impl VerdictState {
    fn initial() -> Self {
        Self {
            last_expect: Expectation::Holds,
            last_status: Status::Error,
            last_ok: false,
            oks: Vec::new(),
            valid: verdict::valid_run(0, 0),
        }
    }
}

impl State<VerdictDriver<'_>> for VerdictState {
    fn from_driver(driver: &VerdictDriver<'_>) -> Result<Self> {
        Ok(driver.state.clone())
    }
}

#[derive(Default)]
struct Coverage {
    initializations: usize,
    completions: usize,
    inputs: HashSet<(Expectation, Status)>,
    outcomes: HashSet<(usize, bool)>,
}

struct VerdictDriver<'a> {
    state: VerdictState,
    coverage: &'a mut Coverage,
    discard_run_verdict: bool,
}

impl VerdictDriver<'_> {
    fn init(&mut self) {
        self.state = VerdictState::initial();
        self.coverage.initializations += 1;
    }

    fn check(&mut self, expected: Expectation, status: Status) {
        self.state.last_expect = expected;
        self.state.last_status = status;
        self.state.last_ok = verdict::matches_expectation(status as u32, expected as u32);
        self.state.oks.push(self.state.last_ok);

        let total = self.state.oks.len();
        let passed = self.state.oks.iter().filter(|&&ok| ok).count();
        let valid = verdict::valid_run(total.try_into().unwrap(), passed.try_into().unwrap());
        // Negative control: a caller invokes the verified helper and discards its result.
        self.state.valid = if self.discard_run_verdict {
            true
        } else {
            valid
        };

        self.coverage.inputs.insert((expected, status));
        self.coverage.outcomes.insert((total, self.state.valid));
    }

    fn done(&mut self) {
        self.coverage.completions += 1;
    }
}

impl Driver for VerdictDriver<'_> {
    type State = VerdictState;

    fn step(&mut self, step: &Step) -> Result {
        switch!(step {
            init,
            check(expected: Expectation, status: Status),
            done,
        })
    }
}

fn replay(coverage: &mut Coverage, discard_run_verdict: bool) -> Result {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../formal/Verdict.qnt");
    run_test(
        VerdictDriver {
            state: VerdictState::initial(),
            coverage,
            discard_run_verdict,
        },
        Config {
            test_name: if discard_run_verdict {
                "Verdict with the run result discarded"
            } else {
                "Verdict against the production Rust source"
            }
            .into(),
            gen_config: RunConfig {
                spec: spec.to_str().expect("UTF-8 project path").into(),
                main: Some("Verdict".into()),
                init: None,
                step: None,
                max_samples: Some(TRACE_COUNT),
                max_steps: Some(TRACE_STEPS),
                seed: "42".into(),
            },
        },
    )
}

#[test]
fn replays_verdict_against_production_rust() -> Result {
    let mut coverage = Coverage::default();
    replay(&mut coverage, false)?;
    assert_eq!(coverage.initializations, TRACE_COUNT);
    assert_eq!(coverage.completions, TRACE_COUNT);
    assert_eq!(coverage.inputs.len(), 10, "all expectation/status pairs");
    assert_eq!(
        coverage.outcomes,
        HashSet::from([
            (1, true),
            (1, false),
            (2, true),
            (2, false),
            (3, true),
            (3, false)
        ]),
        "passing and failing runs at every nonempty length",
    );
    Ok(())
}

#[test]
fn detects_discarded_run_verdict() {
    let mut coverage = Coverage::default();
    let error = replay(&mut coverage, true).expect_err("the mutated caller passed");
    assert_eq!(error.to_string(), "State invariant failed");
    assert!(
        !coverage.inputs.is_empty(),
        "divergence must follow a check"
    );
}
