use crate::shapes::{
    CatalogueReadErrorCode, ChangesErrorCode, ProjectFileErrorCode, RecordReadErrorCode,
    VoiceErrorCode,
};
use nessa_product_values::ErrorCode;

impl ChangesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
            Self::RevisionMoved => "revision_moved",
            Self::GuideUnknownPath => "guide_unknown_path",
            Self::GuideIncomplete => "guide_incomplete",
            Self::GuidePartsOutOfRange => "guide_parts_out_of_range",
            Self::GuideBadRange => "guide_bad_range",
            Self::GuideBadSequence => "guide_bad_sequence",
            Self::GuideTooLarge => "guide_too_large",
        }
    }
}
impl ErrorCode for ChangesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ProjectFileErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::NotARepository => "not_a_repository",
        }
    }
}
impl ErrorCode for ProjectFileErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl RecordReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSignedIn => "not_signed_in",
            Self::NotAllowed => "not_allowed",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::HistoryPruned => "history_pruned",
            Self::RecordTooLarge => "record_too_large",
            Self::TooLarge => "too_large",
            Self::Busy => "busy",
            Self::ReadTimeout => "read_timeout",
            Self::SourcePreparing => "source_preparing",
        }
    }
}
impl ErrorCode for RecordReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl CatalogueReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSignedIn => "not_signed_in",
            Self::NotAllowed => "not_allowed",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
            Self::ReadTimeout => "read_timeout",
            Self::TooLarge => "too_large",
            Self::Busy => "busy",
        }
    }
}
impl ErrorCode for CatalogueReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl VoiceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}
impl ErrorCode for VoiceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
