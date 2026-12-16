#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == ((status == 0 && expected == 0) || (status == 1 && expected == 1))))]
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub extern "C" fn matches_expectation(status: u32, expected: u32) -> bool {
    status <= 1 && status == expected
}

#[cfg_attr(verus_keep_ghost, verus_spec(r => ensures r == (total > 0 && passed == total)))]
#[cfg_attr(target_arch = "wasm32", no_mangle)]
pub extern "C" fn valid_run(total: u32, passed: u32) -> bool {
    total != 0 && total == passed
}
