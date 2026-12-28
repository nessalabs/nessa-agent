use crate::{LimitedUse, LiveRefusal, Refusal, TimeMs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReachedLimit {
    pub limit: LimitedUse,
    pub allowed: u64,
    pub used: u64,
    pub tier_helps: bool,
    pub while_new: bool,
    pub resets_at_ms: Option<TimeMs>,
}

macro_rules! reached_limit {
    ($refusal:ty) => {
        impl $refusal {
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
                        tier_helps,
                        while_new,
                        resets_at_ms,
                    }),
                    _ => None,
                }
            }
        }
    };
}

reached_limit!(Refusal);
reached_limit!(LiveRefusal);
