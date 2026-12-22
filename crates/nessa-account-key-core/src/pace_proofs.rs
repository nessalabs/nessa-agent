use crate::pace::{
    Ended, Pace, APPROVAL_WAIT_MS, FIRST_WAIT_MS, LONGEST_ASKED_MS, LONGEST_WAIT_MS,
};

fn any_ended() -> Ended {
    match kani::any::<u8>() {
        0 => Ended::Rested,
        1 => Ended::WaitsForApproval,
        2 => Ended::LeftWork,
        3 => Ended::Failed,
        _ => Ended::AskedToWait { ms: kani::any() },
    }
}

#[kani::proof]
fn proof_keyrun_003_every_wait_is_bounded_and_the_services_is_kept() {
    let before = Pace::any();
    let ended = any_ended();
    let now_ms: u64 = kani::any();
    kani::assume(now_ms < u64::MAX / 2);
    let after = before.after(ended, now_ms);
    let wait_ms = after.wait_ms(false, now_ms);
    let signalled_ms = after.wait_ms(true, now_ms);
    match ended {
        Ended::AskedToWait { ms } => {
            assert!(wait_ms >= ms.min(LONGEST_ASKED_MS) && wait_ms >= FIRST_WAIT_MS);
            assert!(wait_ms <= LONGEST_ASKED_MS);
            assert!(signalled_ms == wait_ms);
        }
        _ => {
            assert!((APPROVAL_WAIT_MS..=LONGEST_WAIT_MS).contains(&wait_ms));
            assert!(signalled_ms == 0);
        }
    }
    if ended == Ended::Failed {
        assert!(wait_ms >= FIRST_WAIT_MS);
    }
}
