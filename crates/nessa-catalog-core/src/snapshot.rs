#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum CatalogSource {
    Baseline,
    Remote,
}

impl CatalogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Remote => "remote",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum CatalogOutcome {
    Applied,
    Cleared,
    Refused,
}

impl CatalogOutcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Cleared => "cleared",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotNumber(u64);

impl SnapshotNumber {
    pub const FIRST: Self = Self(1);

    pub const fn new(raw: u64) -> Option<Self> {
        if raw >= 1 {
            Some(Self(raw))
        } else {
            None
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CatalogRevisionNumber(u64);

impl CatalogRevisionNumber {
    pub const fn new(raw: u64) -> Option<Self> {
        if raw >= 1 {
            Some(Self(raw))
        } else {
            None
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn accepts(self, candidate: Self) -> bool {
        candidate.0 >= self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishRefusal {
    Stale {
        current: SnapshotNumber,
        expected: SnapshotNumber,
        next: SnapshotNumber,
    },
    Exhausted {
        current: SnapshotNumber,
    },
}

pub const fn decide_publish(
    current: SnapshotNumber,
    expected: SnapshotNumber,
) -> Result<SnapshotNumber, PublishRefusal> {
    let Some(next) = current.next() else {
        return Err(PublishRefusal::Exhausted { current });
    };
    if next.get() != expected.get() {
        return Err(PublishRefusal::Stale {
            current,
            expected,
            next,
        });
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_source_and_outcome_names() {
        assert_eq!(CatalogSource::Baseline.as_str(), "baseline");
        assert_eq!(CatalogSource::Remote.as_str(), "remote");
        assert_eq!(CatalogOutcome::Applied.name(), "applied");
        assert_eq!(CatalogOutcome::Cleared.name(), "cleared");
        assert_eq!(CatalogOutcome::Refused.name(), "refused");
    }

    #[test]
    fn snapshot_number_rejects_zero_and_overflow() {
        assert_eq!(SnapshotNumber::new(0), None);
        assert_eq!(SnapshotNumber::FIRST.get(), 1);
        assert_eq!(SnapshotNumber::FIRST.next(), SnapshotNumber::new(2));
        let max = SnapshotNumber::new(u64::MAX).unwrap();
        assert_eq!(max.next(), None);
        assert_eq!(
            decide_publish(max, max),
            Err(PublishRefusal::Exhausted { current: max })
        );
    }

    #[test]
    fn decide_publish_enforces_next_snapshot() {
        let s1 = SnapshotNumber::FIRST;
        let s2 = SnapshotNumber::new(2).unwrap();
        let s3 = SnapshotNumber::new(3).unwrap();
        assert_eq!(decide_publish(s1, s2), Ok(s2));
        assert_eq!(
            decide_publish(s1, s1),
            Err(PublishRefusal::Stale {
                current: s1,
                expected: s1,
                next: s2,
            })
        );
        assert_eq!(
            decide_publish(s1, s3),
            Err(PublishRefusal::Stale {
                current: s1,
                expected: s3,
                next: s2,
            })
        );
    }

    #[test]
    fn catalog_revision_watermark_rejects_rollback() {
        assert_eq!(CatalogRevisionNumber::new(0), None);
        let r1 = CatalogRevisionNumber::new(1).unwrap();
        let r2 = CatalogRevisionNumber::new(2).unwrap();
        assert!(r1.accepts(r1));
        assert!(r1.accepts(r2));
        assert!(!r2.accepts(r1));
    }
}
