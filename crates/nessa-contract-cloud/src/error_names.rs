use crate::shapes::{
    CloudDeviceErrorCode, CloudUsageErrorCode, CopiesErrorCode, DocErrorCode, NessaCloudErrorCode,
    NessaCloudHooksErrorCode, PageErrorCode,
};
use nessa_product_values::ErrorCode;

impl NessaCloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::CloudSignInUnavailable => "cloud_sign_in_unavailable",
        }
    }
}
impl ErrorCode for NessaCloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl NessaCloudHooksErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
            Self::DeadLetterNotFound => "dead_letter_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::NotAllowed => "not_allowed",
            Self::WebhooksPaused => "webhooks_paused",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for NessaCloudHooksErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl DocErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::ReadOnly => "read_only",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::DocTooLarge => "doc_too_large",
            Self::LiveLimitReached => "live_limit_reached",
            Self::LiveEnded => "live_ended",
            Self::VersionLimitReached => "version_limit_reached",
        }
    }
}
impl ErrorCode for DocErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::UsernameNeeded => "username_needed",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionLimitReached => "version_limit_reached",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::PageNotFound => "page_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::SaveNotFound => "save_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::DraftNotFound => "draft_not_found",
            Self::PageChanged => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::SharedContentStays => "shared_content_stays",
            Self::AddressTaken => "address_taken",
            Self::NotPublishable => "not_publishable",
            Self::CopiesOff => "copies_off",
            Self::PageTooLarge => "page_too_large",
            Self::PageLimitReached => "page_limit_reached",
            Self::PublishingPaused => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::NotLive => "not_live",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::AlreadyPublished => "already_published",
            Self::AlreadyInvited => "already_invited",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::RequestReused => "request_reused",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for PageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CopiesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopyNotFound => "copy_not_found",
            Self::NotCopyable => "not_copyable",
            Self::RequestReused => "request_reused",
            Self::CopyUnreadable => "copy_unreadable",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for CopiesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CloudDeviceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for CloudDeviceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CloudUsageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ErrorCode for CloudUsageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
