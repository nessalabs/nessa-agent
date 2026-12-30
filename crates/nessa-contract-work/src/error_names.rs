use crate::shapes::{
    ArtifactErrorCode, GithubErrorCode, IssueErrorCode, LibraryErrorCode, McpServersErrorCode,
    PluginErrorCode, PluginRecordErrorCode, ProviderProbeErrorCode, WorkflowErrorCode,
};
use nessa_product_values::ErrorCode;

impl PluginRecordErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RevisionMoved => "revision_moved",
            Self::RecordLimitReached => "record_limit_reached",
        }
    }
}
impl ErrorCode for PluginRecordErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl PluginErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginExists => "plugin_exists",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginRequestsNothing => "plugin_requests_nothing",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginTransferMismatch => "plugin_transfer_mismatch",
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
            Self::PluginBlocked => "plugin_blocked",
            Self::PluginRuleLimitReached => "plugin_rule_limit_reached",
            Self::PluginSourceMissing => "plugin_source_missing",
            Self::RequestReused => "request_reused",
            Self::PluginPermissionNotRequested => "plugin_permission_not_requested",
        }
    }
}
impl ErrorCode for PluginErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl McpServersErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::McpServerInvalid => "mcp_server_invalid",
            Self::McpServerReservedName => "mcp_server_reserved_name",
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved => "mcp_config_moved",
            Self::Busy => "busy",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge => "mcp_config_too_large",
            Self::McpConfigUnavailable => "mcp_config_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::McpServerStopping => "mcp_server_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerConnectionCollision => "mcp_server_connection_collision",
            Self::McpServerAuthorizationHeld => "mcp_server_authorization_held",
            Self::Unavailable => "unavailable",
            Self::McpServerRegistrationUnsupported => "mcp_server_registration_unsupported",
            Self::McpServerDiscoveryFailed => "mcp_server_discovery_failed",
            Self::McpServerAuthorizationIncomplete => "mcp_server_authorization_incomplete",
        }
    }
}
impl ErrorCode for McpServersErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl GithubErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveLimitReached => "github_live_limit_reached",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubHeadMoved => "github_head_moved",
            Self::GithubNotMergeable => "github_not_mergeable",
        }
    }
}
impl ErrorCode for GithubErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl IssueErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::IssueNotFound => "issue_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::IssueClosed => "issue_closed",
            Self::IssueStatusMove => "issue_status_move",
            Self::AlreadyLinked => "already_linked",
            Self::NotLinked => "not_linked",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueLinkLimitReached => "issue_link_limit_reached",
            Self::SessionNotFound => "session_not_found",
            Self::ProjectIssuesExternal => "project_issues_external",
            Self::ProjectIssuesNotExternal => "project_issues_not_external",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::NotAllowed => "not_allowed",
            Self::Unavailable => "unavailable",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueHelperLimitReached => "issue_helper_limit_reached",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueSourcePending => "issue_source_pending",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
            Self::SessionNotStarted => "session_not_started",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotLimitReached => "issue_slot_limit_reached",
            Self::RequestReused => "request_reused",
        }
    }
}
impl ErrorCode for IssueErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ArtifactErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::RequestReused => "request_reused",
            Self::RevisionMoved => "revision_moved",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::VersionLimitReached => "version_limit_reached",
            Self::AttachmentNotFound => "attachment_not_found",
        }
    }
}
impl ErrorCode for ArtifactErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl LibraryErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::RevisionMoved => "revision_moved",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::TypeChanged => "type_changed",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::ArtifactStorageFull => "artifact_storage_full",
            Self::LinkLimitReached => "link_limit_reached",
            Self::RequestReused => "request_reused",
            Self::Unavailable => "unavailable",
        }
    }
}
impl ErrorCode for LibraryErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ProviderProbeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ErrorCode for ProviderProbeErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl WorkflowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::WorkflowInvalid => "workflow_invalid",
            Self::WorkflowUnfinished => "workflow_unfinished",
            Self::WorkflowRunning => "workflow_running",
            Self::WorkflowLimitReached => "workflow_limit_reached",
            Self::WorkflowRunLimitReached => "workflow_run_limit_reached",
            Self::WorkflowRunEnded => "workflow_run_ended",
            Self::WorkflowRunNotFailed => "workflow_run_not_failed",
            Self::WorkflowNotAsked => "workflow_not_asked",
            Self::WorkflowAnswered => "workflow_answered",
            Self::WorkflowSessionRefused => "workflow_session_refused",
        }
    }
}
impl ErrorCode for WorkflowErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
