pub const FIRST_WAIT_MS: u64 = 1_000;
pub const LONGEST_WAIT_MS: u64 = 30_000;
pub const REPLACE_WAITS_MS: [u64; 4] = [0, 30_000, 300_000, 1_800_000];

pub const fn join_wait_ms(failures: u32, draw: u32) -> u64 {
    let doublings = if failures < 5 { failures } else { 5 };
    let doubled = FIRST_WAIT_MS << doublings;
    let wait = if doubled < LONGEST_WAIT_MS {
        doubled
    } else {
        LONGEST_WAIT_MS
    };
    wait + ((wait / 2) * draw as u64) / u32::MAX as u64
}

pub const fn replace_wait_ms(tries: usize) -> u64 {
    let last = REPLACE_WAITS_MS.len() - 1;
    REPLACE_WAITS_MS[if tries < last { tries } else { last }]
}
