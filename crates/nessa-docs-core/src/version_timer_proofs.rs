use crate::version_timer::{VersionTimer, VERSION_AFTER_MS};

#[kani::proof]
fn proof_livedoc_003_typing_is_due_a_version_five_minutes_after_its_first_change() {
    let first: u64 = kani::any();
    let later: u64 = kani::any();
    let now: u64 = kani::any();
    let mut timer = VersionTimer::default();
    assert!(!timer.is_due(now));
    timer.changed(first);
    timer.changed(later);
    let due = timer.is_due(now);
    kani::cover!(due);
    kani::cover!(!due && now > first);
    assert_eq!(due, now >= first && now - first >= VERSION_AFTER_MS);
    timer.versioned();
    assert!(!timer.is_due(now));
}
