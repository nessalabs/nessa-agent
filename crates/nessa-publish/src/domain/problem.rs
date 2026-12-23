use nessa_cloud_contract::{ReachedLimit, Refusal};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceProblem {
    NotSent,
    Lost,
    Refused(Refused),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub refusal: Box<Refusal>,
    pub maybe_done: bool,
}

impl Refused {
    pub fn problem(self) -> PageProblem {
        if self.maybe_done {
            PageProblem::Unconfirmed
        } else {
            self.unseen()
        }
    }

    pub fn unseen(self) -> PageProblem {
        self.refusal.into()
    }

    pub fn names_no_page(&self) -> bool {
        !self.maybe_done
            || matches!(
                *self.refusal,
                Refusal::AddressTaken { .. }
                    | Refusal::UsernameNeeded { .. }
                    | Refusal::InvalidRequest { .. }
                    | Refusal::RequestReused { .. }
            )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Elsewhere {
    pub seen: u64,
    pub change: u64,
    pub release: Option<String>,
    pub person: Option<String>,
    pub by: Option<String>,
    pub at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageProblem {
    Locked,
    NotConnected,
    Unavailable,
    Unconfirmed,
    AccountKeyMissing,
    UsernameNeeded,
    ArtifactNotFound,
    NotPublishable,
    TooLarge,
    PageNotFound,
    ReleaseNotFound,
    AddressTaken,
    LimitReached(Option<ReachedLimit>),
    Paused { for_everyone: Option<bool> },
    Stopped,
    NotLive,
    NotAllowed,
    TurnEnded,
    RequestConflict,
    InvalidRequest,
    AccessChanged,
    SharedContentStays,
    Stale(Box<Elsewhere>),
    AlreadyPublished(Box<Elsewhere>),
    StorageUnavailable,
    AuditUnavailable,
}

impl PageProblem {
    pub fn cause(&self) -> &'static str {
        match self {
            Self::Locked => "vault_locked",
            Self::NotConnected => "nessa_cloud_not_connected",
            Self::Unavailable => "nessa_cloud_upstream_unavailable",
            Self::Unconfirmed => "publish_unconfirmed",
            Self::AccountKeyMissing => "account_key_missing",
            Self::UsernameNeeded => "username_needed",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::TooLarge => "page_too_large",
            Self::PageNotFound => "page_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::AddressTaken => "address_taken",
            Self::LimitReached(_) => "page_limit_reached",
            Self::Paused { .. } => "publishing_paused",
            Self::Stopped => "page_stopped",
            Self::NotLive => "not_live",
            Self::NotAllowed => "not_allowed",
            Self::TurnEnded => "lease_ended",
            Self::RequestConflict => "request_conflict",
            Self::InvalidRequest => "invalid_request",
            Self::AccessChanged => "access_changed",
            Self::SharedContentStays => "shared_content_stays",
            Self::Stale(_) => "stale_change",
            Self::AlreadyPublished(_) => "already_published",
            Self::StorageUnavailable => "page_storage_unavailable",
            Self::AuditUnavailable => "page_audit_unavailable",
        }
    }
}

impl From<ServiceProblem> for PageProblem {
    fn from(problem: ServiceProblem) -> Self {
        match problem {
            ServiceProblem::NotSent => Self::Unavailable,
            ServiceProblem::Lost => Self::Unconfirmed,
            ServiceProblem::Refused(refused) => refused.problem(),
        }
    }
}

impl From<Box<Refusal>> for PageProblem {
    fn from(refusal: Box<Refusal>) -> Self {
        match *refusal {
            Refusal::SignInRequired { .. } => Self::NotConnected,
            Refusal::Forbidden { .. } => Self::NotAllowed,
            Refusal::NotFound { .. } => Self::PageNotFound,
            Refusal::ReleaseGone { .. } => Self::ReleaseNotFound,
            Refusal::UsernameNeeded { .. } => Self::UsernameNeeded,
            Refusal::AddressTaken { .. } => Self::AddressTaken,
            Refusal::TooLarge { .. } => Self::TooLarge,
            Refusal::LimitReached { .. }
            | Refusal::OverLimit { .. }
            | Refusal::TooManyOpen { .. } => Self::LimitReached(refusal.reached_limit()),
            Refusal::Paused { for_everyone, .. } | Refusal::FeaturePaused { for_everyone, .. } => {
                Self::Paused {
                    for_everyone: Some(for_everyone),
                }
            }
            Refusal::PageStopped { .. } => Self::Stopped,
            Refusal::NotLive { .. } => Self::NotLive,
            Refusal::RequestReused { .. } => Self::RequestConflict,
            Refusal::WrongMode { .. } | Refusal::NotLinkOnly { .. } => Self::AccessChanged,
            Refusal::Changed { current, .. } => Self::Stale(Box::new(Elsewhere {
                change: current,
                ..Elsewhere::default()
            })),
            Refusal::CursorExpired { .. } | Refusal::InvalidRequest { .. } => Self::InvalidRequest,
            Refusal::SlowDown { .. }
            | Refusal::TemporarilyUnavailable { .. }
            | Refusal::ReleaseIncomplete { .. }
            | Refusal::WrongDigest { .. }
            | Refusal::AccountKeyReplaced { .. }
            | Refusal::AlreadyInvited { .. }
            | Refusal::AlreadySaved { .. }
            | Refusal::AttemptReplaced { .. }
            | Refusal::BeingDeleted { .. }
            | Refusal::CannotOpen { .. }
            | Refusal::ClockOff { .. }
            | Refusal::ContentMissing { .. }
            | Refusal::CopiesOff { .. }
            | Refusal::CopiesStopped { .. }
            | Refusal::DeviceHasOtherKeys { .. }
            | Refusal::DevicesFull { .. }
            | Refusal::DraftChanged { .. }
            | Refusal::HostChanged { .. }
            | Refusal::KeyInUse { .. }
            | Refusal::KeyReplaced { .. }
            | Refusal::NotLetIn { .. }
            | Refusal::PartsMissing { .. }
            | Refusal::ProofRefused { .. }
            | Refusal::ServersNotAllowed { .. }
            | Refusal::SignInAgain { .. }
            | Refusal::TaskEnded { .. }
            | Refusal::Unknown => Self::Unavailable,
        }
    }
}
