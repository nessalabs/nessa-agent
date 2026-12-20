use crate::visitor::{
    is_visitor_past_age, visitor_session_deadline_ms, GateFastPath, OfferState, StatementStamp,
    VisitorEndSlot, VisitorGateState,
};

#[kani::proof]
fn proof_visit_014_gate_no_stale_allow_and_deny_logged_once() {
    let mut gate = VisitorGateState::new();
    let gen1: u64 = kani::any();
    let until1: u64 = kani::any();
    let now1: u64 = kani::any();
    let gen2: u64 = kani::any();
    let now2: u64 = kani::any();

    assert_eq!(gate.decide_fast_path(gen1, now1), GateFastPath::Evaluate);

    gate.record_allow(gen1, until1);
    let fast = gate.decide_fast_path(gen2, now2);
    assert_eq!(
        fast == GateFastPath::AllowCached,
        gen2 == gen1 && now2 < until1
    );

    let first_deny = gate.record_deny(gen2);
    assert!(first_deny);
    assert_eq!(gate.denied_count(), 1);
    assert_eq!(gate.decide_fast_path(gen2, now2), GateFastPath::Evaluate);

    let second_deny = gate.record_deny(gen2);
    assert!(!second_deny);
    assert_eq!(gate.denied_count(), 1);

    kani::cover!(fast == GateFastPath::AllowCached);
    kani::cover!(fast == GateFastPath::Evaluate && gen2 != gen1);
    kani::cover!(fast == GateFastPath::Evaluate && gen2 == gen1 && now2 >= until1);
}

#[kani::proof]
fn proof_visit_004_offer_state_monotonic_and_dial_bounds() {
    let prev: Option<OfferState> = kani::any();
    let dialed: u64 = kani::any();

    if let Some(entry) = prev {
        kani::assume(entry.revision < u64::MAX - 2);
        kani::assume(entry.mark <= entry.revision);
    }

    let offered = OfferState::apply_offer(prev);
    assert!(offered.live);
    if let Some(entry) = prev {
        if entry.live {
            assert_eq!(offered.revision, entry.revision);
        } else {
            assert_eq!(offered.revision, entry.revision + 1);
        }
    } else {
        assert_eq!(offered.revision, 1);
    }

    assert_eq!(
        offered.admits(dialed),
        offered.mark < dialed && dialed <= offered.revision
    );

    let withdrawn = OfferState::apply_withdraw(Some(offered)).unwrap();
    assert!(!withdrawn.live);
    assert_eq!(withdrawn.mark, offered.revision);
    assert!(!withdrawn.admits(dialed));

    let reoffered = OfferState::apply_offer(Some(withdrawn));
    assert!(reoffered.live);
    assert_eq!(reoffered.revision, offered.revision + 1);
    assert!(!reoffered.admits(offered.revision));
    assert!(reoffered.admits(reoffered.revision));

    kani::cover!(prev.is_none());
    kani::cover!(prev.is_some_and(|e| e.live));
    kani::cover!(prev.is_some_and(|e| !e.live));
    kani::cover!(offered.admits(dialed));
    kani::cover!(!offered.admits(dialed));
}

#[kani::proof]
fn proof_visit_004_offer_state_restore_preserves_live_mark_and_fences() {
    let prev: Option<OfferState> = kani::any();
    let view_rev: u64 = kani::any();
    let floor: u64 = kani::any();

    if let Some(entry) = prev {
        kani::assume(entry.revision < u64::MAX - 2);
        kani::assume(entry.mark <= entry.revision);
    }
    kani::assume(view_rev < u64::MAX - 2);
    kani::assume(floor < u64::MAX - 2);

    let seeded = OfferState::seed_from_view(prev, view_rev);
    if let (Some(before), Some(after)) = (prev, seeded) {
        assert!(after.mark <= after.revision);
        if before.live {
            assert_eq!(after.mark, before.mark);
            assert!(after.live);
        }
    }

    let (restored, published) = OfferState::restore_live(seeded, floor);
    assert!(restored.live);
    assert!(restored.mark <= restored.revision);
    if let Some(before) = seeded {
        if before.live {
            assert_eq!(restored, before);
            assert!(!published);
        } else {
            assert!(published);
            assert!(restored.revision > before.revision);
            assert_eq!(restored.mark, before.mark);
        }
    }

    let floored = OfferState::seed_withdrawn_floor(prev, floor);
    if let (Some(before), Some(after)) = (prev, floored) {
        assert!(after.mark <= after.revision);
        if before.live {
            assert_eq!(after, before);
        } else if floor > 0 {
            assert!(!after.live);
            assert!(after.revision >= floor);
            assert!(after.mark >= before.mark);
        }
    }

    kani::cover!(seeded.is_some_and(|e| e.live) && !published);
    kani::cover!(seeded.is_some_and(|e| !e.live) && published);
    kani::cover!(seeded.is_none() && published);
}

#[kani::proof]
fn proof_visit_011_statement_stamp_ordering_asymmetric() {
    let a: StatementStamp = kani::any();
    let b: StatementStamp = kani::any();

    assert_eq!(a.is_older_than(b), b.is_strictly_newer_than(a));
    if a.is_older_than(b) {
        assert!(!b.is_older_than(a));
        assert!(!a.is_strictly_newer_than(b));
    }
    if a == b {
        assert!(!a.is_older_than(b));
        assert!(!a.is_strictly_newer_than(b));
    }

    kani::cover!(a.is_older_than(b));
    kani::cover!(a.is_strictly_newer_than(b));
    kani::cover!(a == b);
}

#[kani::proof]
fn proof_visit_012_age_deadline_blocks_past_expiry_and_view_age() {
    let now_ms: u64 = kani::any();
    let statement_until_ms: u64 = kani::any();
    let view_signed_at_ms: u64 = kani::any();
    let max_age_ms: u64 = kani::any();

    let deadline = visitor_session_deadline_ms(statement_until_ms, view_signed_at_ms, max_age_ms);
    let past = is_visitor_past_age(now_ms, statement_until_ms, view_signed_at_ms, max_age_ms);

    assert!(deadline <= statement_until_ms);
    assert!(deadline <= view_signed_at_ms.saturating_add(max_age_ms));
    if now_ms >= statement_until_ms || now_ms >= view_signed_at_ms.saturating_add(max_age_ms) {
        assert!(past);
    } else {
        assert!(!past);
    }

    kani::cover!(past && now_ms >= statement_until_ms);
    kani::cover!(past && now_ms < statement_until_ms);
    kani::cover!(!past);
}

#[kani::proof]
fn proof_visit_010_end_slot_at_most_one_end() {
    let mut slot = VisitorEndSlot::admitted();
    let attempts: u8 = kani::any();
    kani::assume(attempts <= 4);

    assert!(slot.can_call());
    let mut ended_times: u8 = 0;
    let mut i: u8 = 0;
    while i < attempts {
        if slot.end_once() {
            ended_times += 1;
        }
        assert!(!slot.can_call());
        i += 1;
    }

    if attempts > 0 {
        assert_eq!(ended_times, 1);
        assert_eq!(slot.end_count(), 1);
        assert!(!slot.can_call());
    } else {
        assert_eq!(ended_times, 0);
        assert_eq!(slot.end_count(), 0);
        assert!(slot.can_call());
    }

    kani::cover!(attempts == 0);
    kani::cover!(attempts == 1);
    kani::cover!(attempts >= 2);
}
