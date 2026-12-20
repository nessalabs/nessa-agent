use super::decision_voice_lease::{
    auto_pick_due_ms, effective_pause_end_ms, renew_deadline_ms, CALL_LEASE_DURATION_MS,
};

#[kani::proof]
fn proof_renew_deadline_ms_bounded_and_monotone() {
    let now_ms = kani::any::<u64>();
    let grant_expires_at_ms = kani::any::<u64>();
    kani::assume(now_ms <= grant_expires_at_ms);

    let next = renew_deadline_ms(now_ms, grant_expires_at_ms);
    assert!(next >= now_ms);
    assert!(next <= grant_expires_at_ms);
    assert!(next <= now_ms.saturating_add(CALL_LEASE_DURATION_MS));
    kani::cover!(next == grant_expires_at_ms);
    kani::cover!(next < grant_expires_at_ms);
}

#[kani::proof]
fn proof_auto_pick_due_ms_restarts_in_full_from_pause_end() {
    let shown_at_ms = kani::any::<u64>();
    let stored_end = kani::any::<Option<u64>>();
    let expired_end = kani::any::<Option<u64>>();
    let wait_ms = kani::any::<u64>();

    let pause_end = effective_pause_end_ms(stored_end, expired_end);
    if let (Some(s), Some(p)) = (stored_end, pause_end) {
        assert!(p >= s);
    }
    if let (Some(e), Some(p)) = (expired_end, pause_end) {
        assert!(p >= e);
    }

    let due = auto_pick_due_ms(shown_at_ms, pause_end, wait_ms);
    if let Some(ended) = pause_end {
        if ended <= u64::MAX - wait_ms {
            assert!(due >= ended + wait_ms);
        }
        kani::cover!(ended > shown_at_ms);
    }
    if shown_at_ms <= u64::MAX - wait_ms {
        assert!(due >= shown_at_ms + wait_ms);
    }
    kani::cover!(pause_end.is_none());
}
