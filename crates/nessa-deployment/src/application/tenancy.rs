use super::Revision;
use crate::{DeploymentId, Epoch};
use async_trait::async_trait;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TenancyState {
    Serving,
    Suspended,
    Gone,
}

impl TenancyState {
    pub const ALL: [Self; 3] = [Self::Serving, Self::Suspended, Self::Gone];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Serving => "serving",
            Self::Suspended => "suspended",
            Self::Gone => "gone",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == text)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrgTenancy {
    pub deployment: DeploymentId,
    pub organization: String,
    pub state: TenancyState,
    pub placement_epoch: Epoch,
    pub revision: Revision,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TenancyRefusal {
    Terminal,
    StaleEpoch,
    Organization,
}

impl TenancyRefusal {
    pub const ALL: [Self; 3] = [Self::Terminal, Self::StaleEpoch, Self::Organization];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::StaleEpoch => "stale_epoch",
            Self::Organization => "organization",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TenancyApplied {
    Committed(Revision),
    Conflict,
    Refused(TenancyRefusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TenancyError {
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for TenancyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "tenancy store unavailable: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "tenancy store holds a bad row: {detail}"),
        }
    }
}

impl std::error::Error for TenancyError {}

pub fn decide(
    stored: Option<&OrgTenancy>,
    expected: Option<Revision>,
    next: &OrgTenancy,
) -> TenancyApplied {
    if stored.map(|row| row.revision) != expected {
        return TenancyApplied::Conflict;
    }
    let Some(stored) = stored else {
        return TenancyApplied::Committed(Revision::new(1));
    };
    if stored.state == TenancyState::Gone {
        return TenancyApplied::Refused(TenancyRefusal::Terminal);
    }
    if next.placement_epoch < stored.placement_epoch {
        return TenancyApplied::Refused(TenancyRefusal::StaleEpoch);
    }
    if next.organization != stored.organization {
        return TenancyApplied::Refused(TenancyRefusal::Organization);
    }
    match stored.revision.get().checked_add(1) {
        Some(revision) => TenancyApplied::Committed(Revision::new(revision)),
        None => TenancyApplied::Conflict,
    }
}

#[async_trait]
pub trait TenancyStore: Send + Sync + 'static {
    async fn read(&self, deployment: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError>;

    async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError>;

    async fn put(
        &self,
        expected: Option<Revision>,
        next: OrgTenancy,
    ) -> Result<TenancyApplied, TenancyError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, VecDeque};

    type Row = (u8, u64, u64, u8);

    fn row((state, epoch, revision, organization): Row) -> OrgTenancy {
        OrgTenancy {
            deployment: DeploymentId::new("acme").unwrap(),
            organization: format!("org-{organization}"),
            state: TenancyState::ALL[usize::from(state)],
            placement_epoch: Epoch::new(epoch).unwrap(),
            revision: Revision::new(revision),
        }
    }

    const MAX_REVISION: u64 = 4;

    #[test]
    fn every_put_sequence_keeps_the_row_rules() {
        let mut seen: BTreeSet<Option<Row>> = BTreeSet::from([None]);
        let mut queue: VecDeque<Option<Row>> = VecDeque::from([None]);
        let mut outcomes = BTreeSet::new();
        while let Some(at) = queue.pop_front() {
            let stored = at.map(row);
            for expected in 0..=MAX_REVISION {
                let expected = (expected > 0).then(|| Revision::new(expected));
                for state in 0..3u8 {
                    for epoch in 1..=3u64 {
                        for organization in 0..2u8 {
                            let next = row((state, epoch, 99, organization));
                            let applied = decide(stored.as_ref(), expected, &next);
                            let read = stored.as_ref().map(|row| row.revision) == expected;
                            let reached = match (applied, &stored) {
                                (TenancyApplied::Conflict, _) => {
                                    assert!(!read, "{at:?} {expected:?}");
                                    outcomes.insert("conflict");
                                    continue;
                                }
                                (TenancyApplied::Refused(refusal), Some(stored)) => {
                                    assert!(read);
                                    let terminal = stored.state == TenancyState::Gone;
                                    let stale = next.placement_epoch < stored.placement_epoch;
                                    let wanted = if terminal {
                                        TenancyRefusal::Terminal
                                    } else if stale {
                                        TenancyRefusal::StaleEpoch
                                    } else {
                                        assert_ne!(next.organization, stored.organization);
                                        TenancyRefusal::Organization
                                    };
                                    assert_eq!(refusal, wanted, "{at:?} -> {next:?}");
                                    outcomes.insert(match refusal {
                                        TenancyRefusal::Terminal => "terminal",
                                        TenancyRefusal::StaleEpoch => "stale",
                                        TenancyRefusal::Organization => "organization",
                                    });
                                    continue;
                                }
                                (TenancyApplied::Refused(_), None) => {
                                    panic!("a first row is never refused")
                                }
                                (TenancyApplied::Committed(revision), None) => {
                                    assert!(read);
                                    assert_eq!(revision.get(), 1);
                                    (state, epoch, 1, organization)
                                }
                                (TenancyApplied::Committed(revision), Some(stored)) => {
                                    assert!(read);
                                    assert_eq!(revision.get(), stored.revision.get() + 1);
                                    assert_ne!(stored.state, TenancyState::Gone);
                                    assert!(next.placement_epoch >= stored.placement_epoch);
                                    assert_eq!(next.organization, stored.organization);
                                    (state, epoch, revision.get(), organization)
                                }
                            };
                            outcomes.insert("committed");
                            if reached.2 < MAX_REVISION && seen.insert(Some(reached)) {
                                queue.push_back(Some(reached));
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(
            outcomes,
            BTreeSet::from(["committed", "conflict", "organization", "stale", "terminal"])
        );
        assert!(seen.len() > 30, "{}", seen.len());
    }

    #[test]
    fn a_revision_that_cannot_grow_is_a_conflict() {
        let stored = row((0, 1, u64::MAX, 0));
        assert_eq!(
            decide(Some(&stored), Some(stored.revision), &stored),
            TenancyApplied::Conflict
        );
    }

    #[test]
    fn states_round_trip_their_text() {
        for state in TenancyState::ALL {
            assert_eq!(TenancyState::parse(state.as_str()), Some(state));
        }
        assert_eq!(TenancyState::parse("frozen"), None);
    }
}
