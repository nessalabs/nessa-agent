use crate::shapes::{
    ArtifactCopyState, CloudDeviceKind, CloudLimitName, CopiesState, DocEndReason, DocPersonKind,
    NessaCloudDeadLetterReason, NessaCloudHookProvider, NessaCloudHooksStreamState,
    NessaCloudSignInCause, NessaCloudTier, PageAccessFixed, PageAnyoneRole, PageFollows,
    PageInviteRole, PagePersonState, PageRole, PageState,
};

impl NessaCloudTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Max => "max",
            Self::Custom => "custom",
        }
    }
}
impl NessaCloudSignInCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudUnreachable => "nessa_cloud_unreachable",
            Self::SignedOutByNessaCloud => "signed_out_by_nessa_cloud",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
impl NessaCloudHookProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::GithubApp => "github_app",
            Self::Linear => "linear",
            Self::Stripe => "stripe",
            Self::Sentry => "sentry",
            Self::Custom => "custom",
        }
    }
}
impl NessaCloudHooksStreamState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Live => "live",
            Self::Reconnecting => "reconnecting",
        }
    }
}
impl NessaCloudDeadLetterReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GivenUp => "given_up",
            Self::UnknownHook => "unknown_hook",
            Self::CannotBeOpened => "cannot_be_opened",
            Self::Unreadable => "unreadable",
            Self::NoSigningSecret => "no_signing_secret",
            Self::MissingSignature => "missing_signature",
            Self::DuplicateSignature => "duplicate_signature",
            Self::InvalidSignature => "invalid_signature",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UnauthorizedCreator => "unauthorized_creator",
            Self::SessionUnavailable => "session_unavailable",
            Self::TurnRefused => "turn_refused",
            Self::TurnUnconfirmed => "turn_unconfirmed",
            Self::EventIdReused => "event_id_reused",
        }
    }
}
impl DocPersonKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
            Self::Invited => "invited",
            Self::Guest => "guest",
        }
    }
}
impl DocEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccessEnded => "access_ended",
            Self::Removed => "removed",
            Self::Behind => "behind",
            Self::Reload => "reload",
        }
    }
}
impl PageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
impl PageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpublished => "unpublished",
            Self::Live => "live",
            Self::Down => "down",
            Self::Stopped => "stopped",
        }
    }
}
impl PageAnyoneRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
impl PageAccessFixed {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SharedContent => "shared_content",
        }
    }
}
impl PageFollows {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Following => "following",
            Self::Waiting => "waiting",
            Self::Stopped => "stopped",
        }
    }
}
impl CloudLimitName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StoredBytes => "stored_bytes",
            Self::Pages => "pages",
            Self::LiveBytes => "live_bytes",
            Self::PeopleAtOnce => "people_at_once",
            Self::PublishesPerDay => "publishes_per_day",
            Self::PageOpensPerDay => "page_opens_per_day",
            Self::LiveSecondsPerMonth => "live_seconds_per_month",
            Self::Devices => "devices",
            Self::WebhookAddresses => "webhook_addresses",
        }
    }
}
impl PagePersonState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Invited => "invited",
        }
    }
}
impl PageInviteRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
impl CopiesState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Copying => "copying",
            Self::UpToDate => "up_to_date",
            Self::Waiting => "waiting",
            Self::Full => "full",
            Self::Stopping => "stopping",
        }
    }
}
impl ArtifactCopyState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OnlyHere => "only_here",
            Self::Waiting => "waiting",
            Self::Copied => "copied",
            Self::Failed => "failed",
            Self::NotCopyable => "not_copyable",
        }
    }
}
impl CloudDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Computer => "computer",
            Self::Phone => "phone",
            Self::Browser => "browser",
        }
    }
}
