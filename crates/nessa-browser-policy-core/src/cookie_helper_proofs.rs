use crate::cookie_helper::{
    cookie_octet, desk_finished, desk_not_set, desk_reset, slot_navigate, validate_cookie_value,
    FixedWaiting, HelperSlot, RunFault, RunId, SlotFinished, SlotNavigated, SlotPhase,
    WaitingList, HELPER_RETRY_MS, MAX_CACHE_SECONDS, MIN_CACHE_SECONDS,
};

#[kani::proof]
fn proof_cookie_helper_stale_result_rejected_after_duplicate_and_replace() {
    let mut slots = [
        HelperSlot::<FixedWaiting<u8, 4>>::cold(),
        HelperSlot::<FixedWaiting<u8, 4>>::cold(),
    ];
    let mut next_run: u64 = 1;

    let slot_idx: usize = if kani::any() { 0 } else { 1 };
    let surface: u8 = kani::any();
    let t0: u64 = kani::any();
    let t1: u64 = kani::any();
    let t2: u64 = kani::any();
    let cache_seconds: u32 = kani::any();
    kani::assume((MIN_CACHE_SECONDS..=MAX_CACHE_SECONDS).contains(&cache_seconds));

    let started = slot_navigate(&mut slots[slot_idx], surface, t0, &mut next_run);
    let SlotNavigated::Start(r1) = started else {
        panic!("cold slot must start a run");
    };

    // Unknown run id is always stale and leaves slot untouched.
    let foreign_raw: u64 = kani::any();
    kani::assume(foreign_raw != r1.get());
    let foreign_outcome: Result<(), RunFault> = if kani::any() {
        Ok(())
    } else {
        Err(kani::any())
    };
    let foreign = desk_finished(
        &mut slots,
        RunId::from_raw(foreign_raw),
        foreign_outcome,
        |_| cache_seconds,
        t1,
    );
    assert_eq!(foreign, SlotFinished::Stale);
    assert!(slots[slot_idx].is_running(r1));

    // Finish r1 (either Ok or Err).
    let first_ok: bool = kani::any();
    let first_outcome = if first_ok { Ok(()) } else { Err(kani::any()) };
    let res1 = desk_finished(&mut slots, r1, first_outcome, |_| cache_seconds, t1);
    if first_ok {
        assert!(matches!(res1, SlotFinished::Inject { index, run, .. } if index == slot_idx && run == r1));
    } else {
        assert!(matches!(res1, SlotFinished::Failed { index, .. } if index == slot_idx));
    }

    // Duplicate delivery of r1 MUST be rejected as Stale.
    let dup = desk_finished(&mut slots, r1, Ok(()), |_| cache_seconds, t2);
    assert_eq!(dup, SlotFinished::Stale);

    // Replace/reset while a new run r2 is in flight MUST make r2 stale,
    // and next_run is never rewound so r2 != r1.
    desk_reset(&mut slots);
    let started2 = slot_navigate(&mut slots[slot_idx], surface, t2, &mut next_run);
    let SlotNavigated::Start(r2) = started2 else {
        panic!("reset slot must start a new run");
    };
    assert!(r2 > r1);
    desk_reset(&mut slots);
    let after_reset = desk_finished(&mut slots, r2, Ok(()), |_| cache_seconds, t2);
    assert_eq!(after_reset, SlotFinished::Stale);

    kani::cover!(first_ok);
    kani::cover!(!first_ok);
    kani::cover!(slot_idx == 0);
    kani::cover!(slot_idx == 1);
}

#[kani::proof]
fn proof_cookie_helper_single_reload_and_freshness_backoff() {
    let mut slots = [HelperSlot::<FixedWaiting<u8, 4>>::cold()];
    let mut next_run: u64 = 1;

    let s1: u8 = kani::any();
    let s2: u8 = kani::any();
    let t_start: u64 = kani::any();
    let t_finish: u64 = kani::any();
    let t_probe: u64 = kani::any();
    let cache_seconds: u32 = kani::any();
    kani::assume((MIN_CACHE_SECONDS..=MAX_CACHE_SECONDS).contains(&cache_seconds));

    // First navigation starts a run and queues s1 once.
    let SlotNavigated::Start(r1) = slot_navigate(&mut slots[0], s1, t_start, &mut next_run) else {
        panic!("cold slot must start");
    };
    // Duplicate navigation by s1 while running MUST wait and NOT duplicate s1 or start a 2nd run.
    assert_eq!(
        slot_navigate(&mut slots[0], s1, t_start, &mut next_run),
        SlotNavigated::Waiting
    );
    // Navigation by s2 while running MUST wait without starting a 2nd run.
    assert_eq!(
        slot_navigate(&mut slots[0], s2, t_start, &mut next_run),
        SlotNavigated::Waiting
    );

    let finished = desk_finished(&mut slots, r1, Ok(()), |_| cache_seconds, t_finish);
    let SlotFinished::Inject { waiting, .. } = finished else {
        panic!("active run with Ok outcome must inject");
    };

    // Single-reload invariant: every waiting surface appears at most once (exact count == 1).
    assert_eq!(waiting.count(&s1), 1);
    assert_eq!(waiting.count(&s2), 1);
    if s1 == s2 {
        assert_eq!(waiting.len(), 1);
    } else {
        assert_eq!(waiting.len(), 2);
    }

    // While fresh (t_probe < until), navigating returns Nothing (no second run / reload).
    let until = t_finish.saturating_add(u64::from(cache_seconds) * 1000);
    let nav_after = slot_navigate(&mut slots[0], s1, t_probe, &mut next_run);
    if t_probe < until {
        assert_eq!(nav_after, SlotNavigated::Nothing);
        assert!(matches!(slots[0].phase(), SlotPhase::Fresh { run, .. } if *run == r1));

        // If host reports not_set, slot transitions to Failed(NotSet) and suppresses retry until backoff.
        assert!(desk_not_set(&mut slots, r1, t_probe));
        assert_eq!(slots[0].last_fault(), Some(RunFault::NotSet));
        let retry_until = t_probe.saturating_add(HELPER_RETRY_MS);
        if t_probe < retry_until {
            assert_eq!(
                slot_navigate(&mut slots[0], s1, t_probe, &mut next_run),
                SlotNavigated::Nothing
            );
        }
    } else {
        let SlotNavigated::Start(r2) = nav_after else {
            panic!("expired fresh slot must start a new run");
        };
        assert!(r2 > r1);
    }

    kani::cover!(s1 == s2);
    kani::cover!(s1 != s2);
    kani::cover!(t_probe < until);
    kani::cover!(t_probe >= until);
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_validate_cookie_value_rejects_control_and_empty() {
    let buf: [u8; 6] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());

    let input = &buf[..len];
    if let Some(validated) = validate_cookie_value(input) {
        assert!(!validated.is_empty());
        assert!(validated.len() <= len);
        let mut i = 0;
        while i < validated.len() {
            let b = validated[i];
            assert!(cookie_octet(b));
            assert!(b != b'\r' && b != b'\n' && b != 0 && b != b';' && b != b' ' && b != b'"');
            i += 1;
        }
    }

    kani::cover!(validate_cookie_value(input).is_some());
    kani::cover!(validate_cookie_value(input).is_none());
    kani::cover!(len >= 2 && input[len - 1] == b'\n' && validate_cookie_value(input).is_some());
}
