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

/// A requirement without a Formal link is covered by a `Verify: test` link (whose result the gate
/// checks separately) unless it is marked as an invariant. An invariant needs a model or a
/// reviewed `Formal: none` waiver; any other requirement with no test needs the waiver.
#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == (!formal && !waived && (invariant || !tested))))]
pub fn coverage_gap(invariant: bool, formal: bool, tested: bool, waived: bool) -> bool {
    !formal && !waived && (invariant || !tested)
}

/// A `Formal: none` waiver is redundant when the requirement is not an invariant and a
/// `Verify: test` link already covers it.
#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == (waived && tested && !formal && !invariant)))]
pub fn redundant_waiver(invariant: bool, formal: bool, tested: bool, waived: bool) -> bool {
    waived && tested && !formal && !invariant
}
