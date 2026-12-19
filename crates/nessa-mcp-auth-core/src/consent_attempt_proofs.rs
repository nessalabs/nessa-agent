use crate::consent_attempt::{
    attempt_expired, compute_attempt_deadline_ms, retirement_live, transition_deliver,
    CallbackRefusal, DeliverTransition, StageCore, ATTEMPT_TTL_MS,
};

#[kani::proof]
fn proof_deliver_is_single_use_and_browser_bound() {
    let stage: StageCore<u8, u8> = kani::any();
    let arriving: Option<u8> = kani::any();
    let denied: bool = kani::any();
    let failed_marker: u8 = kani::any();

    let first = transition_deliver(
        &stage,
        arriving.as_ref(),
        denied,
        || failed_marker,
        |a, b| a == b,
    );

    match (&stage, &first) {
        (StageCore::Open { .. }, DeliverTransition::Discard { refusal, .. }) => {
            assert_eq!(*refusal, CallbackRefusal::NoSuchAttempt);
        }
        (
            StageCore::Bound { binder },
            DeliverTransition::Accepted {
                next,
                denied: out_denied,
            },
        ) => {
            assert_eq!(arriving, Some(*binder));
            assert_eq!(*out_denied, denied);
            assert!(matches!(next, StageCore::Delivered { binder: b, .. } if b == binder));

            // Single-use: a second delivery on the Delivered stage must always be refused.
            let second_arriving: Option<u8> = kani::any();
            let second_denied: bool = kani::any();
            let second = transition_deliver(
                next,
                second_arriving.as_ref(),
                second_denied,
                || failed_marker,
                |a, b| a == b,
            );
            assert_eq!(
                second,
                DeliverTransition::Refused(CallbackRefusal::NoSuchAttempt)
            );
        }
        (StageCore::Bound { binder }, DeliverTransition::Discard { refusal, .. }) => {
            assert_ne!(arriving, Some(*binder));
            assert_eq!(*refusal, CallbackRefusal::OtherBrowser);
        }
        (
            StageCore::Delivered { .. } | StageCore::Shown { .. },
            DeliverTransition::Refused(refusal),
        ) => {
            assert_eq!(*refusal, CallbackRefusal::NoSuchAttempt);
        }
        _ => panic!("unexpected transition_deliver outcome"),
    }

    kani::cover!(matches!(first, DeliverTransition::Accepted { denied: false, .. }));
    kani::cover!(matches!(first, DeliverTransition::Accepted { denied: true, .. }));
    kani::cover!(matches!(
        first,
        DeliverTransition::Discard {
            refusal: CallbackRefusal::OtherBrowser,
            ..
        }
    ));
    kani::cover!(matches!(
        first,
        DeliverTransition::Discard {
            refusal: CallbackRefusal::NoSuchAttempt,
            ..
        }
    ));
    kani::cover!(matches!(
        first,
        DeliverTransition::Refused(CallbackRefusal::NoSuchAttempt)
    ));
}

#[kani::proof]
fn proof_attempt_deadline_and_expiry_overflow_free() {
    let start_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();

    let deadline_ms = compute_attempt_deadline_ms(start_ms);
    assert!(deadline_ms >= start_ms);
    if start_ms <= u64::MAX - ATTEMPT_TTL_MS {
        assert_eq!(deadline_ms, start_ms + ATTEMPT_TTL_MS);
    } else {
        assert_eq!(deadline_ms, u64::MAX);
    }

    let expired = attempt_expired(deadline_ms, now_ms);
    assert_eq!(expired, now_ms >= deadline_ms);
    assert!(attempt_expired(deadline_ms, u64::MAX));

    let retired_live = retirement_live(start_ms, now_ms);
    assert_eq!(retired_live, deadline_ms > now_ms);
    assert!(!retirement_live(start_ms, u64::MAX));

    kani::cover!(expired && start_ms > u64::MAX - ATTEMPT_TTL_MS);
    kani::cover!(!expired && start_ms <= u64::MAX - ATTEMPT_TTL_MS);
    kani::cover!(retired_live);
    kani::cover!(!retired_live);
}
