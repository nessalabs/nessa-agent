use crate::{LimitName, LimitedUse, LiveRefusal, Refusal, TimeMs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachedLimit {
    pub limit: LimitedUse,
    pub allowed: u64,
    pub used: u64,
    pub tier_helps: Option<bool>,
    pub while_new: Option<bool>,
    pub resets_at_ms: Option<TimeMs>,
}

impl From<LimitName> for LimitedUse {
    fn from(name: LimitName) -> Self {
        match name {
            LimitName::PublishedPages => Self::Pages,
            LimitName::PublishesPerDay => Self::PublishesPerDay,
            LimitName::PeopleAtOnce => Self::PeopleAtOnce,
            LimitName::LiveSecondsPerMonth => Self::LiveSecondsPerMonth,
            LimitName::LiveBytes => Self::LiveBytes,
            LimitName::CopyBytes => Self::StoredBytes,
        }
    }
}

fn named(
    limit: LimitName,
    allowed: u64,
    used: u64,
    resets_at_ms: Option<TimeMs>,
) -> Option<ReachedLimit> {
    Some(ReachedLimit {
        limit: limit.into(),
        allowed,
        used,
        tier_helps: None,
        while_new: None,
        resets_at_ms,
    })
}

impl Refusal {
    #[must_use]
    pub fn reached_limit(&self) -> Option<ReachedLimit> {
        match *self {
            Self::OverLimit {
                limit,
                allowed,
                used,
                tier_helps,
                while_new,
                resets_at_ms,
                ..
            } => Some(ReachedLimit {
                limit,
                allowed,
                used,
                tier_helps: Some(tier_helps),
                while_new: Some(while_new),
                resets_at_ms,
            }),
            Self::LimitReached {
                limit,
                allowed,
                used,
                resets_at_ms,
                ..
            } => named(limit, allowed, used, resets_at_ms),
            _ => None,
        }
    }
}

impl LiveRefusal {
    #[must_use]
    pub fn reached_limit(&self) -> Option<ReachedLimit> {
        match *self {
            Self::LimitReached {
                limit,
                allowed,
                used,
                resets_at_ms,
                ..
            } => named(limit, allowed, used, resets_at_ms),
            _ => None,
        }
    }
}
