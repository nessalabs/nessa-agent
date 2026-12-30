use crate::shapes::{FollowErrorCode, ProjectErrorCode, SessionErrorCode};
use crate::ErrorCode;

impl SessionErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentUnavailable => "agent_unavailable",
            Self::RequestReused => "request_reused",
            Self::TurnRunning => "turn_running",
            Self::NotSupported => "not_supported",
            Self::InvalidRequest => "invalid_request",
            Self::SessionNotFound => "session_not_found",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::Unavailable => "unavailable",
            Self::Busy => "busy",
            Self::AuditUnavailable => "audit_unavailable",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::StalePermission => "stale_permission",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SteeringUnconfirmed => "steering_unconfirmed",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::AttachmentLimitReached => "attachment_limit_reached",
            Self::AttachmentCleanupUnavailable => "attachment_cleanup_unavailable",
            Self::UploadTicketInvalid => "upload_ticket_invalid",
            Self::UploadFailed => "upload_failed",
            Self::UnsupportedImage => "unsupported_image",
            Self::ImageTooLarge => "image_too_large",
            Self::SessionDeleted => "session_deleted",
            Self::SessionEraseIncomplete => "session_erase_incomplete",
            Self::McpAppUnknown => "mcp_app_unknown",
            Self::McpServerMismatch => "mcp_server_mismatch",
            Self::McpToolNotForApp => "mcp_tool_not_for_app",
            Self::McpServerUnavailable => "mcp_server_unavailable",
            Self::McpApprovalDenied => "mcp_approval_denied",
            Self::McpApprovalExpired => "mcp_approval_expired",
            Self::McpCancelled => "mcp_cancelled",
            Self::McpRequestTooLarge => "mcp_request_too_large",
            Self::McpResultTooLarge => "mcp_result_too_large",
            Self::McpTimedOut => "mcp_timed_out",
            Self::McpRemoteError => "mcp_remote_error",
            Self::McpUnauthorized => "mcp_unauthorized",
            Self::McpUnreachable => "mcp_unreachable",
            Self::McpInsufficientScope => "mcp_insufficient_scope",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::DeviceNotPaired => "device_not_paired",
            Self::RevisionMoved => "revision_moved",
            Self::ShareCommentOnly => "share_comment_only",
            Self::NoteLimitReached => "note_limit_reached",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::Revoked => "revoked",
            Self::RevokedAfterSave => "revoked_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
            Self::ProjectNotFound => "project_not_found",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::OwnerRequired => "owner_required",
            Self::SandboxResetDenied => "sandbox_reset_denied",
            Self::ModelAccountMissing => "model_account_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReplaceRequired => "replace_required",
            Self::EditNotFound => "edit_not_found",
            Self::EditAmbiguous => "edit_ambiguous",
            Self::NotADocument => "not_a_document",
            Self::VersionLimitReached => "version_limit_reached",
            Self::ArtifactLimitReached => "artifact_limit_reached",
            Self::OutputLimitReached => "output_limit_reached",
            Self::CommentTargetGone => "comment_target_gone",
            Self::RateLimited => "rate_limited",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentExited => "agent_exited",
            Self::SelectionChanged => "selection_changed",
            Self::ExplainWindowExpired => "explain_window_expired",
            Self::AskNotSettled => "ask_not_settled",
            Self::RuleNotFound => "rule_not_found",
            Self::RuleBasisMoved => "rule_basis_moved",
            Self::RuleLimitReached => "rule_limit_reached",
            Self::RuleQuestionNotAllowed => "rule_question_not_allowed",
            Self::AskNotReturned => "ask_not_returned",
            Self::NotARepository => "not_a_repository",
            Self::BranchNotFound => "branch_not_found",
            Self::FolderOnOtherBranch => "folder_on_other_branch",
        }
    }
}
impl ErrorCode for SessionErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl FollowErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::TurnNotFound => "turn_not_found",
            Self::EventsUnsupported => "events_unsupported",
            Self::EventHistoryPruned => "event_history_pruned",
            Self::EventHistoryGap => "event_history_gap",
            Self::EventTooLarge => "event_too_large",
        }
    }
}
impl ErrorCode for FollowErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
impl ProjectErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAllowed => "not_allowed",
            Self::NotSupported => "not_supported",
            Self::ProjectFolderNotFound => "project_folder_not_found",
            Self::ProjectFolderNotADirectory => "project_folder_not_a_directory",
            Self::ProjectFolderRefused => "project_folder_refused",
            Self::ProjectResourceNotFound => "project_resource_not_found",
            Self::ProjectLimitReached => "project_limit_reached",
            Self::RequestReused => "request_reused",
            Self::Unavailable => "unavailable",
            Self::Busy => "busy",
            Self::ProjectIssuesSourceNotFound => "project_issues_source_not_found",
            Self::ProjectIssuesSourceNotConnected => "project_issues_source_not_connected",
            Self::ProjectIssuesSourceUnauthorized => "project_issues_source_unauthorized",
            Self::ProjectIssuesSourceUnreachable => "project_issues_source_unreachable",
            Self::RevisionMoved => "revision_moved",
            Self::BoxNotFound => "box_not_found",
            Self::ProjectFolderTooLarge => "project_folder_too_large",
            Self::FolderPackGone => "folder_pack_gone",
            Self::FolderPackMismatch => "folder_pack_mismatch",
            Self::ProjectHoldsIssues => "project_holds_issues",
            Self::OwnerRequired => "owner_required",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
}
impl ErrorCode for ProjectErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
