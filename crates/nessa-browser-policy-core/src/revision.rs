/// A policy revision. A later revision of the same source is a greater number.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct PolicyRevision(u64);

impl PolicyRevision {
    /// A revision of `value`.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The number stored in this revision.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Whether `self` is strictly after `earlier`.
    pub const fn is_later_than(self, earlier: Self) -> bool {
        self.0 > earlier.0
    }
}

/// Same source, and `next_revision` is strictly later than `previous_revision`.
pub fn revision_follows<S: PartialEq>(
    previous_source: &S,
    previous_revision: PolicyRevision,
    next_source: &S,
    next_revision: PolicyRevision,
) -> bool {
    previous_source == next_source && next_revision.is_later_than(previous_revision)
}

/// Whether a candidate policy from `next_source` at `next_revision` may replace
/// the currently installed policy, if any.
///
/// - When no policy is installed (`current` is `None`), any revision is accepted.
/// - When the candidate comes from the same source, its revision must be strictly greater.
/// - When the candidate comes from a different source, it is accepted regardless of revision.
pub fn can_install_revision<S: PartialEq>(
    current: Option<(&S, PolicyRevision)>,
    next_source: &S,
    next_revision: PolicyRevision,
) -> bool {
    match current {
        Some((current_source, current_revision)) if current_source == next_source => {
            next_revision.is_later_than(current_revision)
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::{can_install_revision, revision_follows, PolicyRevision};

    #[test]
    fn revision_fencing_requires_strict_increase_for_same_source() {
        let r1 = PolicyRevision::new(1);
        let r2 = PolicyRevision::new(2);
        assert!(revision_follows(&"org-a", r1, &"org-a", r2));
        assert!(!revision_follows(&"org-a", r2, &"org-a", r2));
        assert!(!revision_follows(&"org-a", r2, &"org-a", r1));
        assert!(!revision_follows(&"org-a", r1, &"org-b", r2));

        assert!(can_install_revision::<&str>(None, &"org-a", r1));
        assert!(can_install_revision(Some((&"org-a", r1)), &"org-a", r2));
        assert!(!can_install_revision(Some((&"org-a", r2)), &"org-a", r2));
        assert!(!can_install_revision(Some((&"org-a", r2)), &"org-a", r1));
        assert!(can_install_revision(Some((&"org-a", r2)), &"org-b", r1));
    }
}
