use nessa_cloud_contract::{EndReason, LimitName, LiveRefusal, Refusal};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rest {
    Stopped,
    Removed,
    Paused,
    LimitReached,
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
        EndReason::Paused => Then::Rest(Rest::Paused),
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
        LiveRefusal::LimitReached { .. } => Then::Rest(Rest::LimitReached),
        LiveRefusal::SignInRequired { .. } => Then::SignIn,
        LiveRefusal::Paused { .. } => Then::Rest(Rest::Paused),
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
        Refusal::LimitReached { .. } | Refusal::OverLimit { .. } => Then::Rest(Rest::LimitReached),
        Refusal::Paused { .. } | Refusal::FeaturePaused { .. } => Then::Rest(Rest::Paused),
        Refusal::NotFound { .. } => Then::Rest(Rest::NotFound),
        Refusal::Forbidden { .. } => Then::Rest(Rest::NotAllowed),
        Refusal::TooLarge { .. } => Then::Rest(Rest::TooLarge),
        _ => Then::Rest(Rest::Refused),
    }
}
