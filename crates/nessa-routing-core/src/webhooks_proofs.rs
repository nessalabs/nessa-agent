use crate::webhooks::{
    check_queue_position, evaluate_cursor_advance_for_queue, evaluate_cursor_source_for_queue,
    evaluate_source_after, retry_delay_ms, CursorAdvance, CursorError, CursorSourceDecision,
    CursorState, DeliveryError, DeliveryState, LifecycleError, Observation, Outcome, Phase,
    RegistrationLifecycleCore, RegistrationPhase, SourceAfterDecision, MAX_ATTEMPTS,
};

fn any_observation() -> Observation {
    match kani::any::<u8>() % 5 {
        0 => Observation::Success,
        1 => Observation::Retryable,
        2 => Observation::Rejected,
        3 => Observation::TimedOut,
        _ => Observation::Unknown,
    }
}

#[kani::proof]
fn proof_webhook_delivery_retry_monotonicity_and_overflow_safety() {
    let epoch: u64 = kani::any();
    let wrong_epoch: u64 = kani::any();
    kani::assume(wrong_epoch != epoch);
    let t0: u64 = kani::any();
    let t1: u64 = kani::any();
    let obs = any_observation();

    // Retry delays are strictly increasing for attempts 1..MAX_ATTEMPTS and None outside.
    assert_eq!(retry_delay_ms(0), None);
    assert_eq!(retry_delay_ms(MAX_ATTEMPTS), None);
    let d1 = retry_delay_ms(1).unwrap();
    let d2 = retry_delay_ms(2).unwrap();
    let d3 = retry_delay_ms(3).unwrap();
    let d4 = retry_delay_ms(4).unwrap();
    assert!(d1 < d2 && d2 < d3 && d3 < d4);

    let queued = DeliveryState::queued(epoch);
    assert_eq!(queued.attempts(), 0);
    assert_eq!(queued.timestamp_ms(), None);
    assert_eq!(
        DeliveryState::restore(epoch, queued.phase(), queued.attempts(), queued.timestamp_ms()),
        Ok(queued)
    );

    // Wrong epoch is always refused.
    assert_eq!(queued.admit(wrong_epoch, t0), Err(DeliveryError::WrongEpoch));

    // Admit increments attempts by 1 and pins timestamp_ms.
    let sending = queued.admit(epoch, t0).expect("queued delivery admits");
    assert_eq!(sending.phase(), Phase::Sending);
    assert_eq!(sending.attempts(), 1);
    assert_eq!(sending.timestamp_ms(), Some(t0));
    assert_eq!(
        DeliveryState::restore(
            epoch,
            sending.phase(),
            sending.attempts(),
            sending.timestamp_ms()
        ),
        Ok(sending)
    );

    // Observe the live attempt.
    match sending.observed(obs, t1) {
        Ok(next) => {
            assert_eq!(next.attempts(), sending.attempts());
            assert_eq!(next.timestamp_ms(), Some(t0));
            assert_eq!(
                DeliveryState::restore(epoch, next.phase(), next.attempts(), next.timestamp_ms()),
                Ok(next)
            );
            match next.phase() {
                Phase::Retry { due_at_ms } => {
                    assert_eq!(obs, Observation::Retryable);
                    assert_eq!(due_at_ms, t1 + d1);
                    assert!(due_at_ms > t1);
                    // Premature admission is rejected.
                    let early: u64 = kani::any();
                    if early < due_at_ms {
                        assert_eq!(next.admit(epoch, early), Err(DeliveryError::NotReady));
                        kani::cover!(true);
                    }
                    // Admission at or after due_at_ms preserves original timestamp_ms and increments attempts.
                    let retry_sending = next.admit(epoch, due_at_ms).expect("due retry admits");
                    assert_eq!(retry_sending.attempts(), 2);
                    assert_eq!(retry_sending.timestamp_ms(), Some(t0));
                    kani::cover!(true);
                }
                Phase::Terminal(_) => {
                    // Terminal phases are absorbing.
                    assert_eq!(next.admit(epoch, t1), Err(DeliveryError::NotReady));
                    assert_eq!(
                        next.observed(obs, t1),
                        Err(DeliveryError::InvalidTransition)
                    );
                    assert_eq!(next.not_dispatched(), Err(DeliveryError::InvalidTransition));
                    assert_eq!(next.refused(), Err(DeliveryError::InvalidTransition));
                    assert_eq!(next.recovered(), next);
                    kani::cover!(true);
                }
                Phase::Queued | Phase::Sending => {
                    panic!("observed must transition to Retry or Terminal")
                }
            }
        }
        Err(DeliveryError::TimeOverflow) => {
            assert_eq!(obs, Observation::Retryable);
            assert!(t1.checked_add(d1).is_none());
            kani::cover!(true);
        }
        Err(_) => panic!("valid Sending observation only fails on TimeOverflow"),
    }

    // Restart recovery turns Sending into Terminal(Unknown) while preserving attempts & timestamp.
    let recovered = sending.recovered();
    assert_eq!(recovered.phase(), Phase::Terminal(Outcome::Unknown));
    assert_eq!(recovered.attempts(), 1);
    assert_eq!(recovered.timestamp_ms(), Some(t0));
}

#[kani::proof]
fn proof_webhook_delivery_exhausts_at_max_attempts() {
    let epoch: u64 = kani::any();
    let t0: u64 = kani::any();
    let t_obs: u64 = kani::any();

    let at_max = DeliveryState::restore(epoch, Phase::Sending, MAX_ATTEMPTS, Some(t0))
        .expect("MAX_ATTEMPTS in Sending is valid");
    let finished = at_max
        .observed(Observation::Retryable, t_obs)
        .expect("MAX_ATTEMPTS retryable terminates without overflow");
    assert_eq!(finished.phase(), Phase::Terminal(Outcome::NotSent));
    assert_eq!(finished.attempts(), MAX_ATTEMPTS);
    assert_eq!(finished.admit(epoch, t_obs), Err(DeliveryError::NotReady));

    kani::cover!(t_obs == u64::MAX);
    kani::cover!(t_obs == 0);
}

#[kani::proof]
fn proof_webhook_registration_lifecycle_monotonic_and_first_cause() {
    let fact_expiry: u8 = kani::any();
    let fact_revoked: u8 = kani::any();
    let fact_second_expiry: u8 = kani::any();
    kani::assume(fact_expiry != fact_revoked);

    let active: RegistrationLifecycleCore<u8> = RegistrationLifecycleCore::active();
    assert!(active.retains_queued());
    assert_eq!(active.stop_observed(), Err(LifecycleError::ObservationRequired));

    // Path 1: Active -> ExpiryObserved -> Stopped (via revoke or stop_observed) keeps first expiry fact.
    let (observed, change1) = active.observe_expiry(|| fact_expiry);
    assert_eq!(observed.phase(), RegistrationPhase::ExpiryObserved);
    assert!(observed.retains_queued());
    assert!(change1.is_some());
    assert_eq!(observed.observation(), Some(&fact_expiry));

    // Repeated expiry observation is a no-op and keeps first fact.
    let (observed_again, change_dup) = observed.observe_expiry(|| fact_second_expiry);
    assert_eq!(observed_again, observed);
    assert!(change_dup.is_none());

    // Revocation after expiry keeps the original expiry fact.
    let (stopped_from_revoke, change_stop) = observed.stop_revoked(|| fact_revoked);
    assert_eq!(stopped_from_revoke.phase(), RegistrationPhase::Stopped);
    assert!(!stopped_from_revoke.retains_queued());
    assert!(change_stop.is_some());
    assert_eq!(stopped_from_revoke.stopped(), Some(&fact_expiry));

    // Stopped is absorbing.
    let (after_exp, c1) = stopped_from_revoke.observe_expiry(|| fact_second_expiry);
    let (after_rev, c2) = stopped_from_revoke.stop_revoked(|| fact_revoked);
    let (after_obs, c3) = stopped_from_revoke.stop_observed().unwrap();
    assert_eq!(after_exp, stopped_from_revoke);
    assert_eq!(after_rev, stopped_from_revoke);
    assert_eq!(after_obs, stopped_from_revoke);
    assert!(c1.is_none() && c2.is_none() && c3.is_none());

    // Path 2: Active -> Stopped directly via revocation records the revocation fact.
    let (direct_stopped, change_direct) = active.stop_revoked(|| fact_revoked);
    assert_eq!(direct_stopped.phase(), RegistrationPhase::Stopped);
    assert!(!direct_stopped.retains_queued());
    assert!(change_direct.is_some());
    assert_eq!(direct_stopped.stopped(), Some(&fact_revoked));

    kani::cover!(true);
}

#[kani::proof]
fn proof_webhook_cursor_monotonicity_and_overflow_safety() {
    let has_current: bool = kani::any();
    let prior_pos: u64 = kani::any();
    let reset_required: bool = kani::any();
    let expected_after: u64 = kani::any();
    let position: u64 = kani::any();
    let same_source: bool = kani::any();
    let expected_matches_current_source: bool = kani::any();
    let capture_matches_reset: bool = kani::any();
    let has_capture: bool = kani::any();
    let current_cursor_count: usize = kani::any();
    let max_cursors: usize = kani::any();

    let current = if has_current {
        Some(CursorState {
            position: prior_pos,
            reset_required,
        })
    } else {
        None
    };

    // Position check never overflows and requires position == expected_after + 1 >= 1.
    let pos_ok = check_queue_position(expected_after, position);
    if expected_after == u64::MAX {
        assert_eq!(pos_ok, Err(CursorError::Invalid));
        kani::cover!(true);
    } else if position == expected_after + 1 {
        assert_eq!(pos_ok, Ok(()));
        assert!(position >= 1);
        assert!(position > expected_after);
        kani::cover!(true);
    } else {
        assert_eq!(pos_ok, Err(CursorError::Invalid));
    }

    // Phase 1 (pre-dedup): reset freeze, capture/reset correlation, and source-replacement detection.
    let source_decision = evaluate_cursor_source_for_queue(
        current,
        same_source,
        expected_matches_current_source,
        capture_matches_reset,
        has_capture,
    );
    match source_decision {
        Ok(CursorSourceDecision::Continue) => {
            if let Some(prior) = current {
                assert!(!prior.reset_required);
                assert!(same_source);
                assert!(capture_matches_reset);
            } else {
                assert!(!has_capture);
            }
            kani::cover!(true);
        }
        Ok(CursorSourceDecision::ObserveSourceReset) => {
            let prior = current.expect("source reset requires a prior cursor");
            assert!(!prior.reset_required);
            assert!(!same_source);
            assert!(expected_matches_current_source);
            assert!(capture_matches_reset);
            kani::cover!(true);
        }
        Err(CursorError::ResetRequired) => {
            let prior = current.expect("ResetRequired requires a prior cursor");
            assert!(prior.reset_required);
            kani::cover!(true);
        }
        Err(CursorError::Conflict) => {
            kani::cover!(true);
        }
        Err(CursorError::Invalid | CursorError::Capacity) => {
            panic!("phase 1 source check only returns ResetRequired or Conflict on error");
        }
    }

    // Phase 2 (post-dedup): strict contiguous advance, CAS, reset freeze, and capacity bound.
    let advance_decision = evaluate_cursor_advance_for_queue(
        current,
        expected_after,
        position,
        current_cursor_count,
        max_cursors,
    );
    match advance_decision {
        Ok(CursorAdvance {
            next_position,
            is_new_cursor,
        }) => {
            assert!(next_position >= 1);
            assert_eq!(expected_after.checked_add(1), Some(next_position));
            if let Some(prior) = current {
                assert!(!is_new_cursor);
                assert!(!prior.reset_required);
                assert_eq!(prior.position, expected_after);
                assert!(next_position > prior.position);
                kani::cover!(true);
            } else {
                assert!(is_new_cursor);
                assert_eq!(expected_after, 0);
                assert_eq!(next_position, 1);
                assert!(current_cursor_count < max_cursors);
                kani::cover!(true);
            }
        }
        Err(CursorError::ResetRequired) => {
            let prior = current.expect("ResetRequired requires a prior cursor");
            assert!(prior.reset_required);
            kani::cover!(true);
        }
        Err(CursorError::Capacity) => {
            assert!(current.is_none());
            assert!(current_cursor_count >= max_cursors);
            kani::cover!(true);
        }
        Err(CursorError::Invalid | CursorError::Conflict) => {
            kani::cover!(true);
        }
    }

    // source_after never rewinds or ignores reset_required.
    match evaluate_source_after(current, same_source) {
        Ok(SourceAfterDecision::ResumeAt(pos)) => match current {
            None => assert_eq!(pos, 0),
            Some(prior) => {
                assert!(!prior.reset_required);
                assert!(same_source);
                assert_eq!(pos, prior.position);
            }
        },
        Ok(SourceAfterDecision::ObserveSourceReset) => {
            let prior = current.unwrap();
            assert!(!prior.reset_required);
            assert!(!same_source);
        }
        Err(CursorError::ResetRequired) => {
            assert!(current.unwrap().reset_required);
        }
        Err(_) => panic!("evaluate_source_after only returns ResetRequired on error"),
    }
}
