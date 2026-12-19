use crate::revision::{can_install_revision, revision_follows, PolicyRevision};

#[kani::proof]
fn proof_revision_order_and_strict_monotonicity() {
    let a: PolicyRevision = kani::any();
    let b: PolicyRevision = kani::any();
    let c: PolicyRevision = kani::any();

    // Irreflexive.
    assert!(!a.is_later_than(a));

    // Asymmetric.
    if a.is_later_than(b) {
        assert!(!b.is_later_than(a));
        assert!(a > b);
    }

    // Transitive.
    if b.is_later_than(a) && c.is_later_than(b) {
        assert!(c.is_later_than(a));
        assert!(c.get() > a.get());
    }

    kani::cover!(a.is_later_than(b));
    kani::cover!(a == b);
    kani::cover!(b.is_later_than(a) && c.is_later_than(b));
}

#[kani::proof]
fn proof_revision_fencing_never_accepts_stale_same_source() {
    let has_current: bool = kani::any();
    let cur_source: u8 = kani::any();
    let cur_rev: PolicyRevision = kani::any();
    let next_source: u8 = kani::any();
    let next_rev: PolicyRevision = kani::any();
    let third_rev: PolicyRevision = kani::any();

    let current = if has_current {
        Some((&cur_source, cur_rev))
    } else {
        None
    };

    let accepted = can_install_revision(current, &next_source, next_rev);
    let follows = revision_follows(&cur_source, cur_rev, &next_source, next_rev);

    if !has_current {
        assert!(accepted);
    } else if cur_source == next_source {
        assert_eq!(accepted, follows);
        assert_eq!(accepted, next_rev.get() > cur_rev.get());
        if next_rev <= cur_rev {
            assert!(!accepted);
        }
        // Any two-step accepted sequence on the same source is strictly increasing.
        if accepted && can_install_revision(Some((&next_source, next_rev)), &next_source, third_rev)
        {
            assert!(third_rev.get() > next_rev.get());
            assert!(third_rev.get() > cur_rev.get());
        }
    } else {
        assert!(accepted);
        assert!(!follows);
    }

    kani::cover!(!has_current && accepted);
    kani::cover!(has_current && cur_source == next_source && accepted);
    kani::cover!(has_current && cur_source == next_source && !accepted && next_rev == cur_rev);
    kani::cover!(has_current && cur_source == next_source && !accepted && next_rev < cur_rev);
    kani::cover!(has_current && cur_source != next_source && accepted);
}
