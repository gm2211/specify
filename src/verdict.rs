//! Keep the status encoding explicit at the boundary of the Verus-checked code.
#[path = "formal/verdict.rs"]
mod core;
#[path = "formal/policy.rs"]
mod policy;
pub use policy::{allow_coverage_gap, coverage_gap, redundant_waiver, verify_failure_blocks_gate};

fn code(status: &str) -> u32 {
    match status {
        "holds" => 0,
        "fails" => 1,
        "timeout" => 3,
        "unavailable" => 4,
        _ => 2,
    }
}
pub fn matches(status: &str, expect: &str) -> bool {
    core::matches_expectation(code(status), code(expect))
}
pub fn valid(flags: &[bool]) -> bool {
    let Ok(total) = u32::try_from(flags.len()) else {
        return false;
    };
    core::valid_run(total, flags.iter().filter(|&&v| v).count() as u32)
}
