#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == (incremental && recorded && !proposal)))]
pub fn allow_coverage_gap(incremental: bool, recorded: bool, proposal: bool) -> bool {
    incremental && recorded && !proposal
}

#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == (invalid || (strict && !skip_verify))))]
pub fn verify_failure_blocks_gate(strict: bool, invalid: bool, skip_verify: bool) -> bool {
    invalid || (strict && !skip_verify)
}
