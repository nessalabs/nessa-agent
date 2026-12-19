use crate::machine::{
    expired, Admission, AttemptCore, CommandCore, Deletion, Obligation, Phase, Publication,
    RefreshActivity, Refusal, RemoteObservation, RevokeCause, ServerAuthCore, Settlement,
    TokenAvailability,
};

type TestAuth = ServerAuthCore<u8, u8, ()>;

fn symbolic_auth() -> TestAuth {
    let mut auth = TestAuth::consent_needed(kani::any(), kani::any::<u8>(), kani::any::<u8>());
    auth.phase = kani::any();
    auth.generation = kani::any();
    auth.expires_at_ms = kani::any();
    auth.secret_present = kani::any();
    auth.candidate_retained = kani::any();
    auth.refresh_dispatched = kani::any();
    auth.dispatch_fenced = kani::any();
    auth.attempt = kani::any();
    auth.next_attempt = kani::any();
    auth
}

fn assert_auth_unchanged(after: &TestAuth, before: &TestAuth) {
    assert_eq!(after, before);
}

#[kani::proof]
fn proof_callback_is_single_use_and_resource_bound() {
    let server: u8 = kani::any();
    let name: u8 = kani::any();
    let bound_resource: u8 = kani::any();
    let attempt_id: u64 = kani::any();
    let bound_state: u8 = kani::any();
    let deadline_ms: u64 = kani::any();
    let already_consumed: bool = kani::any();

    let mut auth = TestAuth::consent_needed(server, name, bound_resource);
    auth.phase = Phase::PendingConsent {
        attempt: attempt_id,
    };
    auth.attempt = Some(AttemptCore {
        id: attempt_id,
        state: bound_state,
        deadline_ms,
        consumed: already_consumed,
    });

    let cb_state: u8 = kani::any();
    let cb_now_ms: u64 = kani::any();
    let cb_denied: bool = kani::any();
    let cb_resource: u8 = kani::any();

    let first = auth.step_core(CommandCore::Callback {
        state: cb_state,
        now_ms: cb_now_ms,
        denied: cb_denied,
        resource: cb_resource,
    });

    if already_consumed || cb_state != bound_state || cb_resource != bound_resource {
        assert_eq!(first.refusal, Some(Refusal::StaleCallback));
        assert_auth_unchanged(&first.auth, &auth);
    } else if cb_now_ms > deadline_ms {
        assert_eq!(first.refusal, Some(Refusal::Expired));
        assert_eq!(first.auth.phase, Phase::ConsentNeeded);
        assert!(first.auth.attempt.is_none());
    } else if cb_denied {
        assert_eq!(first.refusal, Some(Refusal::Denied));
        assert_eq!(first.auth.phase, Phase::ConsentNeeded);
        assert!(first.auth.attempt.is_none());
    } else {
        assert_eq!(first.refusal, None);
        assert_eq!(first.auth.phase, Phase::Exchanging { attempt: attempt_id });
        assert!(first.auth.attempt.as_ref().is_some_and(|a| a.consumed));

        // Single-use: replaying the exact same callback must be refused without mutation.
        let replay = first.auth.step_core(CommandCore::Callback {
            state: cb_state,
            now_ms: cb_now_ms,
            denied: false,
            resource: cb_resource,
        });
        assert_eq!(replay.refusal, Some(Refusal::StaleCallback));
        assert_auth_unchanged(&replay.auth, &first.auth);
        assert!(replay.effects.is_empty());
    }

    kani::cover!(first.refusal.is_none());
    kani::cover!(first.refusal == Some(Refusal::StaleCallback) && cb_resource != bound_resource);
    kani::cover!(first.refusal == Some(Refusal::StaleCallback) && already_consumed);
    kani::cover!(first.refusal == Some(Refusal::Expired));
    kani::cover!(first.refusal == Some(Refusal::Denied));
}

#[kani::proof]
fn proof_authorize_attempt_monotonic_and_overflow_free() {
    let auth = symbolic_auth();
    let store_available: bool = kani::any();

    let decided = auth.step_core(CommandCore::Authorize { store_available });

    if decided.refusal.is_none() {
        assert!(store_available);
        assert!(auth.next_attempt < u64::MAX);
        assert_eq!(decided.auth.next_attempt, auth.next_attempt + 1);
        assert_eq!(
            decided.auth.phase,
            Phase::Discovering {
                attempt: auth.next_attempt
            }
        );
        assert!(!decided.auth.dispatch_fenced);
        assert!(decided.auth.attempt.is_none());
    } else {
        assert_auth_unchanged(&decided.auth, &auth);
        assert!(decided.effects.is_empty());
    }

    kani::cover!(decided.refusal.is_none());
    kani::cover!(decided.refusal == Some(Refusal::Busy) && auth.next_attempt == u64::MAX);
    kani::cover!(decided.refusal == Some(Refusal::StoreUnavailable));
    kani::cover!(decided.refusal == Some(Refusal::ReconciliationRequired));
    kani::cover!(decided.refusal == Some(Refusal::AlreadyReady));
}

#[kani::proof]
fn proof_secret_publication_blocks_foreign_stale_and_regressing_tokens() {
    let auth = symbolic_auth();
    let publication: Publication = kani::any();
    let generation: u64 = kani::any();
    let expires_at_ms: Option<u64> = kani::any();
    let attempt: u64 = kani::any();
    let resource: u8 = kani::any();

    let current = auth.exchange_reply_current(attempt, &resource);
    let decided = auth.step_core(CommandCore::SecretPublication {
        publication,
        generation,
        expires_at_ms,
        attempt,
        resource,
    });

    if !current || generation < auth.generation {
        assert_eq!(decided.refusal, Some(Refusal::Stale));
        assert_auth_unchanged(&decided.auth, &auth);
    } else if publication == Publication::Acknowledged {
        assert_eq!(decided.refusal, None);
        assert!(decided.auth.secret_present);
        assert!(decided.auth.candidate_retained);
        assert_eq!(decided.auth.generation, generation);
        assert!(decided.auth.generation >= auth.generation);
        assert_eq!(decided.auth.expires_at_ms, expires_at_ms);
    } else {
        assert!(decided.auth.generation == auth.generation);
    }

    kani::cover!(current && generation >= auth.generation && publication == Publication::Acknowledged);
    kani::cover!(!current && resource != auth.resource);
    kani::cover!(current && generation < auth.generation);
    kani::cover!(current && generation >= auth.generation && publication == Publication::Refused);
    kani::cover!(current && generation >= auth.generation && publication == Publication::Unknown);
}

#[kani::proof]
fn proof_refresh_publication_monotonic_and_overflow_free() {
    let auth = symbolic_auth();
    let from_generation: u64 = kani::any();
    let publication: Publication = kani::any();
    let expires_at_ms: Option<u64> = kani::any();
    let resource: u8 = kani::any();

    let current = auth.refresh_reply_current(from_generation, &resource);
    let decided = auth.step_core(CommandCore::RefreshPublication {
        from_generation,
        publication,
        expires_at_ms,
        resource,
    });

    if !current {
        assert_eq!(decided.refusal, Some(Refusal::Stale));
        assert_auth_unchanged(&decided.auth, &auth);
    } else if auth.generation == u64::MAX {
        assert_eq!(
            decided.auth.phase,
            Phase::AuthorizationIncomplete {
                obligation: Obligation::StoreUnknown
            }
        );
        assert!(decided.auth.dispatch_fenced);
        assert_eq!(decided.auth.generation, u64::MAX);
    } else if publication == Publication::Acknowledged {
        assert_eq!(decided.refusal, None);
        assert_eq!(decided.auth.generation, auth.generation + 1);
        assert!(decided.auth.generation > auth.generation);
        assert!(decided.auth.secret_present);
    } else {
        assert_eq!(
            decided.auth.phase,
            Phase::AuthorizationIncomplete {
                obligation: Obligation::StoreUnknown
            }
        );
        assert!(decided.auth.dispatch_fenced);
    }

    kani::cover!(
        current && auth.generation < u64::MAX && publication == Publication::Acknowledged
    );
    kani::cover!(current && auth.generation == u64::MAX);
    kani::cover!(!current && resource != auth.resource);
    kani::cover!(!current && from_generation != auth.generation);
}

#[kani::proof]
fn proof_admission_blocks_foreign_resource_fenced_and_expired() {
    let auth = symbolic_auth();
    let now_ms: u64 = kani::any();
    let resource: u8 = kani::any();

    let admission = auth.admission(now_ms, &resource);

    assert_eq!(
        admission == Admission::NoneRequired,
        matches!(auth.phase, Phase::Unauthenticated)
    );

    if let Admission::Bearer { generation } = admission {
        assert_eq!(generation, auth.generation);
        assert_eq!(resource, auth.resource);
        assert!(!auth.dispatch_fenced);
        assert!(auth.secret_present);
        assert!(!expired(auth.expires_at_ms, now_ms));
        assert!(matches!(
            auth.phase,
            Phase::Ready {
                availability: TokenAvailability::Usable,
                refresh: RefreshActivity::Idle,
                scope_required: false,
            }
        ));
    }

    if !matches!(auth.phase, Phase::Unauthenticated)
        && (auth.dispatch_fenced || resource != auth.resource)
    {
        assert_eq!(admission, Admission::Unauthorized);
    }

    kani::cover!(matches!(admission, Admission::Bearer { .. }));
    kani::cover!(admission == Admission::NoneRequired);
    kani::cover!(admission == Admission::NeedsRefresh);
    kani::cover!(admission == Admission::InsufficientScope);
    kani::cover!(
        admission == Admission::Unauthorized
            && !matches!(auth.phase, Phase::Unauthenticated)
            && resource != auth.resource
    );
    kani::cover!(
        admission == Admission::NeedsRefresh
            && matches!(
                auth.phase,
                Phase::Ready {
                    availability: TokenAvailability::Usable,
                    refresh: RefreshActivity::Idle,
                    scope_required: false,
                }
            )
            && auth.secret_present
            && !auth.dispatch_fenced
            && resource == auth.resource
            && expired(auth.expires_at_ms, now_ms)
    );
}

#[kani::proof]
fn proof_revoke_settlement_requires_all_four_obligations() {
    let cause: RevokeCause = kani::any();
    let settlement: Settlement = kani::any();
    let mut auth = TestAuth::consent_needed(1u8, 2u8, 3u8);
    auth.phase = Phase::Revoking { cause, settlement };
    auth.dispatch_fenced = true;

    let step_kind: u8 = kani::any();
    kani::assume(step_kind < 4);

    let decided = match step_kind {
        0 => auth.step_core(CommandCore::LocalDrained),
        1 => {
            let obs: RemoteObservation = kani::any();
            auth.step_core(CommandCore::RemoteObserved(obs))
        }
        2 => {
            let deletion: Deletion = kani::any();
            auth.step_core(CommandCore::SecretDeletion { deletion })
        }
        _ => {
            let acked: bool = kani::any();
            auth.step_core(CommandCore::Evidence { acked })
        }
    };

    if decided.auth.phase == Phase::ConsentNeeded {
        assert!(!decided.auth.dispatch_fenced);
        assert!(!decided.auth.secret_present);
        assert!(!decided.auth.candidate_retained);
        assert!(decided.auth.attempt.is_none());
    } else {
        assert!(decided.auth.dispatch_fenced);
        assert!(matches!(
            decided.auth.phase,
            Phase::Revoking { .. } | Phase::RevocationIncomplete { .. }
        ));
    }

    kani::cover!(decided.auth.phase == Phase::ConsentNeeded);
    kani::cover!(matches!(decided.auth.phase, Phase::Revoking { .. }));
    kani::cover!(matches!(
        decided.auth.phase,
        Phase::RevocationIncomplete { .. }
    ));
}
