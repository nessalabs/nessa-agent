use nessa_cloud_contract::{EndReason, LimitName, LiveRefusal, ReachedLimit, Refusal};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rest {
    Stopped,
    Removed,
    Paused { for_everyone: Option<bool> },
    LimitReached(Option<ReachedLimit>),
    NotAllowed,
    NotFound,
    TooLarge,
    NotMoved,
    Refused,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Then {
    JoinAgain { after_seconds: Option<u32> },
    ReadPage,
    SignIn,
    Rest(Rest),
}

impl Then {
    pub const AGAIN: Self = Self::JoinAgain {
        after_seconds: None,
    };

    const fn paused(for_everyone: Option<bool>) -> Self {
        Self::Rest(Rest::Paused { for_everyone })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChangeThen {
    SendAgain { after_seconds: Option<u32> },
    NewKey,
    ReplaceContent,
    StartOver,
    Leave(Then),
}

#[must_use]
pub fn after_end(reason: EndReason) -> Then {
    match reason {
        EndReason::Replaced | EndReason::Behind | EndReason::Restarting => Then::AGAIN,
        EndReason::Moved | EndReason::Updated => Then::ReadPage,
        EndReason::SignedOut => Then::SignIn,
        EndReason::Removed => Then::Rest(Rest::Removed),
        EndReason::Stopped => Then::Rest(Rest::Stopped),
        EndReason::Paused => Then::paused(None),
    }
}

#[must_use]
pub fn after_join_refusal(refusal: &LiveRefusal) -> Then {
    match refusal {
        LiveRefusal::SlowDown {
            retry_after_seconds,
            ..
        } => Then::JoinAgain {
            after_seconds: Some(*retry_after_seconds),
        },
        LiveRefusal::TemporarilyUnavailable { .. } | LiveRefusal::TooManyOpen { .. } => Then::AGAIN,
        LiveRefusal::LimitReached { limit, .. } if *limit == LimitName::PeopleAtOnce => Then::AGAIN,
        LiveRefusal::LimitReached { .. } => Then::Rest(Rest::LimitReached(refusal.reached_limit())),
        LiveRefusal::SignInRequired { .. } => Then::SignIn,
        LiveRefusal::Paused { for_everyone, .. } => Then::paused(Some(*for_everyone)),
        LiveRefusal::NotFound { .. } => Then::Rest(Rest::NotFound),
        LiveRefusal::Forbidden { .. } => Then::Rest(Rest::NotAllowed),
        LiveRefusal::InvalidRequest { .. }
        | LiveRefusal::RequestReused { .. }
        | LiveRefusal::TooLarge { .. }
        | LiveRefusal::AlreadySaved { .. }
        | LiveRefusal::KeyReplaced { .. }
        | LiveRefusal::HostChanged { .. }
        | LiveRefusal::ContentMissing { .. } => Then::Rest(Rest::Refused),
    }
}

#[must_use]
pub fn after_change_refusal(refusal: &LiveRefusal) -> ChangeThen {
    match refusal {
        LiveRefusal::SlowDown {
            retry_after_seconds,
            ..
        } => ChangeThen::SendAgain {
            after_seconds: Some(*retry_after_seconds),
        },
        LiveRefusal::TemporarilyUnavailable { .. } => ChangeThen::SendAgain {
            after_seconds: None,
        },
        LiveRefusal::KeyReplaced { .. } => ChangeThen::NewKey,
        LiveRefusal::TooLarge { .. } => ChangeThen::ReplaceContent,
        LiveRefusal::LimitReached { .. }
        | LiveRefusal::Paused { .. }
        | LiveRefusal::Forbidden { .. }
        | LiveRefusal::SignInRequired { .. } => ChangeThen::Leave(after_join_refusal(refusal)),
        LiveRefusal::InvalidRequest { .. }
        | LiveRefusal::NotFound { .. }
        | LiveRefusal::RequestReused { .. }
        | LiveRefusal::AlreadySaved { .. }
        | LiveRefusal::HostChanged { .. }
        | LiveRefusal::ContentMissing { .. }
        | LiveRefusal::TooManyOpen { .. } => ChangeThen::StartOver,
    }
}

#[must_use]
pub fn after_refusal(refusal: &Refusal) -> Then {
    match refusal {
        Refusal::SlowDown {
            retry_after_seconds,
            ..
        } => Then::JoinAgain {
            after_seconds: Some(*retry_after_seconds),
        },
        Refusal::TemporarilyUnavailable { .. } | Refusal::ContentMissing { .. } => Then::AGAIN,
        Refusal::Changed { .. } => Then::ReadPage,
        Refusal::SignInRequired { .. } => Then::SignIn,
        Refusal::LimitReached { .. } | Refusal::OverLimit { .. } => {
            Then::Rest(Rest::LimitReached(refusal.reached_limit()))
        }
        Refusal::Paused { for_everyone, .. } | Refusal::FeaturePaused { for_everyone, .. } => {
            Then::paused(Some(*for_everyone))
        }
        Refusal::NotFound { .. } => Then::Rest(Rest::NotFound),
        Refusal::Forbidden { .. } => Then::Rest(Rest::NotAllowed),
        Refusal::TooLarge { .. } => Then::Rest(Rest::TooLarge),
        _ => Then::Rest(Rest::Refused),
    }
}
