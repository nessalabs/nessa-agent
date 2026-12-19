use crate::error::DomainError;
use crate::transition::{
    CredentialLifecycle, CredentialTransitionCore, InitiatorCore, IssuanceCause,
    RevocationCauseCore, Supersession, TransitionCauseCore,
};

#[kani::proof]
fn proof_lifecycle_new_and_validity_bounds() {
    let issued_at: u64 = kani::any();
    let expires_at: Option<u64> = kani::any();
    let now: u64 = kani::any();

    match CredentialLifecycle::new(issued_at, expires_at) {
        Ok(lifecycle) => {
            assert_eq!(lifecycle.issued_at, issued_at);
            assert_eq!(lifecycle.expires_at, expires_at);
            assert_eq!(lifecycle.revoked_at, None);
            if let Some(expiry) = expires_at {
                assert!(expiry > issued_at);
                assert!(!lifecycle.is_valid_at(expiry));
            }
            assert!(lifecycle.is_valid_at(issued_at));
            let expected = now >= issued_at && expires_at.is_none_or(|e| now < e);
            assert_eq!(lifecycle.is_valid_at(now), expected);

            kani::cover!(expires_at.is_some() && lifecycle.is_valid_at(now));
            kani::cover!(expires_at.is_none() && lifecycle.is_valid_at(now));
            kani::cover!(now < issued_at && !lifecycle.is_valid_at(now));
            kani::cover!(expires_at.is_some_and(|e| now >= e) && !lifecycle.is_valid_at(now));
        }
        Err(DomainError::InvalidCredentialLifetime {
            issued_at: err_issued,
            expires_at: err_expires,
        }) => {
            assert_eq!(err_issued, issued_at);
            assert_eq!(expires_at, Some(err_expires));
            assert!(err_expires <= issued_at);
            kani::cover!(err_expires == issued_at);
            kani::cover!(err_expires < issued_at);
        }
        Err(_) => panic!("unexpected error variant"),
    }
}

#[kani::proof]
fn proof_revocation_monotonicity_and_idempotence() {
    let issued_at: u64 = kani::any();
    let expires_at: Option<u64> = kani::any();
    let Ok(mut lifecycle) = CredentialLifecycle::new(issued_at, expires_at) else {
        return;
    };

    let t1: u64 = kani::any();
    let t2: u64 = kani::any();
    let probe: u64 = kani::any();

    match lifecycle.record_revocation(t1) {
        Ok(changed) => {
            assert!(changed);
            assert!(t1 >= issued_at);
            assert_eq!(lifecycle.revoked_at, Some(t1));
            // Once revoked, never valid at any timestamp (even before t1).
            assert!(!lifecycle.is_valid_at(probe));
            // Second revocation is always a no-op and preserves t1, even if t2 < issued_at.
            assert_eq!(lifecycle.record_revocation(t2), Ok(false));
            assert_eq!(lifecycle.revoked_at, Some(t1));

            kani::cover!(probe < t1);
            kani::cover!(t2 < issued_at);
            kani::cover!(t2 > t1);
        }
        Err(DomainError::RevokedBeforeIssued {
            issued_at: err_issued,
            revoked_at: err_revoked,
        }) => {
            assert_eq!(err_issued, issued_at);
            assert_eq!(err_revoked, t1);
            assert!(t1 < issued_at);
            assert_eq!(lifecycle.revoked_at, None);
            kani::cover!(true);
        }
        Err(_) => panic!("unexpected error variant"),
    }
}

#[kani::proof]
fn proof_supersession_clamps_and_produces_valid_transition() {
    let issued_at: u64 = kani::any();
    let expires_at: Option<u64> = kani::any();
    let Ok(mut lifecycle) = CredentialLifecycle::new(issued_at, expires_at) else {
        return;
    };

    let cred_id: u8 = kani::any();
    let by: u8 = kani::any();
    kani::assume(by != cred_id);
    let at: u64 = kani::any();
    let at2: u64 = kani::any();
    let kind: Supersession = kani::any();
    let initiator: InitiatorCore<u8> = kani::any();

    let before = lifecycle;
    let first = lifecycle.record_supersession(at);
    assert_eq!(first, Some(at.max(issued_at)));
    assert_eq!(lifecycle.revoked_at, Some(at.max(issued_at)));
    assert!(lifecycle.revoked_at.unwrap() >= issued_at);
    assert!(!lifecycle.is_valid_at(issued_at));

    let transition = CredentialTransitionCore::new(
        cred_id,
        Some(before),
        lifecycle,
        TransitionCauseCore::Revoked(RevocationCauseCore::Superseded { by, kind }),
        initiator,
        at,
    );
    assert!(transition.is_ok());

    // Subsequent supersession is a no-op preserving the original revocation instant.
    assert_eq!(lifecycle.record_supersession(at2), None);
    assert_eq!(lifecycle.revoked_at, Some(at.max(issued_at)));

    kani::cover!(at < issued_at);
    kani::cover!(at >= issued_at);
}

#[kani::proof]
fn proof_transition_validation_invariants() {
    let cred_id: u8 = kani::any();
    let before: Option<CredentialLifecycle> = kani::any();
    let after: CredentialLifecycle = kani::any();
    let cause: TransitionCauseCore<u8> = kani::any();
    let initiator: InitiatorCore<u8> = kani::any();
    let at: u64 = kani::any();

    let result = CredentialTransitionCore::new(
        cred_id,
        before,
        after,
        cause.clone(),
        initiator.clone(),
        at,
    );

    match result {
        Ok(transition) => {
            assert_eq!(*transition.credential_id(), cred_id);
            assert_eq!(transition.before().copied(), before);
            assert_eq!(*transition.after(), after);
            assert_eq!(*transition.cause(), cause);
            assert_eq!(*transition.initiator(), initiator);
            assert_eq!(transition.at(), at);

            match cause {
                TransitionCauseCore::Issued(_) => {
                    assert!(before.is_none());
                    assert!(after.revoked_at.is_none());
                    assert_eq!(at, after.issued_at);
                    kani::cover!(true);
                }
                TransitionCauseCore::Revoked(RevocationCauseCore::Explicit) => {
                    let prior = before.unwrap();
                    assert!(prior.revoked_at.is_none());
                    assert_eq!(prior.issued_at, after.issued_at);
                    assert_eq!(prior.expires_at, after.expires_at);
                    assert_eq!(after.revoked_at, Some(at));
                    assert!(at >= after.issued_at);
                    kani::cover!(true);
                }
                TransitionCauseCore::Revoked(RevocationCauseCore::Superseded { by, .. }) => {
                    let prior = before.unwrap();
                    assert!(by != cred_id);
                    assert!(prior.revoked_at.is_none());
                    assert_eq!(prior.issued_at, after.issued_at);
                    assert_eq!(prior.expires_at, after.expires_at);
                    assert_eq!(after.revoked_at, Some(at.max(after.issued_at)));
                    kani::cover!(at < after.issued_at);
                    kani::cover!(at >= after.issued_at);
                }
            }
        }
        Err(DomainError::InvalidTransition { .. }) => {
            kani::cover!(matches!(cause, TransitionCauseCore::Issued(_)));
            kani::cover!(matches!(
                cause,
                TransitionCauseCore::Revoked(RevocationCauseCore::Explicit)
            ));
            kani::cover!(matches!(
                cause,
                TransitionCauseCore::Revoked(RevocationCauseCore::Superseded { by, .. })
                    if by == cred_id
            ));
        }
        Err(_) => panic!("unexpected error variant"),
    }
}

#[kani::proof]
fn proof_issuance_cause_transition_matches_fresh_lifecycle() {
    let cred_id: u8 = kani::any();
    let issued_at: u64 = kani::any();
    let expires_at: Option<u64> = kani::any();
    let cause: IssuanceCause = kani::any();
    let initiator: InitiatorCore<u8> = kani::any();

    if let Ok(lifecycle) = CredentialLifecycle::new(issued_at, expires_at) {
        let transition = CredentialTransitionCore::new(
            cred_id,
            None,
            lifecycle,
            TransitionCauseCore::Issued(cause),
            initiator,
            issued_at,
        );
        assert!(transition.is_ok());
        kani::cover!(true);
    }
}
