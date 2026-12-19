use crate::dial::{
    select_pinned_route, DialAction, DialFailureSource, DialLeg, DialRace, DialRaceError,
    PinnedDialRoute,
};

#[kani::proof]
fn proof_pinned_dial_route_priority() {
    let has_direct: bool = kani::any();
    let has_relay: bool = kani::any();

    let route = select_pinned_route(has_direct, has_relay);

    match (has_direct, has_relay) {
        (false, false) => assert_eq!(route, PinnedDialRoute::Refused),
        (true, false) => assert_eq!(route, PinnedDialRoute::DirectOnly),
        (false, true) => assert_eq!(route, PinnedDialRoute::RelayOnly),
        (true, true) => assert_eq!(route, PinnedDialRoute::RaceDirectThenRelay),
    }

    kani::cover!(route == PinnedDialRoute::Refused);
    kani::cover!(route == PinnedDialRoute::DirectOnly);
    kani::cover!(route == PinnedDialRoute::RelayOnly);
    kani::cover!(route == PinnedDialRoute::RaceDirectThenRelay);
}

#[kani::proof]
fn proof_dial_race_direct_first_and_relay_fallback() {
    let started_ms: u64 = kani::any();
    let timeout_ms: u64 = kani::any();
    let head_start_ms: u64 = kani::any();
    let has_direct: bool = kani::any();
    let stop_slice_ms: u64 = kani::any();

    let created = DialRace::new(started_ms, timeout_ms, head_start_ms, has_direct);

    if started_ms.checked_add(timeout_ms).is_none() {
        assert_eq!(created, Err(DialRaceError::TimeOverflow));
        kani::cover!(true);
        return;
    }

    let mut race = created.expect("non-overflowing deadline must construct DialRace");
    let deadline = started_ms + timeout_ms;
    assert_eq!(race.deadline_ms(), deadline);
    assert!(race.relay_at_ms() >= started_ms);
    assert!(race.relay_at_ms() <= deadline);

    // Stopped always aborts immediately regardless of time.
    let stopped_now: u64 = kani::any();
    assert_eq!(
        race.poll(stopped_now, true, stop_slice_ms),
        DialAction::Aborted
    );

    if has_direct {
        assert_eq!(race.running_legs(), 1);
        let t_before: u64 = kani::any();
        if t_before >= started_ms && t_before < race.relay_at_ms() {
            // While direct is within its head-start window, relay must NOT start.
            let action = race.poll(t_before, false, stop_slice_ms);
            match action {
                DialAction::Wait { wait_ms } => {
                    assert!(wait_ms <= race.relay_at_ms() - t_before);
                    assert!(wait_ms <= deadline - t_before);
                }
                _ => panic!("direct head-start window must wait, never start relay early"),
            }
            assert!(race.relay_pending());
            kani::cover!(true);

            // If direct refuses at t_before, relay becomes due immediately without waiting head_start.
            assert_eq!(race.on_leg_failed(DialLeg::Direct, t_before), None);
            assert_eq!(race.relay_at_ms(), t_before);
            assert_eq!(
                race.poll(t_before, false, stop_slice_ms),
                DialAction::StartRelay {
                    remaining_ms: deadline - t_before
                }
            );
            assert!(!race.relay_pending());
            assert_eq!(race.running_legs(), 1);

            // If relay also fails, relay's error takes precedence over direct's.
            assert_eq!(
                race.on_leg_failed(DialLeg::Relay, t_before),
                Some(DialFailureSource::Relay)
            );
            kani::cover!(true);
        }
    } else {
        assert_eq!(race.running_legs(), 0);
        assert_eq!(race.relay_at_ms(), started_ms);
        if timeout_ms > 0 {
            assert_eq!(
                race.poll(started_ms, false, stop_slice_ms),
                DialAction::StartRelay {
                    remaining_ms: timeout_ms
                }
            );
            assert!(!race.relay_pending());
            assert_eq!(race.running_legs(), 1);
            kani::cover!(true);
        } else {
            assert_eq!(
                race.poll(started_ms, false, stop_slice_ms),
                DialAction::Failed(DialFailureSource::TimedOut)
            );
            kani::cover!(true);
        }
    }
}

#[kani::proof]
fn proof_dial_race_failure_precedence_and_deadline_termination() {
    let started_ms: u64 = kani::any();
    let timeout_ms: u64 = kani::any();
    let head_start_ms: u64 = kani::any();
    let stop_slice_ms: u64 = kani::any();
    kani::assume(started_ms.checked_add(timeout_ms).is_some());

    let mut race = DialRace::new(started_ms, timeout_ms, head_start_ms, true).unwrap();
    let deadline = race.deadline_ms();

    // Deadline with no leg failure reports TimedOut.
    let at_or_after: u64 = kani::any();
    kani::assume(at_or_after >= deadline);
    assert_eq!(
        race.poll(at_or_after, false, stop_slice_ms),
        DialAction::Failed(DialFailureSource::TimedOut)
    );

    // Direct failure followed by deadline before relay finishes reports Direct.
    let _ = race.on_leg_failed(DialLeg::Direct, started_ms);
    assert_eq!(
        race.poll(at_or_after, false, stop_slice_ms),
        DialAction::Failed(DialFailureSource::Direct)
    );

    // Relay failure takes precedence over direct failure.
    let _ = race.on_leg_failed(DialLeg::Relay, started_ms);
    assert_eq!(
        race.poll(at_or_after, false, stop_slice_ms),
        DialAction::Failed(DialFailureSource::Relay)
    );

    kani::cover!(timeout_ms == 0);
    kani::cover!(timeout_ms > 0 && at_or_after > deadline);
}
