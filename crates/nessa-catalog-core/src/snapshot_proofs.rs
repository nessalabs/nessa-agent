use crate::snapshot::{decide_publish, CatalogRevisionNumber, PublishRefusal, SnapshotNumber};

#[kani::proof]
fn proof_snapshot_number_bounds_and_monotonic_next() {
    let raw: u64 = kani::any();
    let parsed = SnapshotNumber::new(raw);
    assert_eq!(parsed.is_some(), raw >= 1);
    if let Some(seq) = parsed {
        assert_eq!(seq.get(), raw);
        let next = seq.next();
        assert_eq!(next.is_some(), raw < u64::MAX);
        if let Some(next) = next {
            assert!(next > seq);
            assert_eq!(next.get(), raw + 1);
        }
    }
    kani::cover!(raw == 0);
    kani::cover!(raw == 1);
    kani::cover!(raw > 1 && raw < u64::MAX);
    kani::cover!(raw == u64::MAX);
}

#[kani::proof]
fn proof_publish_enforces_strict_monotonicity() {
    let current_raw: u64 = kani::any();
    let expected_raw: u64 = kani::any();
    let Some(current) = SnapshotNumber::new(current_raw) else {
        return;
    };
    let Some(expected) = SnapshotNumber::new(expected_raw) else {
        return;
    };

    let decision = decide_publish(current, expected);
    match decision {
        Ok(next) => {
            assert!(next > current);
            assert_eq!(next, expected);
            assert_eq!(next.get(), current.get() + 1);
        }
        Err(PublishRefusal::Exhausted { current: reported }) => {
            assert_eq!(reported, current);
            assert_eq!(current.get(), u64::MAX);
        }
        Err(PublishRefusal::Stale {
            current: reported_cur,
            expected: reported_exp,
            next,
        }) => {
            assert_eq!(reported_cur, current);
            assert_eq!(reported_exp, expected);
            assert!(next > current);
            assert_ne!(next, expected);
        }
    }

    kani::cover!(decision.is_ok());
    kani::cover!(matches!(decision, Err(PublishRefusal::Exhausted { .. })));
    kani::cover!(
        matches!(decision, Err(PublishRefusal::Stale { .. })) && expected <= current
    );
    kani::cover!(
        matches!(decision, Err(PublishRefusal::Stale { .. })) && expected > current
    );
}

#[kani::proof]
fn proof_revision_watermark_prevents_rollback() {
    let a_raw: u64 = kani::any();
    let b_raw: u64 = kani::any();
    let c_raw: u64 = kani::any();
    let Some(a) = CatalogRevisionNumber::new(a_raw) else {
        return;
    };
    let Some(b) = CatalogRevisionNumber::new(b_raw) else {
        return;
    };
    let Some(c) = CatalogRevisionNumber::new(c_raw) else {
        return;
    };

    // Reflexivity: a revision always accepts itself.
    assert!(a.accepts(a));
    // Rollback refusal: strictly older revisions are always refused.
    if b < a {
        assert!(!a.accepts(b));
    }
    // Transitivity: if a accepts b and b accepts c, then a accepts c.
    if a.accepts(b) && b.accepts(c) {
        assert!(a.accepts(c));
    }

    kani::cover!(a == b);
    kani::cover!(b > a);
    kani::cover!(b < a);
    kani::cover!(a < b && b < c);
}
