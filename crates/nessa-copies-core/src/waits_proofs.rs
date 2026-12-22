use crate::waits::{wait_after, FIRST_WAIT, LONGEST_WAIT};

#[kani::proof]
fn proof_copy_010_waits_grow_and_stay_within_five_minutes() {
    let failed: u32 = kani::any();
    let wait = wait_after(failed);
    kani::cover!(wait == LONGEST_WAIT);
    assert!(wait >= FIRST_WAIT && wait <= LONGEST_WAIT);
    if let Some(next) = failed.checked_add(1) {
        assert!(wait_after(next) >= wait);
    }
}
