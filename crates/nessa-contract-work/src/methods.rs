#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const PROVIDERS_CLOSE_ISSUE: &str = "providers.closeIssue";
    pub const PROVIDERS_PROBE: &str = "providers.probe";
    pub const ARTIFACT_READ: &str = "artifact.read";
    pub const ARTIFACT_GET: &str = "artifact.get";
    pub const ARTIFACT_VERSIONS: &str = "artifact.versions";
    pub const ARTIFACT_LIBRARY: &str = "artifact.library";
    pub const ARTIFACT_OPENED: &str = "artifact.opened";
    pub const ARTIFACT_REVISE: &str = "artifact.revise";
    pub const ARTIFACT_SAVE: &str = "artifact.save";
    pub const RECORD_LIST: &str = "record.list";
    pub const RECORD_READ: &str = "record.read";
    pub const RECORD_WRITE: &str = "record.write";
    pub const RECORD_DELETE: &str = "record.delete";
    pub const ARTIFACT_COMMENTS: &str = "artifact.comments";
    pub const ARTIFACT_REPLIES: &str = "artifact.replies";
    pub const ARTIFACT_COMMENT: &str = "artifact.comment";
    pub const ARTIFACT_REPLY: &str = "artifact.reply";
    pub const ARTIFACT_RESOLVE: &str = "artifact.resolve";
    pub const MCP_CALL_TOOL: &str = "mcp.callTool";
    pub const MCP_READ_RESOURCE: &str = "mcp.readResource";
    pub const MCP_RELEASE_APP: &str = "mcp.releaseApp";
    pub const MCP_SEND_MESSAGE: &str = "mcp.sendMessage";
    pub const MCP_UPDATE_MODEL_CONTEXT: &str = "mcp.updateModelContext";
    pub const MCP_SERVERS_LIST: &str = "mcpServers.list";
    pub const MCP_SERVERS_SAVE: &str = "mcpServers.save";
    pub const MCP_SERVERS_REMOVE: &str = "mcpServers.remove";
    pub const MCP_SERVERS_INSPECT: &str = "mcpServers.inspect";
    pub const MCP_SERVERS_AUTHORIZE: &str = "mcpServers.authorize";
    pub const MCP_SERVERS_REVOKE: &str = "mcpServers.revoke";
    pub const APPS_TRUSTED: &str = "apps.trusted";
    pub const APPS_UNTRUST: &str = "apps.untrust";
    pub const APPS_STARTER: &str = "apps.starter";
    pub const APPS_REVIEW: &str = "apps.review";
    pub const APPS_INSTALL: &str = "apps.install";
    pub const APPS_UPDATE: &str = "apps.update";
    pub const APPS_INSTALLED: &str = "apps.installed";
    pub const APPS_READ: &str = "apps.read";
    pub const APPS_CATALOGUE: &str = "apps.catalogue";
    pub const APPS_CATALOGUE_READ: &str = "apps.catalogueRead";
    pub const APPS_UNINSTALL: &str = "apps.uninstall";
    pub const APPS_APPROVE_VERSION: &str = "apps.approveVersion";
    pub const APPS_BLOCK_SOURCE: &str = "apps.blockSource";
    pub const APPS_SET_MOUNTED: &str = "apps.setMounted";
    pub const APPS_PERMISSIONS: &str = "apps.permissions";
    pub const APPS_SET_PERMISSION: &str = "apps.setPermission";
    pub const APPS_ISSUE_CREDENTIAL: &str = "apps.issueCredential";
    pub const APPS_REVOKE_CREDENTIALS: &str = "apps.revokeCredentials";
    pub const APPS_STOP: &str = "apps.stop";
    pub const APPS_TRANSFER_BEGIN: &str = "apps.transferBegin";
    pub const APPS_TRANSFER_WRITE: &str = "apps.transferWrite";
    pub const APPS_TRANSFER_READ: &str = "apps.transferRead";
    pub const GITHUB_LIVE_EVENTS: &str = "github.liveEvents";
    pub const GITHUB_STATUS: &str = "github.status";
    pub const GITHUB_CONNECT: &str = "github.connect";
    pub const GITHUB_CANCEL: &str = "github.cancel";
    pub const GITHUB_DISCONNECT: &str = "github.disconnect";
    pub const GITHUB_REPOSITORIES: &str = "github.repositories";
    pub const GITHUB_FEED: &str = "github.feed";
    pub const GITHUB_COMMENTS: &str = "github.comments";
    pub const GITHUB_ADD_COMMENT: &str = "github.addComment";
    pub const GITHUB_REACT_COMMENT: &str = "github.reactComment";
    pub const GITHUB_UNREACT_COMMENT: &str = "github.unreactComment";
    pub const ISSUE_CREATE: &str = "issue.create";
    pub const ISSUE_LIST: &str = "issue.list";
    pub const ISSUE_READ: &str = "issue.read";
    pub const ISSUE_SLOT: &str = "issue.slot";
    pub const ISSUE_SLOT_CALL: &str = "issue.slotCall";
    pub const ISSUE_SLOT_CLOSE: &str = "issue.slotClose";
    pub const ISSUE_READ_TEXT: &str = "issue.readText";
    pub const ISSUE_UPDATE: &str = "issue.update";
    pub const ISSUE_SET_STATUS: &str = "issue.setStatus";
    pub const ISSUE_HAND_OFF: &str = "issue.handOff";
    pub const ISSUE_SET_HELPER: &str = "issue.setHelper";
    pub const ISSUE_COMMENT: &str = "issue.comment";
    pub const ISSUE_LINK_EXTERNAL: &str = "issue.linkExternal";
    pub const ISSUE_READ_SOURCE: &str = "issue.readSource";
    pub const ISSUE_SET_SOURCE: &str = "issue.setSource";
    pub const ISSUE_SYNC: &str = "issue.sync";
    pub const ISSUE_READ_GITHUB: &str = "issue.readGithub";
    pub const ISSUE_FOLLOW: &str = "issue.follow";
    pub const ISSUE_CHILDREN: &str = "issue.children";
    pub const ARTIFACT_CREATE: &str = "artifact.create";
    pub const ARTIFACT_RENAME: &str = "artifact.rename";
    pub const ARTIFACT_MOVE: &str = "artifact.move";
    pub const ARTIFACT_DELETE: &str = "artifact.delete";
    pub const ARTIFACT_CHATS: &str = "artifact.chats";
    pub const ARTIFACT_LINK: &str = "artifact.link";
    pub const ARTIFACT_UNLINK: &str = "artifact.unlink";
    pub const ARTIFACT_FOLLOW: &str = "artifact.follow";
    pub const FOLDER_LIST: &str = "folder.list";
    pub const FOLDER_CREATE: &str = "folder.create";
    pub const FOLDER_RENAME: &str = "folder.rename";
    pub const FOLDER_MOVE: &str = "folder.move";
    pub const FOLDER_DELETE: &str = "folder.delete";
    pub const ALL: &[&str] = &[
        PROVIDERS_CLOSE_ISSUE,
        PROVIDERS_PROBE,
        ARTIFACT_READ,
        ARTIFACT_GET,
        ARTIFACT_VERSIONS,
        ARTIFACT_LIBRARY,
        ARTIFACT_OPENED,
        ARTIFACT_REVISE,
        ARTIFACT_SAVE,
        RECORD_LIST,
        RECORD_READ,
        RECORD_WRITE,
        RECORD_DELETE,
        ARTIFACT_COMMENTS,
        ARTIFACT_REPLIES,
        ARTIFACT_COMMENT,
        ARTIFACT_REPLY,
        ARTIFACT_RESOLVE,
        MCP_CALL_TOOL,
        MCP_READ_RESOURCE,
        MCP_RELEASE_APP,
        MCP_SEND_MESSAGE,
        MCP_UPDATE_MODEL_CONTEXT,
        MCP_SERVERS_LIST,
        MCP_SERVERS_SAVE,
        MCP_SERVERS_REMOVE,
        MCP_SERVERS_INSPECT,
        MCP_SERVERS_AUTHORIZE,
        MCP_SERVERS_REVOKE,
        APPS_TRUSTED,
        APPS_UNTRUST,
        APPS_STARTER,
        APPS_REVIEW,
        APPS_INSTALL,
        APPS_UPDATE,
        APPS_INSTALLED,
        APPS_READ,
        APPS_CATALOGUE,
        APPS_CATALOGUE_READ,
        APPS_UNINSTALL,
        APPS_APPROVE_VERSION,
        APPS_BLOCK_SOURCE,
        APPS_SET_MOUNTED,
        APPS_PERMISSIONS,
        APPS_SET_PERMISSION,
        APPS_ISSUE_CREDENTIAL,
        APPS_REVOKE_CREDENTIALS,
        APPS_STOP,
        APPS_TRANSFER_BEGIN,
        APPS_TRANSFER_WRITE,
        APPS_TRANSFER_READ,
        GITHUB_LIVE_EVENTS,
        GITHUB_STATUS,
        GITHUB_CONNECT,
        GITHUB_CANCEL,
        GITHUB_DISCONNECT,
        GITHUB_REPOSITORIES,
        GITHUB_FEED,
        GITHUB_COMMENTS,
        GITHUB_ADD_COMMENT,
        GITHUB_REACT_COMMENT,
        GITHUB_UNREACT_COMMENT,
        ISSUE_CREATE,
        ISSUE_LIST,
        ISSUE_READ,
        ISSUE_SLOT,
        ISSUE_SLOT_CALL,
        ISSUE_SLOT_CLOSE,
        ISSUE_READ_TEXT,
        ISSUE_UPDATE,
        ISSUE_SET_STATUS,
        ISSUE_HAND_OFF,
        ISSUE_SET_HELPER,
        ISSUE_COMMENT,
        ISSUE_LINK_EXTERNAL,
        ISSUE_READ_SOURCE,
        ISSUE_SET_SOURCE,
        ISSUE_SYNC,
        ISSUE_READ_GITHUB,
        ISSUE_FOLLOW,
        ISSUE_CHILDREN,
        ARTIFACT_CREATE,
        ARTIFACT_RENAME,
        ARTIFACT_MOVE,
        ARTIFACT_DELETE,
        ARTIFACT_CHATS,
        ARTIFACT_LINK,
        ARTIFACT_UNLINK,
        ARTIFACT_FOLLOW,
        FOLDER_LIST,
        FOLDER_CREATE,
        FOLDER_RENAME,
        FOLDER_MOVE,
        FOLDER_DELETE,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvidersCloseIssueError {
    IssuesUnavailable,
    IssueSourceStale,
}
impl ErrorCode for ProvidersCloseIssueError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueSourceStale => "issue_source_stale",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvidersProbeError {
    AuditUnavailable,
}
impl ErrorCode for ProvidersProbeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactReadError {
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    AttachmentNotFound,
    AttachmentUnavailable,
    ArtifactNotFound,
}
impl ErrorCode for ArtifactReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}
impl ReadBack for ArtifactReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactGetError {
    ArtifactNotFound,
    ConversationNotFound,
}
impl ErrorCode for ArtifactGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactVersionsError {
    ArtifactNotFound,
    ConversationNotFound,
}
impl ErrorCode for ArtifactVersionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactLibraryError {}
impl ErrorCode for ArtifactLibraryError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactOpenedError {
    ArtifactNotFound,
    ConversationNotFound,
}
impl ErrorCode for ArtifactOpenedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactReviseError {
    ArtifactNotFound,
    ConversationNotFound,
    CapabilitiesRefused,
    Quota,
    IdempotencyConflict,
    StaleVersion,
    ReplaceRequired,
    NotADocument,
    VersionCap,
    AttachmentNotFound,
}
impl ErrorCode for ArtifactReviseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::Quota => "quota",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::StaleVersion => "stale_version",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::VersionCap => "version_cap",
            Self::AttachmentNotFound => "attachment_not_found",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactSaveError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationStateUnreadable,
    ConversationConfigurationChanged,
    ConversationCapacity,
    ConversationClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    AgentStartupDeadline,
    AgentSignInRequired,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ChannelNotFound,
    OwnerRequired,
    MethodUnavailable,
    AppLimitReached,
    Revoked,
    SubmissionConflict,
    SubmissionUnresolved,
    IdempotencyConflict,
    ReplaceRequired,
    VersionCap,
    Quota,
    OutputsFull,
}
impl ErrorCode for ArtifactSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentExited(_) => "agent_exited",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ChannelNotFound => "channel_not_found",
            Self::OwnerRequired => "owner_required",
            Self::MethodUnavailable => "method_unavailable",
            Self::AppLimitReached => "app_limit_reached",
            Self::Revoked => "revoked",
            Self::SubmissionConflict => "submission_conflict",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::ReplaceRequired => "replace_required",
            Self::VersionCap => "version_cap",
            Self::Quota => "quota",
            Self::OutputsFull => "outputs_full",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ArtifactSaveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "channel_not_found" => Some(Self::ChannelNotFound),
            "owner_required" => Some(Self::OwnerRequired),
            "method_unavailable" => Some(Self::MethodUnavailable),
            "app_limit_reached" => Some(Self::AppLimitReached),
            "revoked" => Some(Self::Revoked),
            "submission_conflict" => Some(Self::SubmissionConflict),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "idempotency_conflict" => Some(Self::IdempotencyConflict),
            "replace_required" => Some(Self::ReplaceRequired),
            "version_cap" => Some(Self::VersionCap),
            "quota" => Some(Self::Quota),
            "outputs_full" => Some(Self::OutputsFull),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordListError {
    AppNotInstalled,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordReadError {
    AppsStorageUnavailable,
}
impl ErrorCode for RecordReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordWriteError {
    AppNotInstalled,
    AppRecordConflict(shapes::AppRecordConflict),
    AppRecordsFull,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordWriteError {
    fn code(&self) -> &'static str {
        match self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppRecordConflict(_) => "app_record_conflict",
            Self::AppRecordsFull => "app_records_full",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AppRecordConflict(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordDeleteError {
    AppNotInstalled,
    AppRecordConflict(shapes::AppRecordConflict),
    AppsAuditUnavailable,
    AppsStorageUnavailable,
}
impl ErrorCode for RecordDeleteError {
    fn code(&self) -> &'static str {
        match self {
            Self::AppNotInstalled => "app_not_installed",
            Self::AppRecordConflict(_) => "app_record_conflict",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AppRecordConflict(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactCommentsError {
    ArtifactNotFound,
    ConversationNotFound,
}
impl ErrorCode for ArtifactCommentsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactRepliesError {
    ArtifactNotFound,
    ConversationNotFound,
    CommentTargetGone,
}
impl ErrorCode for ArtifactRepliesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CommentTargetGone => "comment_target_gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactCommentError {
    ArtifactNotFound,
    ConversationNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    Quota,
    RateLimited,
    IdempotencyConflict,
}
impl ErrorCode for ArtifactCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::IdempotencyConflict => "idempotency_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactReplyError {
    ArtifactNotFound,
    ConversationNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    Quota,
    RateLimited,
    IdempotencyConflict,
}
impl ErrorCode for ArtifactReplyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
            Self::IdempotencyConflict => "idempotency_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactResolveError {
    ArtifactNotFound,
    ConversationNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    RateLimited,
    IdempotencyConflict,
}
impl ErrorCode for ArtifactResolveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::RateLimited => "rate_limited",
            Self::IdempotencyConflict => "idempotency_conflict",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpCallToolError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationStateUnreadable,
    ConversationConfigurationChanged,
    ConversationCapacity,
    ConversationClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    McpAppUnknown,
    McpServerMismatch,
    McpCancelled,
    McpToolNotForApp,
    McpRequestTooLarge,
    McpApprovalDenied,
    McpApprovalExpired,
    McpSessionUnavailable,
    McpTimedOut,
    McpResultTooLarge,
    McpUnreachable,
    McpUnauthorized,
    McpInsufficientScope,
    McpRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
}
impl ErrorCode for McpCallToolError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::McpAppUnknown => "mcp_app_unknown",
            Self::McpServerMismatch => "mcp_server_mismatch",
            Self::McpCancelled => "mcp_cancelled",
            Self::McpToolNotForApp => "mcp_tool_not_for_app",
            Self::McpRequestTooLarge => "mcp_request_too_large",
            Self::McpApprovalDenied => "mcp_approval_denied",
            Self::McpApprovalExpired => "mcp_approval_expired",
            Self::McpSessionUnavailable => "mcp_session_unavailable",
            Self::McpTimedOut => "mcp_timed_out",
            Self::McpResultTooLarge => "mcp_result_too_large",
            Self::McpUnreachable => "mcp_unreachable",
            Self::McpUnauthorized => "mcp_unauthorized",
            Self::McpInsufficientScope => "mcp_insufficient_scope",
            Self::McpRemoteError(_) => "mcp_remote_error",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpRemoteError(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for McpCallToolError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "mcp_app_unknown" => Some(Self::McpAppUnknown),
            "mcp_server_mismatch" => Some(Self::McpServerMismatch),
            "mcp_cancelled" => Some(Self::McpCancelled),
            "mcp_tool_not_for_app" => Some(Self::McpToolNotForApp),
            "mcp_request_too_large" => Some(Self::McpRequestTooLarge),
            "mcp_approval_denied" => Some(Self::McpApprovalDenied),
            "mcp_approval_expired" => Some(Self::McpApprovalExpired),
            "mcp_session_unavailable" => Some(Self::McpSessionUnavailable),
            "mcp_timed_out" => Some(Self::McpTimedOut),
            "mcp_result_too_large" => Some(Self::McpResultTooLarge),
            "mcp_unreachable" => Some(Self::McpUnreachable),
            "mcp_unauthorized" => Some(Self::McpUnauthorized),
            "mcp_insufficient_scope" => Some(Self::McpInsufficientScope),
            "mcp_remote_error" => Some(Self::McpRemoteError(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpReadResourceError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationStateUnreadable,
    ConversationConfigurationChanged,
    ConversationCapacity,
    ConversationClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    McpAppUnknown,
    McpServerMismatch,
    McpCancelled,
    McpSessionUnavailable,
    McpTimedOut,
    McpResultTooLarge,
    McpUnreachable,
    McpUnauthorized,
    McpInsufficientScope,
    McpRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
}
impl ErrorCode for McpReadResourceError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::McpAppUnknown => "mcp_app_unknown",
            Self::McpServerMismatch => "mcp_server_mismatch",
            Self::McpCancelled => "mcp_cancelled",
            Self::McpSessionUnavailable => "mcp_session_unavailable",
            Self::McpTimedOut => "mcp_timed_out",
            Self::McpResultTooLarge => "mcp_result_too_large",
            Self::McpUnreachable => "mcp_unreachable",
            Self::McpUnauthorized => "mcp_unauthorized",
            Self::McpInsufficientScope => "mcp_insufficient_scope",
            Self::McpRemoteError(_) => "mcp_remote_error",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpRemoteError(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for McpReadResourceError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "mcp_app_unknown" => Some(Self::McpAppUnknown),
            "mcp_server_mismatch" => Some(Self::McpServerMismatch),
            "mcp_cancelled" => Some(Self::McpCancelled),
            "mcp_session_unavailable" => Some(Self::McpSessionUnavailable),
            "mcp_timed_out" => Some(Self::McpTimedOut),
            "mcp_result_too_large" => Some(Self::McpResultTooLarge),
            "mcp_unreachable" => Some(Self::McpUnreachable),
            "mcp_unauthorized" => Some(Self::McpUnauthorized),
            "mcp_insufficient_scope" => Some(Self::McpInsufficientScope),
            "mcp_remote_error" => Some(Self::McpRemoteError(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpReleaseAppError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationConfigurationChanged,
}
impl ErrorCode for McpReleaseAppError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
        }
    }
}
impl ReadBack for McpReleaseAppError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpSendMessageError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationStateUnreadable,
    ConversationConfigurationChanged,
    ConversationCapacity,
    ConversationClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    McpAppUnknown,
    McpServerMismatch,
    McpCancelled,
    McpRequestTooLarge,
    McpApprovalDenied,
    McpApprovalExpired,
    TurnRunning,
    SubmissionConflict,
    SubmissionUnresolved,
    ApprovalModeNotApplied,
    ModelChangeUncertain,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    ContextNotRestored,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    AppLimitReached,
    Revoked,
}
impl ErrorCode for McpSendMessageError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::McpAppUnknown => "mcp_app_unknown",
            Self::McpServerMismatch => "mcp_server_mismatch",
            Self::McpCancelled => "mcp_cancelled",
            Self::McpRequestTooLarge => "mcp_request_too_large",
            Self::McpApprovalDenied => "mcp_approval_denied",
            Self::McpApprovalExpired => "mcp_approval_expired",
            Self::TurnRunning => "turn_running",
            Self::SubmissionConflict => "submission_conflict",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::AgentExited(_) => "agent_exited",
            Self::ContextNotRestored => "context_not_restored",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::AppLimitReached => "app_limit_reached",
            Self::Revoked => "revoked",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for McpSendMessageError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "mcp_app_unknown" => Some(Self::McpAppUnknown),
            "mcp_server_mismatch" => Some(Self::McpServerMismatch),
            "mcp_cancelled" => Some(Self::McpCancelled),
            "mcp_request_too_large" => Some(Self::McpRequestTooLarge),
            "mcp_approval_denied" => Some(Self::McpApprovalDenied),
            "mcp_approval_expired" => Some(Self::McpApprovalExpired),
            "turn_running" => Some(Self::TurnRunning),
            "submission_conflict" => Some(Self::SubmissionConflict),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "app_limit_reached" => Some(Self::AppLimitReached),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpUpdateModelContextError {
    ConversationNotFound,
    ConversationDeleted,
    ConversationStorageUnavailable,
    ConversationStateUnreadable,
    ConversationConfigurationChanged,
    ConversationCapacity,
    ConversationClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    McpAppUnknown,
    McpServerMismatch,
    McpCancelled,
    McpRequestTooLarge,
}
impl ErrorCode for McpUpdateModelContextError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::McpAppUnknown => "mcp_app_unknown",
            Self::McpServerMismatch => "mcp_server_mismatch",
            Self::McpCancelled => "mcp_cancelled",
            Self::McpRequestTooLarge => "mcp_request_too_large",
        }
    }
}
impl ReadBack for McpUpdateModelContextError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "mcp_app_unknown" => Some(Self::McpAppUnknown),
            "mcp_server_mismatch" => Some(Self::McpServerMismatch),
            "mcp_cancelled" => Some(Self::McpCancelled),
            "mcp_request_too_large" => Some(Self::McpRequestTooLarge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersListError {
    McpServersNotConfigured,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersListError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersSaveError {
    McpServersNotConfigured,
    McpServersInvalid(shapes::McpServersInvalidDetails),
    McpServersReservedName,
    McpServersNotFound,
    McpServersRevisionConflict(shapes::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServersAuthorizationHeld(shapes::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid(_) => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServersAuthorizationHeld(_) => "mcp_servers_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersInvalid(details) => Some(json!(details)),
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServersAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersRemoveError {
    McpServersNotConfigured,
    McpServersReservedName,
    McpServersNotFound,
    McpServersRevisionConflict(shapes::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServersAuthorizationHeld(shapes::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServersAuthorizationHeld(_) => "mcp_servers_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServersAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersInspectError {
    McpServersNotConfigured,
    McpServersInvalid(shapes::McpServersInvalidDetails),
    McpServersReservedName,
    McpServersNotFound,
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServersStopping,
    McpServerStartFailed,
    McpServerTimedOut,
    McpServerGone,
    McpServerMalformed,
    McpServerRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
    McpServerUnreachable,
    McpServerUnauthorized,
    McpServerInsufficientScope,
    McpServerSessionCollision,
}
impl ErrorCode for McpServersInspectError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersInvalid(_) => "mcp_servers_invalid",
            Self::McpServersReservedName => "mcp_servers_reserved_name",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStopping => "mcp_servers_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError(_) => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerSessionCollision => "mcp_server_session_collision",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersInvalid(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServerRemoteError(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersAuthorizeError {
    McpServersNotConfigured,
    McpServersNotFound,
    McpServersRevisionConflict(shapes::McpServersRevisionConflictDetails),
    McpServersBusy,
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServersStoreUnavailable,
    McpServersRegistrationUnsupported,
    McpServersDiscoveryFailed,
    McpServersAuthorizationIncomplete,
}
impl ErrorCode for McpServersAuthorizeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersBusy => "mcp_servers_busy",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServersStoreUnavailable => "mcp_servers_store_unavailable",
            Self::McpServersRegistrationUnsupported => "mcp_servers_registration_unsupported",
            Self::McpServersDiscoveryFailed => "mcp_servers_discovery_failed",
            Self::McpServersAuthorizationIncomplete => "mcp_servers_authorization_incomplete",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersRevokeError {
    McpServersNotConfigured,
    McpServersNotFound,
    McpServersRevisionConflict(shapes::McpServersRevisionConflictDetails),
    McpServersConfigInvalid,
    McpServersConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpServersStorageUnavailable(shapes::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersRevokeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServersNotConfigured => "mcp_servers_not_configured",
            Self::McpServersNotFound => "mcp_servers_not_found",
            Self::McpServersRevisionConflict(_) => "mcp_servers_revision_conflict",
            Self::McpServersConfigInvalid => "mcp_servers_config_invalid",
            Self::McpServersConfigTooLarge(_) => "mcp_servers_config_too_large",
            Self::McpServersStorageUnavailable(_) => "mcp_servers_storage_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServersRevisionConflict(details) => Some(json!(details)),
            Self::McpServersConfigTooLarge(details) => {
                details.as_ref().map(|details| json!(details))
            }
            Self::McpServersStorageUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsTrustedError {}
impl ErrorCode for AppsTrustedError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsUntrustError {}
impl ErrorCode for AppsUntrustError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsStarterError {
    AppsNotConfigured,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferNotFound,
    AppTransferCapacity,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsStarterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsReviewError {
    AppsNotConfigured,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferNotFound,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsReviewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsInstallError {
    AppsNotConfigured,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferNotFound,
    AppReviewStale,
    AppBlocked,
    AppAlreadyInstalled,
    AppsLimitReached,
    AppNotInstalled,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsInstallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppReviewStale => "app_review_stale",
            Self::AppBlocked => "app_blocked",
            Self::AppAlreadyInstalled => "app_already_installed",
            Self::AppsLimitReached => "apps_limit_reached",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsUpdateError {
    AppsNotConfigured,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferNotFound,
    AppReviewStale,
    AppBlocked,
    AppsLimitReached,
    AppNotInstalled,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsUpdateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppReviewStale => "app_review_stale",
            Self::AppBlocked => "app_blocked",
            Self::AppsLimitReached => "apps_limit_reached",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsInstalledError {
    AppsNotConfigured,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsInstalledError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsReadError {
    AppsNotConfigured,
    AppNotInstalled,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferCapacity,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsCatalogueError {
    AppsNotConfigured,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsCatalogueError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsCatalogueReadError {
    AppsNotConfigured,
    AppNotInstalled,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferCapacity,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsCatalogueReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsUninstallError {
    AppsNotConfigured,
    AppNotInstalled,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsUninstallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsApproveVersionError {
    AppsNotConfigured,
    AppPackageInvalid,
    AppPackageTooLarge,
    AppTransferNotFound,
    AppReviewStale,
    AppSourceMissing,
    AppTeamRulesFull,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
}
impl ErrorCode for AppsApproveVersionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppPackageInvalid => "app_package_invalid",
            Self::AppPackageTooLarge => "app_package_too_large",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppReviewStale => "app_review_stale",
            Self::AppSourceMissing => "app_source_missing",
            Self::AppTeamRulesFull => "app_team_rules_full",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsBlockSourceError {
    AppsNotConfigured,
    AppTeamRulesFull,
    AppRequestConflict,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsBlockSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppTeamRulesFull => "app_team_rules_full",
            Self::AppRequestConflict => "app_request_conflict",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsSetMountedError {
    AppsNotConfigured,
    AppNotInstalled,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
}
impl ErrorCode for AppsSetMountedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsPermissionsError {
    AppsNotConfigured,
    AppNotInstalled,
    AppsStorageUnavailable,
}
impl ErrorCode for AppsPermissionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsSetPermissionError {
    AppsNotConfigured,
    AppNotInstalled,
    AppPermissionNotRequested,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsSetPermissionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppPermissionNotRequested => "app_permission_not_requested",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsIssueCredentialError {
    AppsNotConfigured,
    AppNotInstalled,
    AppBlocked,
    AppReviewStale,
    AppRequestsNothing,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsIssueCredentialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppBlocked => "app_blocked",
            Self::AppReviewStale => "app_review_stale",
            Self::AppRequestsNothing => "app_requests_nothing",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsRevokeCredentialsError {
    AppsNotConfigured,
    AppsAuditUnavailable,
    AppCredentialConflict,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsRevokeCredentialsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialConflict => "app_credential_conflict",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsStopError {
    AppsNotConfigured,
    AppNotInstalled,
    AppsStorageUnavailable,
    AppsAuditUnavailable,
    AppCredentialsUnavailable,
    AppConversationsUnavailable,
}
impl ErrorCode for AppsStopError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppNotInstalled => "app_not_installed",
            Self::AppsStorageUnavailable => "apps_storage_unavailable",
            Self::AppsAuditUnavailable => "apps_audit_unavailable",
            Self::AppCredentialsUnavailable => "app_credentials_unavailable",
            Self::AppConversationsUnavailable => "app_conversations_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsTransferBeginError {
    AppsNotConfigured,
    AppTransferCapacity,
    AppPackageTooLarge,
}
impl ErrorCode for AppsTransferBeginError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppTransferCapacity => "app_transfer_capacity",
            Self::AppPackageTooLarge => "app_package_too_large",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsTransferWriteError {
    AppsNotConfigured,
    AppTransferNotFound,
    AppTransferMismatch,
}
impl ErrorCode for AppsTransferWriteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppTransferNotFound => "app_transfer_not_found",
            Self::AppTransferMismatch => "app_transfer_mismatch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppsTransferReadError {
    AppsNotConfigured,
    AppTransferNotFound,
}
impl ErrorCode for AppsTransferReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AppsNotConfigured => "apps_not_configured",
            Self::AppTransferNotFound => "app_transfer_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubLiveEventsError {
    GithubNotConfigured,
    VaultLocked,
    GithubLiveUnavailable,
    GithubLiveCapacity,
}
impl ErrorCode for GithubLiveEventsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveCapacity => "github_live_capacity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubStatusError {
    GithubNotConfigured,
    VaultLocked,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubConnectError {
    GithubNotConfigured,
    VaultLocked,
    GithubUnreachable,
    GithubRejected,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCancelError {
    GithubNotConfigured,
    VaultLocked,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubCancelError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubDisconnectError {
    GithubNotConfigured,
    VaultLocked,
    GithubStorageUnavailable,
    GithubAuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubStorageUnavailable => "github_storage_unavailable",
            Self::GithubAuditUnavailable => "github_audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubRepositoriesError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubRepositoriesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubFeedError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubFeedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCommentsError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubCommentsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAddCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubAddCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubReactCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubReactCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubUnreactCommentError {
    GithubNotConfigured,
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubUnreactCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::GithubNotConfigured => "github_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCreateError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueParentTooDeep,
    IssueParentOtherProject,
    IssueProjectExternal,
    IssueTooManyLinks,
    IssueThreadNotFound,
    IssueThreadNotStarted,
}
impl ErrorCode for IssueCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueProjectExternal => "issue_project_external",
            Self::IssueTooManyLinks => "issue_too_many_links",
            Self::IssueThreadNotFound => "issue_thread_not_found",
            Self::IssueThreadNotStarted => "issue_thread_not_started",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueListError {
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueReadError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSlotError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueSlotClosed,
    IssueSlotCapacity,
    IssueSourceUnreachable,
}
impl ErrorCode for IssueSlotError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotCapacity => "issue_slot_capacity",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSlotCallError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueSlotClosed,
    IssueSourceUnreachable,
}
impl ErrorCode for IssueSlotCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSlotCloseError {}
impl ErrorCode for IssueSlotCloseError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueReadTextError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueReadTextError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueUpdateError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueUnchanged,
    IssueMirrorField,
    IssueOwnParent,
    IssueParentCycle,
    IssueParentTooDeep,
    IssueParentOtherProject,
    IssueProjectExternal,
}
impl ErrorCode for IssueUpdateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::IssueProjectExternal => "issue_project_external",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSetStatusError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueStatusMove,
}
impl ErrorCode for IssueSetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueStatusMove => "issue_status_move",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueHandOffError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueClosed,
    IssueAlreadyThere,
    IssueNotThere,
    IssueThreadNotFound,
    IssueThreadNotStarted,
}
impl ErrorCode for IssueHandOffError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueClosed => "issue_closed",
            Self::IssueAlreadyThere => "issue_already_there",
            Self::IssueNotThere => "issue_not_there",
            Self::IssueThreadNotFound => "issue_thread_not_found",
            Self::IssueThreadNotStarted => "issue_thread_not_started",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSetHelperError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueClosed,
    IssueAlreadyThere,
    IssueNotThere,
    IssueTooManyHelpers,
    IssueThreadNotFound,
}
impl ErrorCode for IssueSetHelperError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueClosed => "issue_closed",
            Self::IssueAlreadyThere => "issue_already_there",
            Self::IssueNotThere => "issue_not_there",
            Self::IssueTooManyHelpers => "issue_too_many_helpers",
            Self::IssueThreadNotFound => "issue_thread_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueCommentError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueLinkExternalError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueStale,
    IssueAlreadyThere,
    IssueNotThere,
    IssueTooManyLinks,
    IssueMirrorField,
}
impl ErrorCode for IssueLinkExternalError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueStale => "issue_stale",
            Self::IssueAlreadyThere => "issue_already_there",
            Self::IssueNotThere => "issue_not_there",
            Self::IssueTooManyLinks => "issue_too_many_links",
            Self::IssueMirrorField => "issue_mirror_field",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueReadSourceError {
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueReadSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSetSourceError {
    IssueNotPermitted,
    IssuesUnavailable,
    IssueSourceStale,
    IssueSourceNotConnected,
    IssueSourceNotFound,
    IssueSourceUnauthorized,
    IssueSourceUnreachable,
}
impl ErrorCode for IssueSetSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueSourceStale => "issue_source_stale",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSyncError {
    IssueNotPermitted,
    IssuesUnavailable,
    IssueProjectNotExternal,
    IssueSourcePending,
    IssueSourceStale,
}
impl ErrorCode for IssueSyncError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueProjectNotExternal => "issue_project_not_external",
            Self::IssueSourcePending => "issue_source_pending",
            Self::IssueSourceStale => "issue_source_stale",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueReadGithubError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
    IssueSourceNotConnected,
    IssueSourceUnauthorized,
    IssueSourceUnreachable,
    IssueSourceRateLimited,
}
impl ErrorCode for IssueReadGithubError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueFollowError {
    FollowLimitReached,
    IssueNotPermitted,
}
impl ErrorCode for IssueFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::IssueNotPermitted => "issue_not_permitted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueChildrenError {
    IssueNotFound,
    IssueNotPermitted,
    IssuesUnavailable,
}
impl ErrorCode for IssueChildrenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueNotPermitted => "issue_not_permitted",
            Self::IssuesUnavailable => "issues_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactCreateError {
    ArtifactNotFound,
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    ArtifactStorageFull,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::ArtifactStorageFull => "artifact_storage_full",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactRenameError {
    ArtifactNotFound,
    StaleChange,
    TypeChanged,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::StaleChange => "stale_change",
            Self::TypeChanged => "type_changed",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactMoveError {
    ArtifactNotFound,
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactDeleteError {
    ArtifactNotFound,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactChatsError {
    ArtifactNotFound,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactChatsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactLinkError {
    ArtifactNotFound,
    ConversationNotFound,
    LinksFull,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactLinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::LinksFull => "links_full",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactUnlinkError {
    ArtifactNotFound,
    ConversationNotFound,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for ArtifactUnlinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactFollowError {
    FollowLimitReached,
    ArtifactNotFound,
}
impl ErrorCode for ArtifactFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderListError {
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderCreateError {
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    LibraryLimitReached,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRenameError {
    FolderNotFound,
    StaleChange,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::StaleChange => "stale_change",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMoveError {
    FolderNotFound,
    ProjectNotFound,
    FolderCycle,
    DifferentOwner,
    LibraryLimitReached,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderDeleteError {
    FolderNotFound,
    RequestConflict,
    LibraryStorageUnavailable,
}
impl ErrorCode for FolderDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::RequestConflict => "request_conflict",
            Self::LibraryStorageUnavailable => "library_storage_unavailable",
        }
    }
}
pub struct ProvidersCloseIssue;
impl Method for ProvidersCloseIssue {
    const NAME: &'static str = names::PROVIDERS_CLOSE_ISSUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::ProviderCloseParams;
    type Answer = shapes::ProviderCloseResult;
    type Error = ProvidersCloseIssueError;
}
pub struct ProvidersProbe;
impl Method for ProvidersProbe {
    const NAME: &'static str = names::PROVIDERS_PROBE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::ProviderProbeParams;
    type Answer = shapes::ProviderProbeResult;
    type Error = ProvidersProbeError;
}
pub struct ArtifactRead;
impl Method for ArtifactRead {
    const NAME: &'static str = names::ARTIFACT_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactReadParams;
    type Answer = shapes::ArtifactReadResult;
    type Error = ArtifactReadError;
}
pub struct ArtifactGet;
impl Method for ArtifactGet {
    const NAME: &'static str = names::ARTIFACT_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactGetParams;
    type Answer = shapes::ArtifactGetResult;
    type Error = ArtifactGetError;
}
pub struct ArtifactVersions;
impl Method for ArtifactVersions {
    const NAME: &'static str = names::ARTIFACT_VERSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactVersionsParams;
    type Answer = shapes::ArtifactVersionsResult;
    type Error = ArtifactVersionsError;
}
pub struct ArtifactLibrary;
impl Method for ArtifactLibrary {
    const NAME: &'static str = names::ARTIFACT_LIBRARY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactLibraryParams;
    type Answer = shapes::ArtifactLibraryResult;
    type Error = ArtifactLibraryError;
}
pub struct ArtifactOpened;
impl Method for ArtifactOpened {
    const NAME: &'static str = names::ARTIFACT_OPENED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactOpenedParams;
    type Answer = shapes::ArtifactOpenedResult;
    type Error = ArtifactOpenedError;
}
pub struct ArtifactRevise;
impl Method for ArtifactRevise {
    const NAME: &'static str = names::ARTIFACT_REVISE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactReviseParams;
    type Answer = shapes::ArtifactWriteResult;
    type Error = ArtifactReviseError;
}
pub struct ArtifactSave;
impl Method for ArtifactSave {
    const NAME: &'static str = names::ARTIFACT_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ArtifactSaveParams;
    type Answer = shapes::ArtifactSaveResult;
    type Error = ArtifactSaveError;
}
pub struct RecordList;
impl Method for RecordList {
    const NAME: &'static str = names::RECORD_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppRecordListParams;
    type Answer = shapes::AppRecordListResult;
    type Error = RecordListError;
}
pub struct RecordRead;
impl Method for RecordRead {
    const NAME: &'static str = names::RECORD_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppRecordReadParams;
    type Answer = shapes::AppRecordReadResult;
    type Error = RecordReadError;
}
pub struct RecordWrite;
impl Method for RecordWrite {
    const NAME: &'static str = names::RECORD_WRITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppRecordWriteParams;
    type Answer = shapes::AppRecordWriteResult;
    type Error = RecordWriteError;
}
pub struct RecordDelete;
impl Method for RecordDelete {
    const NAME: &'static str = names::RECORD_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppRecordDeleteParams;
    type Answer = shapes::AppRecordDeleteResult;
    type Error = RecordDeleteError;
}
pub struct ArtifactComments;
impl Method for ArtifactComments {
    const NAME: &'static str = names::ARTIFACT_COMMENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactCommentsParams;
    type Answer = nessa_product_values::shapes::ArtifactCommentsResult;
    type Error = ArtifactCommentsError;
}
pub struct ArtifactReplies;
impl Method for ArtifactReplies {
    const NAME: &'static str = names::ARTIFACT_REPLIES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactRepliesParams;
    type Answer = shapes::ArtifactRepliesResult;
    type Error = ArtifactRepliesError;
}
pub struct ArtifactComment;
impl Method for ArtifactComment {
    const NAME: &'static str = names::ARTIFACT_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactCommentParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactCommentError;
}
pub struct ArtifactReply;
impl Method for ArtifactReply {
    const NAME: &'static str = names::ARTIFACT_REPLY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactReplyParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactReplyError;
}
pub struct ArtifactResolve;
impl Method for ArtifactResolve {
    const NAME: &'static str = names::ARTIFACT_RESOLVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactResolveParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactResolveError;
}
pub struct McpCallTool;
impl Method for McpCallTool {
    const NAME: &'static str = names::MCP_CALL_TOOL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpCallToolParams;
    type Answer = shapes::McpCallToolResult;
    type Error = McpCallToolError;
}
pub struct McpReadResource;
impl Method for McpReadResource {
    const NAME: &'static str = names::MCP_READ_RESOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpReadResourceParams;
    type Answer = shapes::McpReadResourceResult;
    type Error = McpReadResourceError;
}
pub struct McpReleaseApp;
impl Method for McpReleaseApp {
    const NAME: &'static str = names::MCP_RELEASE_APP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::McpReleaseAppParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = McpReleaseAppError;
}
pub struct McpSendMessage;
impl Method for McpSendMessage {
    const NAME: &'static str = names::MCP_SEND_MESSAGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpSendMessageParams;
    type Answer = shapes::McpSendMessageResult;
    type Error = McpSendMessageError;
}
pub struct McpUpdateModelContext;
impl Method for McpUpdateModelContext {
    const NAME: &'static str = names::MCP_UPDATE_MODEL_CONTEXT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpUpdateModelContextParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = McpUpdateModelContextError;
}
pub struct McpServersList;
impl Method for McpServersList {
    const NAME: &'static str = names::MCP_SERVERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::McpServersListResult;
    type Error = McpServersListError;
}
pub struct McpServersSave;
impl Method for McpServersSave {
    const NAME: &'static str = names::MCP_SERVERS_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::McpServersSaveParams;
    type Answer = shapes::McpServersWriteResult;
    type Error = McpServersSaveError;
}
pub struct McpServersRemove;
impl Method for McpServersRemove {
    const NAME: &'static str = names::MCP_SERVERS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::McpServersRemoveParams;
    type Answer = shapes::McpServersWriteResult;
    type Error = McpServersRemoveError;
}
pub struct McpServersInspect;
impl Method for McpServersInspect {
    const NAME: &'static str = names::MCP_SERVERS_INSPECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::McpServersInspectParams;
    type Answer = shapes::McpServersInspectResult;
    type Error = McpServersInspectError;
}
pub struct McpServersAuthorize;
impl Method for McpServersAuthorize {
    const NAME: &'static str = names::MCP_SERVERS_AUTHORIZE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::McpServersAuthorizeParams;
    type Answer = shapes::McpServersAuthorizeResult;
    type Error = McpServersAuthorizeError;
}
pub struct McpServersRevoke;
impl Method for McpServersRevoke {
    const NAME: &'static str = names::MCP_SERVERS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::McpServersRevokeParams;
    type Answer = shapes::McpServersRevokeResult;
    type Error = McpServersRevokeError;
}
pub struct AppsTrusted;
impl Method for AppsTrusted {
    const NAME: &'static str = names::APPS_TRUSTED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AppsTrustedResult;
    type Error = AppsTrustedError;
}
pub struct AppsUntrust;
impl Method for AppsUntrust {
    const NAME: &'static str = names::APPS_UNTRUST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsUntrustParams;
    type Answer = shapes::AppsUntrustResult;
    type Error = AppsUntrustError;
}
pub struct AppsStarter;
impl Method for AppsStarter {
    const NAME: &'static str = names::APPS_STARTER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsStarterParams;
    type Answer = shapes::AppsPackageResult;
    type Error = AppsStarterError;
}
pub struct AppsReview;
impl Method for AppsReview {
    const NAME: &'static str = names::APPS_REVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsReviewParams;
    type Answer = shapes::AppReview;
    type Error = AppsReviewError;
}
pub struct AppsInstall;
impl Method for AppsInstall {
    const NAME: &'static str = names::APPS_INSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsInstallParams;
    type Answer = shapes::AppsInstallResult;
    type Error = AppsInstallError;
}
pub struct AppsUpdate;
impl Method for AppsUpdate {
    const NAME: &'static str = names::APPS_UPDATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsUpdateParams;
    type Answer = shapes::AppsUpdateResult;
    type Error = AppsUpdateError;
}
pub struct AppsInstalled;
impl Method for AppsInstalled {
    const NAME: &'static str = names::APPS_INSTALLED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AppsInstalledResult;
    type Error = AppsInstalledError;
}
pub struct AppsRead;
impl Method for AppsRead {
    const NAME: &'static str = names::APPS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsReadParams;
    type Answer = shapes::AppsPackageResult;
    type Error = AppsReadError;
}
pub struct AppsCatalogue;
impl Method for AppsCatalogue {
    const NAME: &'static str = names::APPS_CATALOGUE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AppsCatalogueResult;
    type Error = AppsCatalogueError;
}
pub struct AppsCatalogueRead;
impl Method for AppsCatalogueRead {
    const NAME: &'static str = names::APPS_CATALOGUE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsCatalogueReadParams;
    type Answer = shapes::AppsPackageResult;
    type Error = AppsCatalogueReadError;
}
pub struct AppsUninstall;
impl Method for AppsUninstall {
    const NAME: &'static str = names::APPS_UNINSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsUninstallParams;
    type Answer = shapes::AppsUninstallResult;
    type Error = AppsUninstallError;
}
pub struct AppsApproveVersion;
impl Method for AppsApproveVersion {
    const NAME: &'static str = names::APPS_APPROVE_VERSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsApproveVersionParams;
    type Answer = shapes::AppsApproveVersionResult;
    type Error = AppsApproveVersionError;
}
pub struct AppsBlockSource;
impl Method for AppsBlockSource {
    const NAME: &'static str = names::APPS_BLOCK_SOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsBlockSourceParams;
    type Answer = shapes::AppsBlockSourceResult;
    type Error = AppsBlockSourceError;
}
pub struct AppsSetMounted;
impl Method for AppsSetMounted {
    const NAME: &'static str = names::APPS_SET_MOUNTED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsSetMountedParams;
    type Answer = shapes::AppsSetMountedResult;
    type Error = AppsSetMountedError;
}
pub struct AppsPermissions;
impl Method for AppsPermissions {
    const NAME: &'static str = names::APPS_PERMISSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsPermissionsParams;
    type Answer = shapes::AppsPermissionsResult;
    type Error = AppsPermissionsError;
}
pub struct AppsSetPermission;
impl Method for AppsSetPermission {
    const NAME: &'static str = names::APPS_SET_PERMISSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsSetPermissionParams;
    type Answer = shapes::AppsSetPermissionResult;
    type Error = AppsSetPermissionError;
}
pub struct AppsIssueCredential;
impl Method for AppsIssueCredential {
    const NAME: &'static str = names::APPS_ISSUE_CREDENTIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsIssueCredentialParams;
    type Answer = shapes::AppsIssueCredentialResult;
    type Error = AppsIssueCredentialError;
}
pub struct AppsRevokeCredentials;
impl Method for AppsRevokeCredentials {
    const NAME: &'static str = names::APPS_REVOKE_CREDENTIALS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsRevokeCredentialsParams;
    type Answer = shapes::AppsRevokeCredentialsResult;
    type Error = AppsRevokeCredentialsError;
}
pub struct AppsStop;
impl Method for AppsStop {
    const NAME: &'static str = names::APPS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::AppsStopParams;
    type Answer = shapes::AppsStopResult;
    type Error = AppsStopError;
}
pub struct AppsTransferBegin;
impl Method for AppsTransferBegin {
    const NAME: &'static str = names::APPS_TRANSFER_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsTransferBeginParams;
    type Answer = shapes::AppsTransferBeginResult;
    type Error = AppsTransferBeginError;
}
pub struct AppsTransferWrite;
impl Method for AppsTransferWrite {
    const NAME: &'static str = names::APPS_TRANSFER_WRITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsTransferWriteParams;
    type Answer = shapes::AppsTransferWriteResult;
    type Error = AppsTransferWriteError;
}
pub struct AppsTransferRead;
impl Method for AppsTransferRead {
    const NAME: &'static str = names::APPS_TRANSFER_READ;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AppsTransferReadParams;
    type Answer = shapes::AppsTransferReadResult;
    type Error = AppsTransferReadError;
}
pub struct GithubLiveEvents;
impl Method for GithubLiveEvents {
    const NAME: &'static str = names::GITHUB_LIVE_EVENTS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::GithubLiveEventsParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubLiveEventsError;
}
pub struct GithubStatus;
impl Method for GithubStatus {
    const NAME: &'static str = names::GITHUB_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubStatusError;
}
pub struct GithubConnect;
impl Method for GithubConnect {
    const NAME: &'static str = names::GITHUB_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubConnectError;
}
pub struct GithubCancel;
impl Method for GithubCancel {
    const NAME: &'static str = names::GITHUB_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubCancelError;
}
pub struct GithubDisconnect;
impl Method for GithubDisconnect {
    const NAME: &'static str = names::GITHUB_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubDisconnectError;
}
pub struct GithubRepositories;
impl Method for GithubRepositories {
    const NAME: &'static str = names::GITHUB_REPOSITORIES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = NoParams;
    type Answer = shapes::GithubRepositoriesResult;
    type Error = GithubRepositoriesError;
}
pub struct GithubFeed;
impl Method for GithubFeed {
    const NAME: &'static str = names::GITHUB_FEED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubFeedParams;
    type Answer = shapes::GithubFeedResult;
    type Error = GithubFeedError;
}
pub struct GithubComments;
impl Method for GithubComments {
    const NAME: &'static str = names::GITHUB_COMMENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubCommentsParams;
    type Answer = shapes::GithubCommentsResult;
    type Error = GithubCommentsError;
}
pub struct GithubAddComment;
impl Method for GithubAddComment {
    const NAME: &'static str = names::GITHUB_ADD_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubAddCommentParams;
    type Answer = shapes::GithubAddCommentResult;
    type Error = GithubAddCommentError;
}
pub struct GithubReactComment;
impl Method for GithubReactComment {
    const NAME: &'static str = names::GITHUB_REACT_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubReactCommentParams;
    type Answer = shapes::GithubReactCommentResult;
    type Error = GithubReactCommentError;
}
pub struct GithubUnreactComment;
impl Method for GithubUnreactComment {
    const NAME: &'static str = names::GITHUB_UNREACT_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubUnreactCommentParams;
    type Answer = shapes::GithubUnreactCommentResult;
    type Error = GithubUnreactCommentError;
}
pub struct IssueCreate;
impl Method for IssueCreate {
    const NAME: &'static str = names::ISSUE_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["startLead"], Duration::from_millis(363000));
    type Params = shapes::IssueCreateParams;
    type Answer = shapes::IssueCreateResult;
    type Error = IssueCreateError;
}
pub struct IssueList;
impl Method for IssueList {
    const NAME: &'static str = names::ISSUE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueListParams;
    type Answer = shapes::IssueListResult;
    type Error = IssueListError;
}
pub struct IssueRead;
impl Method for IssueRead {
    const NAME: &'static str = names::ISSUE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueReadParams;
    type Answer = shapes::IssueReadResult;
    type Error = IssueReadError;
}
pub struct IssueSlot;
impl Method for IssueSlot {
    const NAME: &'static str = names::ISSUE_SLOT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::IssueSlotParams;
    type Answer = shapes::IssueSlotResult;
    type Error = IssueSlotError;
}
pub struct IssueSlotCall;
impl Method for IssueSlotCall {
    const NAME: &'static str = names::ISSUE_SLOT_CALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::IssueSlotCallParams;
    type Answer = shapes::IssueSlotCallResult;
    type Error = IssueSlotCallError;
}
pub struct IssueSlotClose;
impl Method for IssueSlotClose {
    const NAME: &'static str = names::ISSUE_SLOT_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueSlotCloseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = IssueSlotCloseError;
}
pub struct IssueReadText;
impl Method for IssueReadText {
    const NAME: &'static str = names::ISSUE_READ_TEXT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueReadTextParams;
    type Answer = shapes::IssueReadTextResult;
    type Error = IssueReadTextError;
}
pub struct IssueUpdate;
impl Method for IssueUpdate {
    const NAME: &'static str = names::ISSUE_UPDATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueUpdateParams;
    type Answer = shapes::IssueUpdateResult;
    type Error = IssueUpdateError;
}
pub struct IssueSetStatus;
impl Method for IssueSetStatus {
    const NAME: &'static str = names::ISSUE_SET_STATUS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueSetStatusParams;
    type Answer = shapes::IssueSetStatusResult;
    type Error = IssueSetStatusError;
}
pub struct IssueHandOff;
impl Method for IssueHandOff {
    const NAME: &'static str = names::ISSUE_HAND_OFF;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["startLead"], Duration::from_millis(363000));
    type Params = shapes::IssueHandOffParams;
    type Answer = shapes::IssueHandOffResult;
    type Error = IssueHandOffError;
}
pub struct IssueSetHelper;
impl Method for IssueSetHelper {
    const NAME: &'static str = names::ISSUE_SET_HELPER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueSetHelperParams;
    type Answer = shapes::IssueSetHelperResult;
    type Error = IssueSetHelperError;
}
pub struct IssueComment;
impl Method for IssueComment {
    const NAME: &'static str = names::ISSUE_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueCommentParams;
    type Answer = shapes::IssueCommentResult;
    type Error = IssueCommentError;
}
pub struct IssueLinkExternal;
impl Method for IssueLinkExternal {
    const NAME: &'static str = names::ISSUE_LINK_EXTERNAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueLinkExternalParams;
    type Answer = shapes::IssueLinkExternalResult;
    type Error = IssueLinkExternalError;
}
pub struct IssueReadSource;
impl Method for IssueReadSource {
    const NAME: &'static str = names::ISSUE_READ_SOURCE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueReadSourceParams;
    type Answer = shapes::IssueSourceResult;
    type Error = IssueReadSourceError;
}
pub struct IssueSetSource;
impl Method for IssueSetSource {
    const NAME: &'static str = names::ISSUE_SET_SOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssueSetSourceParams;
    type Answer = shapes::IssueSourceResult;
    type Error = IssueSetSourceError;
}
pub struct IssueSync;
impl Method for IssueSync {
    const NAME: &'static str = names::ISSUE_SYNC;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssueSyncParams;
    type Answer = shapes::IssueSyncResult;
    type Error = IssueSyncError;
}
pub struct IssueReadGithub;
impl Method for IssueReadGithub {
    const NAME: &'static str = names::ISSUE_READ_GITHUB;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::IssueReadGithubParams;
    type Answer = shapes::IssueReadGithubResult;
    type Error = IssueReadGithubError;
}
pub struct IssueFollow;
impl Method for IssueFollow {
    const NAME: &'static str = names::ISSUE_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = IssueFollowError;
}
pub struct IssueChildren;
impl Method for IssueChildren {
    const NAME: &'static str = names::ISSUE_CHILDREN;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssueChildrenParams;
    type Answer = shapes::IssueChildrenResult;
    type Error = IssueChildrenError;
}
pub struct ArtifactCreate;
impl Method for ArtifactCreate {
    const NAME: &'static str = names::ARTIFACT_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactCreateParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactCreateError;
}
pub struct ArtifactRename;
impl Method for ArtifactRename {
    const NAME: &'static str = names::ARTIFACT_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactRenameParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactRenameError;
}
pub struct ArtifactMove;
impl Method for ArtifactMove {
    const NAME: &'static str = names::ARTIFACT_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactMoveParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactMoveError;
}
pub struct ArtifactDelete;
impl Method for ArtifactDelete {
    const NAME: &'static str = names::ARTIFACT_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactDeleteParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactDeleteError;
}
pub struct ArtifactChats;
impl Method for ArtifactChats {
    const NAME: &'static str = names::ARTIFACT_CHATS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactChatsParams;
    type Answer = shapes::ArtifactChatsResult;
    type Error = ArtifactChatsError;
}
pub struct ArtifactLink;
impl Method for ArtifactLink {
    const NAME: &'static str = names::ARTIFACT_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactLinkParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactLinkError;
}
pub struct ArtifactUnlink;
impl Method for ArtifactUnlink {
    const NAME: &'static str = names::ARTIFACT_UNLINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactLinkParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactUnlinkError;
}
pub struct ArtifactFollow;
impl Method for ArtifactFollow {
    const NAME: &'static str = names::ARTIFACT_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ArtifactFollowError;
}
pub struct FolderList;
impl Method for FolderList {
    const NAME: &'static str = names::FOLDER_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderListParams;
    type Answer = shapes::FolderListResult;
    type Error = FolderListError;
}
pub struct FolderCreate;
impl Method for FolderCreate {
    const NAME: &'static str = names::FOLDER_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderCreateParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FolderCreateError;
}
pub struct FolderRename;
impl Method for FolderRename {
    const NAME: &'static str = names::FOLDER_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderRenameParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FolderRenameError;
}
pub struct FolderMove;
impl Method for FolderMove {
    const NAME: &'static str = names::FOLDER_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderMoveParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FolderMoveError;
}
pub struct FolderDelete;
impl Method for FolderDelete {
    const NAME: &'static str = names::FOLDER_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FolderDeleteParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = FolderDeleteError;
}
