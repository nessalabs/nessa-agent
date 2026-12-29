use crate::pace::{
    Ended, Pace, ServicePause, APPROVAL_WAIT_MS, FIRST_WAIT_MS, LONGEST_ASKED_MS, LONGEST_WAIT_MS,
};

fn any_ended() -> Ended {
    match kani::any::<u8>() {
        0 => Ended::Rested,
        1 => Ended::WaitsForApproval,
        2 => Ended::LeftWork,
        _ => Ended::Failed,
    }
}

#[kani::proof]
fn proof_keyrun_003_every_wait_is_bounded() {
    let ended = any_ended();
    let now_ms: u64 = kani::any();
    kani::assume(now_ms < u64::MAX / 2);
    let after = Pace::any().after(ended, now_ms);
    let wait_ms = after.wait_ms(false, now_ms);
    kani::cover!(ended == Ended::WaitsForApproval && wait_ms == APPROVAL_WAIT_MS);
    kani::cover!(ended == Ended::Failed && wait_ms == FIRST_WAIT_MS);
    kani::cover!(ended == Ended::Failed && wait_ms == LONGEST_WAIT_MS);
    assert!((APPROVAL_WAIT_MS..=LONGEST_WAIT_MS).contains(&wait_ms));
    assert!(after.wait_ms(true, now_ms) == 0);
    if ended == Ended::Failed {
        assert!(wait_ms >= FIRST_WAIT_MS);
    }
}

#[kani::proof]
fn proof_keyrun_003_the_services_pause_is_kept_and_bounded() {
    let now_ms: u64 = kani::any();
    let later_ms: u64 = kani::any();
    let (ms, next_ms): (u64, u64) = (kani::any(), kani::any());
    kani::assume(now_ms < u64::MAX / 2 && later_ms >= now_ms);
    let before = ServicePause::any();
    kani::assume(before.left_ms(now_ms) <= LONGEST_ASKED_MS);
    let after = before.asked(ms, now_ms);
    let left_ms = after.left_ms(now_ms);
    kani::cover!(ms > LONGEST_ASKED_MS && left_ms == LONGEST_ASKED_MS);
    kani::cover!(before.left_ms(now_ms) > ms && left_ms > ms);
    kani::cover!(later_ms > now_ms && after.left_ms(later_ms) > 0);
    assert!(left_ms >= ms.min(LONGEST_ASKED_MS) && left_ms <= LONGEST_ASKED_MS);
    assert!(after.left_ms(later_ms) == left_ms.saturating_sub(later_ms - now_ms));
    assert!(after.asked(next_ms, later_ms).left_ms(later_ms) >= after.left_ms(later_ms));
}
