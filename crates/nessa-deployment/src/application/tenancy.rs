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

pub const MAX_COUNTER: u64 = (1 << 53) - 1;

impl OrgTenancy {
    pub fn from_columns(
        deployment: String,
        organization: String,
        state: &str,
        placement_epoch: i64,
        revision: i64,
    ) -> Result<Self, TenancyError> {
        let corrupt = |what: &str| TenancyError::Corrupt(format!("{deployment}: {what}"));
        let counter = |value: i64| {
            u64::try_from(value)
                .ok()
                .filter(|value| *value <= MAX_COUNTER)
        };
        Ok(Self {
            state: TenancyState::parse(state).ok_or_else(|| corrupt("unknown state"))?,
            placement_epoch: counter(placement_epoch)
                .and_then(|epoch| Epoch::new(epoch).ok())
                .ok_or_else(|| corrupt("placement epoch out of range"))?,
            revision: counter(revision)
                .filter(|revision| *revision > 0)
                .map(Revision::new)
                .ok_or_else(|| corrupt("revision out of range"))?,
            deployment: DeploymentId::new(deployment.clone())
                .map_err(|_| corrupt("not a deployment id"))?,
            organization,
        })
    }

    pub fn counter_columns(&self, committed: Revision) -> (i64, i64) {
        let column = |value: u64| i64::try_from(value.min(MAX_COUNTER)).unwrap_or(i64::MAX);
        (column(self.placement_epoch.get()), column(committed.get()))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TenancyRefusal {
    Terminal,
    StaleEpoch,
    Organization,
    Range,
}

impl TenancyRefusal {
    pub const ALL: [Self; 4] = [
        Self::Terminal,
        Self::StaleEpoch,
        Self::Organization,
        Self::Range,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::StaleEpoch => "stale_epoch",
            Self::Organization => "organization",
            Self::Range => "range",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TenancyApplied {
    Committed(Revision),
    Conflict,
    Refused(TenancyRefusal),
}

impl TenancyApplied {
    pub const CONFLICT: &'static str = "conflict";

    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Committed(_) => None,
            Self::Conflict => Some(Self::CONFLICT),
            Self::Refused(refusal) => Some(refusal.as_str()),
        }
    }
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
    let revision = match stored {
        None => 1,
        Some(stored) => {
            if stored.state == TenancyState::Gone {
                return TenancyApplied::Refused(TenancyRefusal::Terminal);
            }
            if next.placement_epoch < stored.placement_epoch {
                return TenancyApplied::Refused(TenancyRefusal::StaleEpoch);
            }
            if next.organization != stored.organization {
                return TenancyApplied::Refused(TenancyRefusal::Organization);
            }
            stored.revision.get().saturating_add(1)
        }
    };
    if revision > MAX_COUNTER || next.placement_epoch.get() > MAX_COUNTER {
        return TenancyApplied::Refused(TenancyRefusal::Range);
    }
    TenancyApplied::Committed(Revision::new(revision))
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
    fn prop_tenancy_002() {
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
                                        TenancyRefusal::Range => panic!("every counter is small"),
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
    fn a_counter_past_the_wire_range_is_refused_after_the_other_rules() {
        let range = TenancyApplied::Refused(TenancyRefusal::Range);
        let huge = row((0, MAX_COUNTER + 1, 1, 0));
        let last = row((0, MAX_COUNTER, 1, 0));
        assert_eq!(decide(None, None, &huge), range);
        assert_eq!(
            decide(None, None, &last),
            TenancyApplied::Committed(Revision::new(1))
        );
        let stored = row((0, 1, 1, 0));
        assert_eq!(decide(Some(&stored), Some(stored.revision), &huge), range);
        assert_eq!(decide(Some(&stored), None, &huge), TenancyApplied::Conflict);
        let gone = row((2, 1, 1, 0));
        assert_eq!(
            decide(Some(&gone), Some(gone.revision), &huge),
            TenancyApplied::Refused(TenancyRefusal::Terminal)
        );
        let full = row((0, 1, MAX_COUNTER, 0));
        assert_eq!(decide(Some(&full), Some(full.revision), &full), range);
    }

    #[test]
    fn stored_columns_outside_the_range_are_corrupt() {
        let read = |state: &str, epoch, revision| {
            OrgTenancy::from_columns("acme".into(), "org".into(), state, epoch, revision)
        };
        assert_eq!(read("serving", 2, 3).unwrap(), {
            let mut row = row((0, 2, 3, 0));
            row.organization = "org".into();
            row
        });
        for bad in [
            read("frozen", 1, 1),
            read("serving", 0, 1),
            read("serving", 1, 0),
            read("serving", -1, 1),
            read("serving", 1, i64::MAX),
            OrgTenancy::from_columns("Acme".into(), "org".into(), "serving", 1, 1),
        ] {
            assert!(matches!(bad, Err(TenancyError::Corrupt(_))), "{bad:?}");
        }
        assert_eq!(row((0, 7, 1, 0)).counter_columns(Revision::new(9)), (7, 9));
    }

    #[test]
    fn states_round_trip_their_text() {
        for state in TenancyState::ALL {
            assert_eq!(TenancyState::parse(state.as_str()), Some(state));
        }
        assert_eq!(TenancyState::parse("frozen"), None);
    }
}
