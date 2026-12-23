use nessa_cloud_contract::{Draft, ReachedLimit};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PagesProblem {
    NotConnected,
    Locked,
    Unavailable,
    Unconfirmed,
    Malformed,
    Changed,
    DraftChanged { current: Option<Box<Draft>> },
    AlreadyInvited,
    NotFound,
    ReleaseGone,
    Forbidden,
    RequestReused,
    CopiesOff,
    PageStopped,
    Paused { for_everyone: Option<bool> },
    LimitReached(Option<ReachedLimit>),
    CursorExpired,
    Refused,
}

impl PagesProblem {
    #[must_use]
    pub fn cause(&self) -> &'static str {
        match self {
            Self::NotConnected => "not_connected",
            Self::Locked => "vault_locked",
            Self::Unavailable => "unavailable",
            Self::Unconfirmed => "unconfirmed",
            Self::Malformed => "malformed",
            Self::Changed => "changed",
            Self::DraftChanged { .. } => "draft_changed",
            Self::AlreadyInvited => "already_invited",
            Self::NotFound => "not_found",
            Self::ReleaseGone => "release_gone",
            Self::Forbidden => "forbidden",
            Self::RequestReused => "request_reused",
            Self::CopiesOff => "copies_off",
            Self::PageStopped => "page_stopped",
            Self::Paused { .. } => "paused",
            Self::LimitReached(_) => "limit_reached",
            Self::CursorExpired => "cursor_expired",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Published {
    pub release: String,
    pub person: Option<String>,
    pub by: Option<String>,
    pub at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildersProblem {
    Pages(PagesProblem),
    InvalidLink,
    PageNotFound,
    PersonNotFound,
    SaveNotFound,
    ReleaseNotFound,
    DraftNotFound,
    ArtifactNotFound,
    PlaceNotFound { project: bool },
    LibraryFull,
    VersionCap,
    UnpublishedVersions,
    NewerVersion { newest: u32 },
    Behind(Box<Published>),
    AnotherDraft,
    NotOneFile,
    TooLarge,
    NotPublishable,
    RequestReused,
    KeyMissing,
    VaultLocked,
    StorageUnavailable,
    AuditUnavailable,
    AuditUnfinished,
}

impl From<PagesProblem> for BuildersProblem {
    fn from(problem: PagesProblem) -> Self {
        Self::Pages(problem)
    }
}

impl BuildersProblem {
    #[must_use]
    pub fn cause(&self) -> &'static str {
        match self {
            Self::Pages(problem) => problem.cause(),
            Self::InvalidLink => "invalid_link",
            Self::PageNotFound => "page_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::SaveNotFound => "save_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::DraftNotFound => "draft_not_found",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::PlaceNotFound { .. } => "place_not_found",
            Self::LibraryFull => "library_full",
            Self::VersionCap => "version_cap",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::NewerVersion { .. } => "newer_version",
            Self::Behind(_) => "behind",
            Self::AnotherDraft => "another_draft",
            Self::NotOneFile => "not_one_file",
            Self::TooLarge => "too_large",
            Self::NotPublishable => "not_publishable",
            Self::RequestReused => "request_reused",
            Self::KeyMissing => "key_missing",
            Self::VaultLocked => "vault_locked",
            Self::StorageUnavailable => "storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AuditUnfinished => "audit_unfinished",
        }
    }
}
