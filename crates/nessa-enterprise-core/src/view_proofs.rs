use crate::revision::Revision;
use crate::view::{
    check_view_acceptance, is_fresh, is_not_modified, Dropped, HeldRevision, ViewStamp,
};

#[kani::proof]
fn proof_freshness_overflow_safe_and_monotone() {
    let issued_at_ms: u64 = kani::any();
    let max_age_ms: u64 = kani::any();
    let t1: u64 = kani::any();
    let t2: u64 = kani::any();
    kani::assume(t1 <= t2);

    let fresh_t1 = is_fresh(issued_at_ms, max_age_ms, t1);
    let fresh_t2 = is_fresh(issued_at_ms, max_age_ms, t2);

    // Once stale at t1, never becomes fresh again at any later t2 >= t1.
    if !fresh_t1 {
        assert!(!fresh_t2);
    }
    // Any timestamp at or before issuance has zero saturating age and is fresh.
    if t1 <= issued_at_ms {
        assert!(fresh_t1);
    }

    kani::cover!(fresh_t1 && fresh_t2);
    kani::cover!(fresh_t1 && !fresh_t2);
    kani::cover!(!fresh_t1 && !fresh_t2);
    kani::cover!(t1 < issued_at_ms);
    kani::cover!(issued_at_ms > u64::MAX / 2 && max_age_ms > u64::MAX / 2 && fresh_t1);
}

#[kani::proof]
fn proof_revision_fencing_never_accepts_stale() {
    let held: Option<HeldRevision> = kani::any();
    let incoming: ViewStamp<u8, u8> = kani::any();
    let signer_pinned: bool = kani::any();
    let pinned_enterprise: u8 = kani::any();
    let pinned_organization: u8 = kani::any();

    let result = check_view_acceptance(
        held,
        &incoming,
        signer_pinned,
        &pinned_enterprise,
        &pinned_organization,
    );

    let strictly_newer = held.is_none_or(|h| {
        incoming.revision > h.revision
            || (incoming.revision == h.revision && incoming.issued_at_ms > h.issued_at_ms)
    });
    let expected_ok = signer_pinned
        && incoming.enterprise == pinned_enterprise
        && incoming.organization == pinned_organization
        && strictly_newer;

    assert_eq!(result.is_ok(), expected_ok);

    if let Some(h) = held {
        if incoming.revision < h.revision {
            assert!(result.is_err());
        }
        if incoming.revision == h.revision && incoming.issued_at_ms <= h.issued_at_ms {
            assert!(result.is_err());
        }
    }

    kani::cover!(result.is_ok() && held.is_none());
    kani::cover!(result.is_ok() && held.is_some_and(|h| incoming.revision > h.revision));
    kani::cover!(result.is_ok() && held.is_some_and(|h| incoming.revision == h.revision));
    kani::cover!(result == Err(Dropped::UnknownKey));
    kani::cover!(result == Err(Dropped::OtherEnterprise));
    kani::cover!(result == Err(Dropped::OtherOrganization));
    kani::cover!(result == Err(Dropped::Older));
    kani::cover!(result == Err(Dropped::NotNewer));
}

#[kani::proof]
fn proof_not_modified_agrees_with_revision_and_freshness() {
    let held_enterprise: u8 = kani::any();
    let current_enterprise: u8 = kani::any();
    let held_revision: Revision = kani::any();
    let current_revision: Revision = kani::any();
    let held_issued_at_ms: u64 = kani::any();
    let now_ms: u64 = kani::any();
    let later_ms: u64 = kani::any();
    let max_age_ms: u64 = kani::any();
    kani::assume(now_ms <= later_ms);

    let nm_now = is_not_modified(
        &held_enterprise,
        held_revision,
        held_issued_at_ms,
        &current_enterprise,
        current_revision,
        now_ms,
        max_age_ms,
    );
    let nm_later = is_not_modified(
        &held_enterprise,
        held_revision,
        held_issued_at_ms,
        &current_enterprise,
        current_revision,
        later_ms,
        max_age_ms,
    );

    if nm_now {
        assert_eq!(held_enterprise, current_enterprise);
        assert_eq!(held_revision, current_revision);
        assert!(is_fresh(held_issued_at_ms, max_age_ms, now_ms));
    }
    if held_revision != current_revision || held_enterprise != current_enterprise || max_age_ms <= 1
    {
        assert!(!nm_now);
    }
    if !nm_now {
        assert!(!nm_later);
    }

    kani::cover!(nm_now);
    kani::cover!(!nm_now && held_revision != current_revision);
    kani::cover!(!nm_now && held_enterprise != current_enterprise);
    kani::cover!(
        !nm_now && held_enterprise == current_enterprise && held_revision == current_revision
    );
    kani::cover!(nm_now && max_age_ms == u64::MAX);
}
