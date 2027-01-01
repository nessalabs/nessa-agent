#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const ISSUE_PROVIDERS_CLOSE_ISSUE: &str = "issueProviders.closeIssue";
    pub const ISSUE_PROVIDERS_CHECK: &str = "issueProviders.check";
    pub const ARTIFACTS_READ: &str = "artifacts.read";
    pub const ARTIFACTS_GET: &str = "artifacts.get";
    pub const ARTIFACTS_LIST_VERSIONS: &str = "artifacts.listVersions";
    pub const ARTIFACTS_LIST: &str = "artifacts.list";
    pub const ARTIFACTS_MARK_OPENED: &str = "artifacts.markOpened";
    pub const ARTIFACTS_ADD_VERSION: &str = "artifacts.addVersion";
    pub const ARTIFACTS_CREATE: &str = "artifacts.create";
    pub const RECORDS_LIST: &str = "records.list";
    pub const RECORDS_FOLLOW: &str = "records.follow";
    pub const RECORDS_GET: &str = "records.get";
    pub const RECORDS_SET: &str = "records.set";
    pub const RECORDS_DELETE: &str = "records.delete";
    pub const ARTIFACTS_LIST_COMMENTS: &str = "artifacts.listComments";
    pub const ARTIFACTS_LIST_REPLIES: &str = "artifacts.listReplies";
    pub const ARTIFACTS_ADD_COMMENT: &str = "artifacts.addComment";
    pub const ARTIFACTS_ADD_REPLY: &str = "artifacts.addReply";
    pub const ARTIFACTS_RESOLVE_COMMENT: &str = "artifacts.resolveComment";
    pub const MCP_APPS_CALL_TOOL: &str = "mcpApps.callTool";
    pub const MCP_APPS_GET_RESOURCE: &str = "mcpApps.getResource";
    pub const MCP_APPS_RELEASE: &str = "mcpApps.release";
    pub const MCP_APPS_SEND_MESSAGE: &str = "mcpApps.sendMessage";
    pub const MCP_APPS_SET_MODEL_CONTEXT: &str = "mcpApps.setModelContext";
    pub const MCP_SERVERS_LIST: &str = "mcpServers.list";
    pub const MCP_SERVERS_SAVE: &str = "mcpServers.save";
    pub const MCP_SERVERS_DELETE: &str = "mcpServers.delete";
    pub const MCP_SERVERS_CHECK: &str = "mcpServers.check";
    pub const MCP_SERVERS_AUTHORIZE: &str = "mcpServers.authorize";
    pub const MCP_SERVERS_REVOKE: &str = "mcpServers.revoke";
    pub const PLUGINS_LIST_TRUSTED: &str = "plugins.listTrusted";
    pub const PLUGINS_REVOKE_TRUST: &str = "plugins.revokeTrust";
    pub const PLUGINS_CREATE_STARTER: &str = "plugins.createStarter";
    pub const PLUGINS_REVIEW: &str = "plugins.review";
    pub const PLUGINS_INSTALL: &str = "plugins.install";
    pub const PLUGINS_UPDATE: &str = "plugins.update";
    pub const PLUGINS_LIST: &str = "plugins.list";
    pub const PLUGINS_GET_PACKAGE: &str = "plugins.getPackage";
    pub const PLUGINS_LIST_CATALOG: &str = "plugins.listCatalog";
    pub const PLUGINS_GET_CATALOG_PACKAGE: &str = "plugins.getCatalogPackage";
    pub const PLUGINS_UNINSTALL: &str = "plugins.uninstall";
    pub const PLUGINS_SET_VERSION_APPROVED: &str = "plugins.setVersionApproved";
    pub const PLUGINS_SET_SOURCE_BLOCKED: &str = "plugins.setSourceBlocked";
    pub const PLUGINS_SET_PINNED: &str = "plugins.setPinned";
    pub const PLUGINS_GET_PERMISSIONS: &str = "plugins.getPermissions";
    pub const PLUGINS_SET_PERMISSION: &str = "plugins.setPermission";
    pub const PLUGINS_ISSUE_CREDENTIAL: &str = "plugins.issueCredential";
    pub const PLUGINS_REVOKE_CREDENTIALS: &str = "plugins.revokeCredentials";
    pub const PLUGINS_STOP_SESSIONS: &str = "plugins.stopSessions";
    pub const PLUGINS_BEGIN_TRANSFER: &str = "plugins.beginTransfer";
    pub const PLUGINS_WRITE_TRANSFER: &str = "plugins.writeTransfer";
    pub const PLUGINS_READ_TRANSFER: &str = "plugins.readTransfer";
    pub const GITHUB_SET_LIVE_EVENTS: &str = "github.setLiveEvents";
    pub const GITHUB_GET_STATUS: &str = "github.getStatus";
    pub const GITHUB_CONNECT: &str = "github.connect";
    pub const GITHUB_CANCEL_CONNECT: &str = "github.cancelConnect";
    pub const GITHUB_DISCONNECT: &str = "github.disconnect";
    pub const GITHUB_LIST_REPOSITORIES: &str = "github.listRepositories";
    pub const GITHUB_GET_FEED: &str = "github.getFeed";
    pub const GITHUB_LIST_ISSUES: &str = "github.listIssues";
    pub const GITHUB_GET_DESCRIPTION: &str = "github.getDescription";
    pub const GITHUB_FIND_PULL: &str = "github.findPull";
    pub const GITHUB_GET_PULL: &str = "github.getPull";
    pub const GITHUB_LIST_PULL_FILES: &str = "github.listPullFiles";
    pub const GITHUB_MERGE_PULL: &str = "github.mergePull";
    pub const GITHUB_CREATE_ISSUE: &str = "github.createIssue";
    pub const GITHUB_LIST_COMMENTS: &str = "github.listComments";
    pub const GITHUB_ADD_COMMENT: &str = "github.addComment";
    pub const GITHUB_ADD_REACTION: &str = "github.addReaction";
    pub const GITHUB_REMOVE_REACTION: &str = "github.removeReaction";
    pub const ISSUES_CREATE: &str = "issues.create";
    pub const ISSUES_LIST: &str = "issues.list";
    pub const ISSUES_GET: &str = "issues.get";
    pub const ISSUES_OPEN_SLOT: &str = "issues.openSlot";
    pub const ISSUES_CALL_SLOT: &str = "issues.callSlot";
    pub const ISSUES_CLOSE_SLOT: &str = "issues.closeSlot";
    pub const ISSUES_GET_TEXT: &str = "issues.getText";
    pub const ISSUES_UPDATE: &str = "issues.update";
    pub const ISSUES_SET_STATUS: &str = "issues.setStatus";
    pub const ISSUES_SET_LEAD: &str = "issues.setLead";
    pub const ISSUES_SET_HELPER: &str = "issues.setHelper";
    pub const ISSUES_ADD_COMMENT: &str = "issues.addComment";
    pub const ISSUES_SET_EXTERNAL_LINK: &str = "issues.setExternalLink";
    pub const ISSUES_GET_SOURCE: &str = "issues.getSource";
    pub const ISSUES_SET_SOURCE: &str = "issues.setSource";
    pub const ISSUES_SYNC_SOURCE: &str = "issues.syncSource";
    pub const ISSUES_GET_GITHUB: &str = "issues.getGithub";
    pub const ISSUES_FOLLOW: &str = "issues.follow";
    pub const ISSUES_LIST_CHILDREN: &str = "issues.listChildren";
    pub const ARTIFACTS_CREATE_BLANK: &str = "artifacts.createBlank";
    pub const ARTIFACTS_RENAME: &str = "artifacts.rename";
    pub const ARTIFACTS_MOVE: &str = "artifacts.move";
    pub const ARTIFACTS_DELETE: &str = "artifacts.delete";
    pub const ARTIFACTS_LIST_SESSIONS: &str = "artifacts.listSessions";
    pub const ARTIFACTS_LINK_SESSION: &str = "artifacts.linkSession";
    pub const ARTIFACTS_UNLINK_SESSION: &str = "artifacts.unlinkSession";
    pub const ARTIFACTS_FOLLOW: &str = "artifacts.follow";
    pub const KEPT_PAGES_ADD: &str = "keptPages.add";
    pub const KEPT_PAGES_REMOVE: &str = "keptPages.remove";
    pub const KEPT_PAGES_FOLLOW: &str = "keptPages.follow";
    pub const FOLDERS_LIST: &str = "folders.list";
    pub const FOLDERS_CREATE: &str = "folders.create";
    pub const FOLDERS_RENAME: &str = "folders.rename";
    pub const FOLDERS_MOVE: &str = "folders.move";
    pub const FOLDERS_DELETE: &str = "folders.delete";
    pub const WORKFLOWS_LIST: &str = "workflows.list";
    pub const WORKFLOWS_FOLLOW_LIST: &str = "workflows.followList";
    pub const WORKFLOWS_GET: &str = "workflows.get";
    pub const WORKFLOWS_SAVE: &str = "workflows.save";
    pub const WORKFLOWS_DELETE: &str = "workflows.delete";
    pub const WORKFLOWS_RUN_SCRIPT: &str = "workflows.runScript";
    pub const WORKFLOW_RUNS_LIST: &str = "workflowRuns.list";
    pub const WORKFLOW_RUNS_FOLLOW_LIST: &str = "workflowRuns.followList";
    pub const WORKFLOW_RUNS_GET: &str = "workflowRuns.get";
    pub const WORKFLOW_RUNS_FOLLOW_VIEW: &str = "workflowRuns.followView";
    pub const WORKFLOW_RUNS_GET_STEP: &str = "workflowRuns.getStep";
    pub const WORKFLOW_RUNS_START: &str = "workflowRuns.start";
    pub const WORKFLOW_RUNS_ANSWER: &str = "workflowRuns.answer";
    pub const WORKFLOW_RUNS_STOP: &str = "workflowRuns.stop";
    pub const WORKFLOW_RUNS_RETRY: &str = "workflowRuns.retry";
    pub const DEFINITIONS_LIST: &str = "definitions.list";
    pub const DEFINITIONS_GET: &str = "definitions.get";
    pub const DEFINITIONS_READ_FILE: &str = "definitions.readFile";
    pub const DEFINITIONS_LIST_VERSIONS: &str = "definitions.listVersions";
    pub const DEFINITIONS_LIST_NUMBERS: &str = "definitions.listNumbers";
    pub const DEFINITIONS_LIST_TURNS: &str = "definitions.listTurns";
    pub const DEFINITIONS_CONVERT: &str = "definitions.convert";
    pub const DEFINITIONS_SAVE: &str = "definitions.save";
    pub const DEFINITIONS_SET_IN_USE: &str = "definitions.setInUse";
    pub const DEFINITIONS_SET_ARCHIVED: &str = "definitions.setArchived";
    pub const DEFINITIONS_SET_LOOK: &str = "definitions.setLook";
    pub const DEFINITIONS_LIST_FOUND: &str = "definitions.listFound";
    pub const DEFINITIONS_ADD_FOUND: &str = "definitions.addFound";
    pub const ALL: &[&str] = &[
        ISSUE_PROVIDERS_CLOSE_ISSUE,
        ISSUE_PROVIDERS_CHECK,
        ARTIFACTS_READ,
        ARTIFACTS_GET,
        ARTIFACTS_LIST_VERSIONS,
        ARTIFACTS_LIST,
        ARTIFACTS_MARK_OPENED,
        ARTIFACTS_ADD_VERSION,
        ARTIFACTS_CREATE,
        RECORDS_LIST,
        RECORDS_FOLLOW,
        RECORDS_GET,
        RECORDS_SET,
        RECORDS_DELETE,
        ARTIFACTS_LIST_COMMENTS,
        ARTIFACTS_LIST_REPLIES,
        ARTIFACTS_ADD_COMMENT,
        ARTIFACTS_ADD_REPLY,
        ARTIFACTS_RESOLVE_COMMENT,
        MCP_APPS_CALL_TOOL,
        MCP_APPS_GET_RESOURCE,
        MCP_APPS_RELEASE,
        MCP_APPS_SEND_MESSAGE,
        MCP_APPS_SET_MODEL_CONTEXT,
        MCP_SERVERS_LIST,
        MCP_SERVERS_SAVE,
        MCP_SERVERS_DELETE,
        MCP_SERVERS_CHECK,
        MCP_SERVERS_AUTHORIZE,
        MCP_SERVERS_REVOKE,
        PLUGINS_LIST_TRUSTED,
        PLUGINS_REVOKE_TRUST,
        PLUGINS_CREATE_STARTER,
        PLUGINS_REVIEW,
        PLUGINS_INSTALL,
        PLUGINS_UPDATE,
        PLUGINS_LIST,
        PLUGINS_GET_PACKAGE,
        PLUGINS_LIST_CATALOG,
        PLUGINS_GET_CATALOG_PACKAGE,
        PLUGINS_UNINSTALL,
        PLUGINS_SET_VERSION_APPROVED,
        PLUGINS_SET_SOURCE_BLOCKED,
        PLUGINS_SET_PINNED,
        PLUGINS_GET_PERMISSIONS,
        PLUGINS_SET_PERMISSION,
        PLUGINS_ISSUE_CREDENTIAL,
        PLUGINS_REVOKE_CREDENTIALS,
        PLUGINS_STOP_SESSIONS,
        PLUGINS_BEGIN_TRANSFER,
        PLUGINS_WRITE_TRANSFER,
        PLUGINS_READ_TRANSFER,
        GITHUB_SET_LIVE_EVENTS,
        GITHUB_GET_STATUS,
        GITHUB_CONNECT,
        GITHUB_CANCEL_CONNECT,
        GITHUB_DISCONNECT,
        GITHUB_LIST_REPOSITORIES,
        GITHUB_GET_FEED,
        GITHUB_LIST_ISSUES,
        GITHUB_GET_DESCRIPTION,
        GITHUB_FIND_PULL,
        GITHUB_GET_PULL,
        GITHUB_LIST_PULL_FILES,
        GITHUB_MERGE_PULL,
        GITHUB_CREATE_ISSUE,
        GITHUB_LIST_COMMENTS,
        GITHUB_ADD_COMMENT,
        GITHUB_ADD_REACTION,
        GITHUB_REMOVE_REACTION,
        ISSUES_CREATE,
        ISSUES_LIST,
        ISSUES_GET,
        ISSUES_OPEN_SLOT,
        ISSUES_CALL_SLOT,
        ISSUES_CLOSE_SLOT,
        ISSUES_GET_TEXT,
        ISSUES_UPDATE,
        ISSUES_SET_STATUS,
        ISSUES_SET_LEAD,
        ISSUES_SET_HELPER,
        ISSUES_ADD_COMMENT,
        ISSUES_SET_EXTERNAL_LINK,
        ISSUES_GET_SOURCE,
        ISSUES_SET_SOURCE,
        ISSUES_SYNC_SOURCE,
        ISSUES_GET_GITHUB,
        ISSUES_FOLLOW,
        ISSUES_LIST_CHILDREN,
        ARTIFACTS_CREATE_BLANK,
        ARTIFACTS_RENAME,
        ARTIFACTS_MOVE,
        ARTIFACTS_DELETE,
        ARTIFACTS_LIST_SESSIONS,
        ARTIFACTS_LINK_SESSION,
        ARTIFACTS_UNLINK_SESSION,
        ARTIFACTS_FOLLOW,
        KEPT_PAGES_ADD,
        KEPT_PAGES_REMOVE,
        KEPT_PAGES_FOLLOW,
        FOLDERS_LIST,
        FOLDERS_CREATE,
        FOLDERS_RENAME,
        FOLDERS_MOVE,
        FOLDERS_DELETE,
        WORKFLOWS_LIST,
        WORKFLOWS_FOLLOW_LIST,
        WORKFLOWS_GET,
        WORKFLOWS_SAVE,
        WORKFLOWS_DELETE,
        WORKFLOWS_RUN_SCRIPT,
        WORKFLOW_RUNS_LIST,
        WORKFLOW_RUNS_FOLLOW_LIST,
        WORKFLOW_RUNS_GET,
        WORKFLOW_RUNS_FOLLOW_VIEW,
        WORKFLOW_RUNS_GET_STEP,
        WORKFLOW_RUNS_START,
        WORKFLOW_RUNS_ANSWER,
        WORKFLOW_RUNS_STOP,
        WORKFLOW_RUNS_RETRY,
        DEFINITIONS_LIST,
        DEFINITIONS_GET,
        DEFINITIONS_READ_FILE,
        DEFINITIONS_LIST_VERSIONS,
        DEFINITIONS_LIST_NUMBERS,
        DEFINITIONS_LIST_TURNS,
        DEFINITIONS_CONVERT,
        DEFINITIONS_SAVE,
        DEFINITIONS_SET_IN_USE,
        DEFINITIONS_SET_ARCHIVED,
        DEFINITIONS_SET_LOOK,
        DEFINITIONS_LIST_FOUND,
        DEFINITIONS_ADD_FOUND,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueProvidersCloseIssueError {}
impl ErrorCode for IssueProvidersCloseIssueError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueProvidersCheckError {
    AuditUnavailable,
}
impl ErrorCode for IssueProvidersCheckError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsReadError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    AttachmentNotFound,
    AttachmentUnavailable,
    ArtifactNotFound,
}
impl ErrorCode for ArtifactsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}
impl ReadBack for ArtifactsReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsGetError {
    ArtifactNotFound,
    SessionNotFound,
}
impl ErrorCode for ArtifactsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsListVersionsError {
    ArtifactNotFound,
    SessionNotFound,
}
impl ErrorCode for ArtifactsListVersionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsListError {}
impl ErrorCode for ArtifactsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsMarkOpenedError {
    ArtifactNotFound,
    SessionNotFound,
}
impl ErrorCode for ArtifactsMarkOpenedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsAddVersionError {
    ArtifactNotFound,
    SessionNotFound,
    CapabilitiesRefused,
    Quota,
    ReplaceRequired,
    NotADocument,
    VersionLimitReached,
    AttachmentNotFound,
}
impl ErrorCode for ArtifactsAddVersionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::Quota => "quota",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::VersionLimitReached => "version_limit_reached",
            Self::AttachmentNotFound => "attachment_not_found",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactsCreateError {
    SessionNotFound,
    SessionDeleted,
    SessionUnreadable,
    SessionSetupChanged,
    SessionLimitReached,
    SessionClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
    AgentUnsupported,
    AgentNotConfigured,
    AgentUnavailable,
    AgentOperationFailed,
    AgentStartupDeadline,
    AgentSignInRequired,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    SandboxUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ProjectNotFound,
    OwnerRequired,
    PluginLimitReached,
    Revoked,
    SubmissionUnresolved,
    ReplaceRequired,
    VersionLimitReached,
    ArtifactLimitReached,
    OutputLimitReached,
}
impl ErrorCode for ArtifactsCreateError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionUnreadable => "session_unreadable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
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
            Self::ProjectNotFound => "project_not_found",
            Self::OwnerRequired => "owner_required",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::Revoked => "revoked",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ReplaceRequired => "replace_required",
            Self::VersionLimitReached => "version_limit_reached",
            Self::ArtifactLimitReached => "artifact_limit_reached",
            Self::OutputLimitReached => "output_limit_reached",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ArtifactsCreateError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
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
            "project_not_found" => Some(Self::ProjectNotFound),
            "owner_required" => Some(Self::OwnerRequired),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "revoked" => Some(Self::Revoked),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "replace_required" => Some(Self::ReplaceRequired),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            "artifact_limit_reached" => Some(Self::ArtifactLimitReached),
            "output_limit_reached" => Some(Self::OutputLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsListError {
    PluginNotInstalled,
}
impl ErrorCode for RecordsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsFollowError {
    FollowLimitReached,
}
impl ErrorCode for RecordsFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsGetError {}
impl ErrorCode for RecordsGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsSetError {
    PluginNotInstalled,
    RecordLimitReached,
}
impl ErrorCode for RecordsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::RecordLimitReached => "record_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsDeleteError {
    PluginNotInstalled,
    AuditUnavailable,
}
impl ErrorCode for RecordsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsListCommentsError {
    ArtifactNotFound,
    SessionNotFound,
}
impl ErrorCode for ArtifactsListCommentsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsListRepliesError {
    ArtifactNotFound,
    SessionNotFound,
    CommentTargetGone,
}
impl ErrorCode for ArtifactsListRepliesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CommentTargetGone => "comment_target_gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsAddCommentError {
    ArtifactNotFound,
    SessionNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    Quota,
    RateLimited,
}
impl ErrorCode for ArtifactsAddCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsAddReplyError {
    ArtifactNotFound,
    SessionNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    Quota,
    RateLimited,
}
impl ErrorCode for ArtifactsAddReplyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::Quota => "quota",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsResolveCommentError {
    ArtifactNotFound,
    SessionNotFound,
    CapabilitiesRefused,
    CommentTargetGone,
    RateLimited,
}
impl ErrorCode for ArtifactsResolveCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::CommentTargetGone => "comment_target_gone",
            Self::RateLimited => "rate_limited",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpAppsCallToolError {
    SessionNotFound,
    SessionDeleted,
    SessionUnreadable,
    SessionSetupChanged,
    SessionLimitReached,
    SessionClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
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
    McpServerUnavailable,
    McpTimedOut,
    McpResultTooLarge,
    McpUnreachable,
    McpUnauthorized,
    McpInsufficientScope,
    McpRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
}
impl ErrorCode for McpAppsCallToolError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionUnreadable => "session_unreadable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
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
            Self::McpServerUnavailable => "mcp_server_unavailable",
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
impl ReadBack for McpAppsCallToolError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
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
            "mcp_server_unavailable" => Some(Self::McpServerUnavailable),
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
pub enum McpAppsGetResourceError {
    SessionNotFound,
    SessionDeleted,
    SessionUnreadable,
    SessionSetupChanged,
    SessionLimitReached,
    SessionClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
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
    McpServerUnavailable,
    McpTimedOut,
    McpResultTooLarge,
    McpUnreachable,
    McpUnauthorized,
    McpInsufficientScope,
    McpRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
}
impl ErrorCode for McpAppsGetResourceError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionUnreadable => "session_unreadable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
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
            Self::McpServerUnavailable => "mcp_server_unavailable",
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
impl ReadBack for McpAppsGetResourceError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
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
            "mcp_server_unavailable" => Some(Self::McpServerUnavailable),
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
pub enum McpAppsReleaseError {
    SessionNotFound,
    SessionDeleted,
    SessionSetupChanged,
}
impl ErrorCode for McpAppsReleaseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionSetupChanged => "session_setup_changed",
        }
    }
}
impl ReadBack for McpAppsReleaseError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpAppsSendMessageError {
    SessionNotFound,
    SessionDeleted,
    SessionUnreadable,
    SessionSetupChanged,
    SessionLimitReached,
    SessionClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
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
    SubmissionUnresolved,
    ApprovalModeNotApplied,
    ModelChangeUncertain,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    ContextNotRestored,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    PluginLimitReached,
    Revoked,
}
impl ErrorCode for McpAppsSendMessageError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionUnreadable => "session_unreadable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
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
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::AgentExited(_) => "agent_exited",
            Self::ContextNotRestored => "context_not_restored",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::PluginLimitReached => "plugin_limit_reached",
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
impl ReadBack for McpAppsSendMessageError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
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
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpAppsSetModelContextError {
    SessionNotFound,
    SessionDeleted,
    SessionUnreadable,
    SessionSetupChanged,
    SessionLimitReached,
    SessionClosed,
    AuditUnavailable,
    ApprovalModeUncertain,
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
impl ErrorCode for McpAppsSetModelContextError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::SessionUnreadable => "session_unreadable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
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
impl ReadBack for McpAppsSetModelContextError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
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
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersListError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersSaveError {
    McpServerInvalid(shapes::McpServersInvalidDetails),
    McpServerReservedName,
    McpServerNotFound,
    McpConfigMoved(shapes::McpServersRevisionConflictDetails),
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServerStopping,
    McpServerAuthorizationHeld(shapes::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServerInvalid(_) => "mcp_server_invalid",
            Self::McpServerReservedName => "mcp_server_reserved_name",
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved(_) => "mcp_config_moved",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServerStopping => "mcp_server_stopping",
            Self::McpServerAuthorizationHeld(_) => "mcp_server_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServerInvalid(details) => Some(json!(details)),
            Self::McpConfigMoved(details) => Some(json!(details)),
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServerAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersDeleteError {
    McpServerReservedName,
    McpServerNotFound,
    McpConfigMoved(shapes::McpServersRevisionConflictDetails),
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServerStopping,
    McpServerAuthorizationHeld(shapes::McpServersAuthorizationHeldDetails),
}
impl ErrorCode for McpServersDeleteError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServerReservedName => "mcp_server_reserved_name",
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved(_) => "mcp_config_moved",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServerStopping => "mcp_server_stopping",
            Self::McpServerAuthorizationHeld(_) => "mcp_server_authorization_held",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpConfigMoved(details) => Some(json!(details)),
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServerAuthorizationHeld(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersCheckError {
    McpServerInvalid(shapes::McpServersInvalidDetails),
    McpServerReservedName,
    McpServerNotFound,
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServerStopping,
    McpServerStartFailed,
    McpServerTimedOut,
    McpServerGone,
    McpServerMalformed,
    McpServerRemoteError(Option<nessa_product_values::shapes::McpRemoteErrorDetails>),
    McpServerUnreachable,
    McpServerUnauthorized,
    McpServerInsufficientScope,
    McpServerConnectionCollision,
}
impl ErrorCode for McpServersCheckError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServerInvalid(_) => "mcp_server_invalid",
            Self::McpServerReservedName => "mcp_server_reserved_name",
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServerStopping => "mcp_server_stopping",
            Self::McpServerStartFailed => "mcp_server_start_failed",
            Self::McpServerTimedOut => "mcp_server_timed_out",
            Self::McpServerGone => "mcp_server_gone",
            Self::McpServerMalformed => "mcp_server_malformed",
            Self::McpServerRemoteError(_) => "mcp_server_remote_error",
            Self::McpServerUnreachable => "mcp_server_unreachable",
            Self::McpServerUnauthorized => "mcp_server_unauthorized",
            Self::McpServerInsufficientScope => "mcp_server_insufficient_scope",
            Self::McpServerConnectionCollision => "mcp_server_connection_collision",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpServerInvalid(details) => Some(json!(details)),
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            Self::McpServerRemoteError(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersAuthorizeError {
    McpServerNotFound,
    McpConfigMoved(shapes::McpServersRevisionConflictDetails),
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
    AuditUnavailable(shapes::McpServersAuditUnavailableDetails),
    McpServerRegistrationUnsupported,
    McpServerDiscoveryFailed,
    McpServerAuthorizationIncomplete,
}
impl ErrorCode for McpServersAuthorizeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved(_) => "mcp_config_moved",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
            Self::AuditUnavailable(_) => "audit_unavailable",
            Self::McpServerRegistrationUnsupported => "mcp_server_registration_unsupported",
            Self::McpServerDiscoveryFailed => "mcp_server_discovery_failed",
            Self::McpServerAuthorizationIncomplete => "mcp_server_authorization_incomplete",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpConfigMoved(details) => Some(json!(details)),
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            Self::AuditUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServersRevokeError {
    McpServerNotFound,
    McpConfigMoved(shapes::McpServersRevisionConflictDetails),
    McpConfigInvalid,
    McpConfigTooLarge(Option<shapes::McpServersConfigTooLargeDetails>),
    McpConfigUnavailable(shapes::McpServersStorageUnavailableDetails),
}
impl ErrorCode for McpServersRevokeError {
    fn code(&self) -> &'static str {
        match self {
            Self::McpServerNotFound => "mcp_server_not_found",
            Self::McpConfigMoved(_) => "mcp_config_moved",
            Self::McpConfigInvalid => "mcp_config_invalid",
            Self::McpConfigTooLarge(_) => "mcp_config_too_large",
            Self::McpConfigUnavailable(_) => "mcp_config_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::McpConfigMoved(details) => Some(json!(details)),
            Self::McpConfigTooLarge(details) => details.as_ref().map(|details| json!(details)),
            Self::McpConfigUnavailable(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsListTrustedError {}
impl ErrorCode for PluginsListTrustedError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsRevokeTrustError {}
impl ErrorCode for PluginsRevokeTrustError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsCreateStarterError {
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferNotFound,
    PluginTransferLimitReached,
}
impl ErrorCode for PluginsCreateStarterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsReviewError {
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferNotFound,
}
impl ErrorCode for PluginsReviewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsInstallError {
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferNotFound,
    PluginReviewStale,
    PluginBlocked,
    PluginExists,
    PluginLimitReached,
    PluginNotInstalled,
    AuditUnavailable,
}
impl ErrorCode for PluginsInstallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginBlocked => "plugin_blocked",
            Self::PluginExists => "plugin_exists",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsUpdateError {
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferNotFound,
    PluginReviewStale,
    PluginBlocked,
    PluginLimitReached,
    PluginNotInstalled,
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsUpdateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginBlocked => "plugin_blocked",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsListError {}
impl ErrorCode for PluginsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsGetPackageError {
    PluginNotInstalled,
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferLimitReached,
}
impl ErrorCode for PluginsGetPackageError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsListCatalogError {}
impl ErrorCode for PluginsListCatalogError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsGetCatalogPackageError {
    PluginNotInstalled,
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferLimitReached,
}
impl ErrorCode for PluginsGetCatalogPackageError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsUninstallError {
    PluginNotInstalled,
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsUninstallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsSetVersionApprovedError {
    PluginPackageInvalid,
    PluginPackageTooLarge,
    PluginTransferNotFound,
    PluginReviewStale,
    PluginSourceMissing,
    PluginRuleLimitReached,
    AuditUnavailable,
}
impl ErrorCode for PluginsSetVersionApprovedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginPackageInvalid => "plugin_package_invalid",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginSourceMissing => "plugin_source_missing",
            Self::PluginRuleLimitReached => "plugin_rule_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsSetSourceBlockedError {
    PluginRuleLimitReached,
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsSetSourceBlockedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginRuleLimitReached => "plugin_rule_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsSetPinnedError {
    PluginNotInstalled,
    AuditUnavailable,
}
impl ErrorCode for PluginsSetPinnedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsGetPermissionsError {
    PluginNotInstalled,
}
impl ErrorCode for PluginsGetPermissionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsSetPermissionError {
    PluginNotInstalled,
    PluginPermissionNotRequested,
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsSetPermissionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::PluginPermissionNotRequested => "plugin_permission_not_requested",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsIssueCredentialError {
    PluginNotInstalled,
    PluginBlocked,
    PluginReviewStale,
    PluginRequestsNothing,
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsIssueCredentialError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::PluginBlocked => "plugin_blocked",
            Self::PluginReviewStale => "plugin_review_stale",
            Self::PluginRequestsNothing => "plugin_requests_nothing",
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsRevokeCredentialsError {
    AuditUnavailable,
    PluginCredentialConflict,
}
impl ErrorCode for PluginsRevokeCredentialsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::AuditUnavailable => "audit_unavailable",
            Self::PluginCredentialConflict => "plugin_credential_conflict",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsStopSessionsError {
    PluginNotInstalled,
    AuditUnavailable,
}
impl ErrorCode for PluginsStopSessionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginNotInstalled => "plugin_not_installed",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsBeginTransferError {
    PluginTransferLimitReached,
    PluginPackageTooLarge,
}
impl ErrorCode for PluginsBeginTransferError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginTransferLimitReached => "plugin_transfer_limit_reached",
            Self::PluginPackageTooLarge => "plugin_package_too_large",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsWriteTransferError {
    PluginTransferNotFound,
    PluginTransferMismatch,
}
impl ErrorCode for PluginsWriteTransferError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
            Self::PluginTransferMismatch => "plugin_transfer_mismatch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsReadTransferError {
    PluginTransferNotFound,
}
impl ErrorCode for PluginsReadTransferError {
    fn code(&self) -> &'static str {
        match *self {
            Self::PluginTransferNotFound => "plugin_transfer_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubSetLiveEventsError {
    VaultLocked,
    GithubLiveUnavailable,
    GithubLiveLimitReached,
}
impl ErrorCode for GithubSetLiveEventsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
            Self::GithubLiveLimitReached => "github_live_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubGetStatusError {
    VaultLocked,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubConnectError {
    VaultLocked,
    GithubUnreachable,
    GithubRejected,
    AuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubRejected => "github_rejected",
            Self::AuditUnavailable => "audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCancelConnectError {
    VaultLocked,
    AuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubCancelConnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubDisconnectError {
    VaultLocked,
    AuditUnavailable,
    GithubLiveUnavailable,
}
impl ErrorCode for GithubDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
            Self::GithubLiveUnavailable => "github_live_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubListRepositoriesError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubListRepositoriesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubGetFeedError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubGetFeedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubListIssuesError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubListIssuesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubGetDescriptionError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubGetDescriptionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubFindPullError {
    VaultLocked,
    GithubNotConnected,
    GithubNotFound,
    GithubRejected,
    GithubUnreachable,
}
impl ErrorCode for GithubFindPullError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubRejected => "github_rejected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubGetPullError {
    VaultLocked,
    GithubNotConnected,
    GithubNotFound,
    GithubRejected,
    GithubUnreachable,
}
impl ErrorCode for GithubGetPullError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubRejected => "github_rejected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubListPullFilesError {
    VaultLocked,
    GithubNotConnected,
    GithubNotFound,
    GithubRejected,
    GithubUnreachable,
}
impl ErrorCode for GithubListPullFilesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubRejected => "github_rejected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubMergePullError {
    VaultLocked,
    GithubNotConnected,
    GithubNotFound,
    GithubRejected,
    GithubUnreachable,
    GithubHeadMoved,
    GithubNotMergeable,
    AuditUnavailable,
}
impl ErrorCode for GithubMergePullError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubRejected => "github_rejected",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubHeadMoved => "github_head_moved",
            Self::GithubNotMergeable => "github_not_mergeable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubCreateIssueError {
    VaultLocked,
    GithubNotConnected,
    GithubNotFound,
    GithubRejected,
    GithubUnreachable,
    AuditUnavailable,
}
impl ErrorCode for GithubCreateIssueError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubNotFound => "github_not_found",
            Self::GithubRejected => "github_rejected",
            Self::GithubUnreachable => "github_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubListCommentsError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubListCommentsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAddCommentError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubAddCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubAddReactionError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubAddReactionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GithubRemoveReactionError {
    VaultLocked,
    GithubNotConnected,
    GithubUnreachable,
}
impl ErrorCode for GithubRemoveReactionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::GithubNotConnected => "github_not_connected",
            Self::GithubUnreachable => "github_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesCreateError {
    IssueNotFound,
    IssueParentTooDeep,
    IssueParentOtherProject,
    ProjectIssuesExternal,
    IssueLinkLimitReached,
    SessionNotFound,
    SessionNotStarted,
}
impl ErrorCode for IssuesCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::ProjectIssuesExternal => "project_issues_external",
            Self::IssueLinkLimitReached => "issue_link_limit_reached",
            Self::SessionNotFound => "session_not_found",
            Self::SessionNotStarted => "session_not_started",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesListError {}
impl ErrorCode for IssuesListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesGetError {
    IssueNotFound,
}
impl ErrorCode for IssuesGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesOpenSlotError {
    IssueNotFound,
    IssueSlotClosed,
    IssueSlotLimitReached,
    IssueSourceUnreachable,
}
impl ErrorCode for IssuesOpenSlotError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSlotLimitReached => "issue_slot_limit_reached",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesCallSlotError {
    IssueNotFound,
    IssueSlotClosed,
    IssueSourceUnreachable,
}
impl ErrorCode for IssuesCallSlotError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueSlotClosed => "issue_slot_closed",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesCloseSlotError {}
impl ErrorCode for IssuesCloseSlotError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesGetTextError {
    IssueNotFound,
}
impl ErrorCode for IssuesGetTextError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesUpdateError {
    IssueNotFound,
    IssueUnchanged,
    IssueMirrorField,
    IssueOwnParent,
    IssueParentCycle,
    IssueParentTooDeep,
    IssueParentOtherProject,
    ProjectIssuesExternal,
}
impl ErrorCode for IssuesUpdateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueUnchanged => "issue_unchanged",
            Self::IssueMirrorField => "issue_mirror_field",
            Self::IssueOwnParent => "issue_own_parent",
            Self::IssueParentCycle => "issue_parent_cycle",
            Self::IssueParentTooDeep => "issue_parent_too_deep",
            Self::IssueParentOtherProject => "issue_parent_other_project",
            Self::ProjectIssuesExternal => "project_issues_external",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSetStatusError {
    IssueNotFound,
    IssueStatusMove,
}
impl ErrorCode for IssuesSetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueStatusMove => "issue_status_move",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSetLeadError {
    IssueNotFound,
    IssueClosed,
    AlreadyLinked,
    NotLinked,
    SessionNotFound,
    SessionNotStarted,
}
impl ErrorCode for IssuesSetLeadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueClosed => "issue_closed",
            Self::AlreadyLinked => "already_linked",
            Self::NotLinked => "not_linked",
            Self::SessionNotFound => "session_not_found",
            Self::SessionNotStarted => "session_not_started",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSetHelperError {
    IssueNotFound,
    IssueClosed,
    AlreadyLinked,
    NotLinked,
    IssueHelperLimitReached,
    SessionNotFound,
}
impl ErrorCode for IssuesSetHelperError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueClosed => "issue_closed",
            Self::AlreadyLinked => "already_linked",
            Self::NotLinked => "not_linked",
            Self::IssueHelperLimitReached => "issue_helper_limit_reached",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesAddCommentError {
    IssueNotFound,
}
impl ErrorCode for IssuesAddCommentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSetExternalLinkError {
    IssueNotFound,
    AlreadyLinked,
    NotLinked,
    IssueLinkLimitReached,
    IssueMirrorField,
}
impl ErrorCode for IssuesSetExternalLinkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::AlreadyLinked => "already_linked",
            Self::NotLinked => "not_linked",
            Self::IssueLinkLimitReached => "issue_link_limit_reached",
            Self::IssueMirrorField => "issue_mirror_field",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesGetSourceError {}
impl ErrorCode for IssuesGetSourceError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSetSourceError {
    IssueSourceNotConnected,
    IssueSourceNotFound,
    IssueSourceUnauthorized,
    IssueSourceUnreachable,
}
impl ErrorCode for IssuesSetSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceNotFound => "issue_source_not_found",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesSyncSourceError {
    ProjectIssuesNotExternal,
    IssueSourcePending,
}
impl ErrorCode for IssuesSyncSourceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectIssuesNotExternal => "project_issues_not_external",
            Self::IssueSourcePending => "issue_source_pending",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesGetGithubError {
    IssueNotFound,
    IssueSourceNotConnected,
    IssueSourceUnauthorized,
    IssueSourceUnreachable,
    IssueSourceRateLimited,
}
impl ErrorCode for IssuesGetGithubError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
            Self::IssueSourceNotConnected => "issue_source_not_connected",
            Self::IssueSourceUnauthorized => "issue_source_unauthorized",
            Self::IssueSourceUnreachable => "issue_source_unreachable",
            Self::IssueSourceRateLimited => "issue_source_rate_limited",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesFollowError {
    FollowLimitReached,
    IssueNotPermitted,
}
impl ErrorCode for IssuesFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::IssueNotPermitted => "issue_not_permitted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuesListChildrenError {
    IssueNotFound,
}
impl ErrorCode for IssuesListChildrenError {
    fn code(&self) -> &'static str {
        match *self {
            Self::IssueNotFound => "issue_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsCreateBlankError {
    ArtifactNotFound,
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    ArtifactStorageFull,
}
impl ErrorCode for ArtifactsCreateBlankError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::ArtifactStorageFull => "artifact_storage_full",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsRenameError {
    ArtifactNotFound,
    TypeChanged,
}
impl ErrorCode for ArtifactsRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::TypeChanged => "type_changed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsMoveError {
    ArtifactNotFound,
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
}
impl ErrorCode for ArtifactsMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsDeleteError {
    ArtifactNotFound,
}
impl ErrorCode for ArtifactsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsListSessionsError {
    ArtifactNotFound,
}
impl ErrorCode for ArtifactsListSessionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsLinkSessionError {
    ArtifactNotFound,
    SessionNotFound,
    LinkLimitReached,
}
impl ErrorCode for ArtifactsLinkSessionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
            Self::LinkLimitReached => "link_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsUnlinkSessionError {
    ArtifactNotFound,
    SessionNotFound,
}
impl ErrorCode for ArtifactsUnlinkSessionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SessionNotFound => "session_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactsFollowError {
    FollowLimitReached,
    ArtifactNotFound,
}
impl ErrorCode for ArtifactsFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptPagesAddError {
    ArtifactNotFound,
    KeptPageLimitReached,
}
impl ErrorCode for KeptPagesAddError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::KeptPageLimitReached => "kept_page_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptPagesRemoveError {}
impl ErrorCode for KeptPagesRemoveError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptPagesFollowError {
    FollowLimitReached,
}
impl ErrorCode for KeptPagesFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldersListError {}
impl ErrorCode for FoldersListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldersCreateError {
    FolderNotFound,
    ProjectNotFound,
    DifferentOwner,
    LibraryLimitReached,
}
impl ErrorCode for FoldersCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldersRenameError {
    FolderNotFound,
}
impl ErrorCode for FoldersRenameError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldersMoveError {
    FolderNotFound,
    ProjectNotFound,
    FolderCycle,
    DifferentOwner,
    LibraryLimitReached,
}
impl ErrorCode for FoldersMoveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::FolderCycle => "folder_cycle",
            Self::DifferentOwner => "different_owner",
            Self::LibraryLimitReached => "library_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldersDeleteError {
    FolderNotFound,
}
impl ErrorCode for FoldersDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FolderNotFound => "folder_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowsListError {}
impl ErrorCode for WorkflowsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowsFollowListError {
    FollowLimitReached,
}
impl ErrorCode for WorkflowsFollowListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowsGetError {
    WorkflowNotFound,
    WorkflowRunNotFound,
}
impl ErrorCode for WorkflowsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowRunNotFound => "workflow_run_not_found",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowsSaveError {
    WorkflowInvalid(shapes::WorkflowInvalidDetails),
    WorkflowLimitReached,
    WorkflowSessionRefused,
}
impl ErrorCode for WorkflowsSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::WorkflowInvalid(_) => "workflow_invalid",
            Self::WorkflowLimitReached => "workflow_limit_reached",
            Self::WorkflowSessionRefused => "workflow_session_refused",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::WorkflowInvalid(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowsDeleteError {
    WorkflowNotFound,
    WorkflowRunning,
}
impl ErrorCode for WorkflowsDeleteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowRunning => "workflow_running",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowsRunScriptError {}
impl ErrorCode for WorkflowsRunScriptError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsListError {
    WorkflowNotFound,
}
impl ErrorCode for WorkflowRunsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowNotFound => "workflow_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsFollowListError {
    FollowLimitReached,
    WorkflowNotFound,
}
impl ErrorCode for WorkflowRunsFollowListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::WorkflowNotFound => "workflow_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsGetError {
    WorkflowRunNotFound,
}
impl ErrorCode for WorkflowRunsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowRunNotFound => "workflow_run_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsFollowViewError {
    FollowLimitReached,
    WorkflowRunNotFound,
}
impl ErrorCode for WorkflowRunsFollowViewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::WorkflowRunNotFound => "workflow_run_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsGetStepError {
    WorkflowRunNotFound,
}
impl ErrorCode for WorkflowRunsGetStepError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowRunNotFound => "workflow_run_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsStartError {
    WorkflowNotFound,
    WorkflowUnfinished,
    WorkflowRunLimitReached,
    WorkflowSessionRefused,
}
impl ErrorCode for WorkflowRunsStartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowNotFound => "workflow_not_found",
            Self::WorkflowUnfinished => "workflow_unfinished",
            Self::WorkflowRunLimitReached => "workflow_run_limit_reached",
            Self::WorkflowSessionRefused => "workflow_session_refused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsAnswerError {
    WorkflowRunNotFound,
    WorkflowNotAsked,
    WorkflowAnswered,
}
impl ErrorCode for WorkflowRunsAnswerError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::WorkflowNotAsked => "workflow_not_asked",
            Self::WorkflowAnswered => "workflow_answered",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsStopError {
    WorkflowRunNotFound,
    WorkflowRunEnded,
}
impl ErrorCode for WorkflowRunsStopError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::WorkflowRunEnded => "workflow_run_ended",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowRunsRetryError {
    WorkflowRunNotFound,
    WorkflowRunNotFailed,
    WorkflowRunLimitReached,
}
impl ErrorCode for WorkflowRunsRetryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WorkflowRunNotFound => "workflow_run_not_found",
            Self::WorkflowRunNotFailed => "workflow_run_not_failed",
            Self::WorkflowRunLimitReached => "workflow_run_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsListError {}
impl ErrorCode for DefinitionsListError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsGetError {
    DefinitionNotFound,
    DefinitionVersionNotFound,
}
impl ErrorCode for DefinitionsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionVersionNotFound => "definition_version_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsReadFileError {
    DefinitionNotFound,
    DefinitionVersionNotFound,
    DefinitionFileNotFound,
}
impl ErrorCode for DefinitionsReadFileError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionVersionNotFound => "definition_version_not_found",
            Self::DefinitionFileNotFound => "definition_file_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsListVersionsError {
    DefinitionNotFound,
}
impl ErrorCode for DefinitionsListVersionsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsListNumbersError {
    DefinitionNotFound,
}
impl ErrorCode for DefinitionsListNumbersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsListTurnsError {
    DefinitionNotFound,
}
impl ErrorCode for DefinitionsListTurnsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionsConvertError {
    DefinitionInvalid(shapes::DefinitionInvalidDetails),
}
impl ErrorCode for DefinitionsConvertError {
    fn code(&self) -> &'static str {
        match self {
            Self::DefinitionInvalid(_) => "definition_invalid",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::DefinitionInvalid(details) => Some(json!(details)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionsSaveError {
    DefinitionNotFound,
    DefinitionVersionNotFound,
    DefinitionSkillNotFound,
    DefinitionInvalid(shapes::DefinitionInvalidDetails),
    DefinitionChanged,
    DefinitionArchived,
    DefinitionsFull,
    DefinitionVersionsFull,
}
impl ErrorCode for DefinitionsSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionVersionNotFound => "definition_version_not_found",
            Self::DefinitionSkillNotFound => "definition_skill_not_found",
            Self::DefinitionInvalid(_) => "definition_invalid",
            Self::DefinitionChanged => "definition_changed",
            Self::DefinitionArchived => "definition_archived",
            Self::DefinitionsFull => "definitions_full",
            Self::DefinitionVersionsFull => "definition_versions_full",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::DefinitionInvalid(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsSetInUseError {
    DefinitionNotFound,
    DefinitionVersionNotFound,
    DefinitionChanged,
    DefinitionArchived,
}
impl ErrorCode for DefinitionsSetInUseError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionVersionNotFound => "definition_version_not_found",
            Self::DefinitionChanged => "definition_changed",
            Self::DefinitionArchived => "definition_archived",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsSetArchivedError {
    DefinitionNotFound,
}
impl ErrorCode for DefinitionsSetArchivedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsSetLookError {
    DefinitionNotFound,
    DefinitionArchived,
}
impl ErrorCode for DefinitionsSetLookError {
    fn code(&self) -> &'static str {
        match *self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionArchived => "definition_archived",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefinitionsListFoundError {}
impl ErrorCode for DefinitionsListFoundError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionsAddFoundError {
    DefinitionNotFound,
    DefinitionSkillNotFound,
    DefinitionInvalid(shapes::DefinitionInvalidDetails),
    DefinitionChanged,
    DefinitionArchived,
    DefinitionsFull,
    DefinitionVersionsFull,
}
impl ErrorCode for DefinitionsAddFoundError {
    fn code(&self) -> &'static str {
        match self {
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionSkillNotFound => "definition_skill_not_found",
            Self::DefinitionInvalid(_) => "definition_invalid",
            Self::DefinitionChanged => "definition_changed",
            Self::DefinitionArchived => "definition_archived",
            Self::DefinitionsFull => "definitions_full",
            Self::DefinitionVersionsFull => "definition_versions_full",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::DefinitionInvalid(details) => Some(json!(details)),
            _ => None,
        }
    }
}
pub struct IssueProvidersCloseIssue;
impl Method for IssueProvidersCloseIssue {
    const NAME: &'static str = names::ISSUE_PROVIDERS_CLOSE_ISSUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssueProvidersCloseIssueParams;
    type Answer = shapes::IssueProvidersCloseIssueResult;
    type Error = IssueProvidersCloseIssueError;
}
pub struct IssueProvidersCheck;
impl Method for IssueProvidersCheck {
    const NAME: &'static str = names::ISSUE_PROVIDERS_CHECK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssueProvidersCheckParams;
    type Answer = shapes::IssueProvidersCheckResult;
    type Error = IssueProvidersCheckError;
}
pub struct ArtifactsRead;
impl Method for ArtifactsRead {
    const NAME: &'static str = names::ARTIFACTS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsReadParams;
    type Answer = shapes::ArtifactsReadResult;
    type Error = ArtifactsReadError;
}
pub struct ArtifactsGet;
impl Method for ArtifactsGet {
    const NAME: &'static str = names::ARTIFACTS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsGetParams;
    type Answer = shapes::ArtifactsGetResult;
    type Error = ArtifactsGetError;
}
pub struct ArtifactsListVersions;
impl Method for ArtifactsListVersions {
    const NAME: &'static str = names::ARTIFACTS_LIST_VERSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsListVersionsParams;
    type Answer = shapes::ArtifactsListVersionsResult;
    type Error = ArtifactsListVersionsError;
}
pub struct ArtifactsList;
impl Method for ArtifactsList {
    const NAME: &'static str = names::ARTIFACTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsListParams;
    type Answer = shapes::ArtifactsListResult;
    type Error = ArtifactsListError;
}
pub struct ArtifactsMarkOpened;
impl Method for ArtifactsMarkOpened {
    const NAME: &'static str = names::ARTIFACTS_MARK_OPENED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsMarkOpenedParams;
    type Answer = shapes::ArtifactsMarkOpenedResult;
    type Error = ArtifactsMarkOpenedError;
}
pub struct ArtifactsAddVersion;
impl Method for ArtifactsAddVersion {
    const NAME: &'static str = names::ARTIFACTS_ADD_VERSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsAddVersionParams;
    type Answer = shapes::ArtifactsAddVersionResult;
    type Error = ArtifactsAddVersionError;
}
pub struct ArtifactsCreate;
impl Method for ArtifactsCreate {
    const NAME: &'static str = names::ARTIFACTS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ArtifactsCreateParams;
    type Answer = shapes::ArtifactsCreateResult;
    type Error = ArtifactsCreateError;
}
pub struct RecordsList;
impl Method for RecordsList {
    const NAME: &'static str = names::RECORDS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RecordsListParams;
    type Answer = shapes::RecordsListResult;
    type Error = RecordsListError;
}
pub struct RecordsFollow;
impl Method for RecordsFollow {
    const NAME: &'static str = names::RECORDS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RecordsFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = RecordsFollowError;
}
pub struct RecordsGet;
impl Method for RecordsGet {
    const NAME: &'static str = names::RECORDS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RecordsGetParams;
    type Answer = shapes::RecordsGetResult;
    type Error = RecordsGetError;
}
pub struct RecordsSet;
impl Method for RecordsSet {
    const NAME: &'static str = names::RECORDS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RecordsSetParams;
    type Answer = shapes::RecordsSetResult;
    type Error = RecordsSetError;
}
pub struct RecordsDelete;
impl Method for RecordsDelete {
    const NAME: &'static str = names::RECORDS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("records.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RecordsDeleteParams;
    type Answer = shapes::RecordsDeleteResult;
    type Error = RecordsDeleteError;
}
pub struct ArtifactsListComments;
impl Method for ArtifactsListComments {
    const NAME: &'static str = names::ARTIFACTS_LIST_COMMENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsListCommentsParams;
    type Answer = nessa_product_values::shapes::ArtifactsListCommentsResult;
    type Error = ArtifactsListCommentsError;
}
pub struct ArtifactsListReplies;
impl Method for ArtifactsListReplies {
    const NAME: &'static str = names::ARTIFACTS_LIST_REPLIES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsListRepliesParams;
    type Answer = shapes::ArtifactsListRepliesResult;
    type Error = ArtifactsListRepliesError;
}
pub struct ArtifactsAddComment;
impl Method for ArtifactsAddComment {
    const NAME: &'static str = names::ARTIFACTS_ADD_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsAddCommentParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactsAddCommentError;
}
pub struct ArtifactsAddReply;
impl Method for ArtifactsAddReply {
    const NAME: &'static str = names::ARTIFACTS_ADD_REPLY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsAddReplyParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactsAddReplyError;
}
pub struct ArtifactsResolveComment;
impl Method for ArtifactsResolveComment {
    const NAME: &'static str = names::ARTIFACTS_RESOLVE_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsResolveCommentParams;
    type Answer = shapes::ArtifactCommentResult;
    type Error = ArtifactsResolveCommentError;
}
pub struct McpAppsCallTool;
impl Method for McpAppsCallTool {
    const NAME: &'static str = names::MCP_APPS_CALL_TOOL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpAppsCallToolParams;
    type Answer = shapes::McpAppsCallToolResult;
    type Error = McpAppsCallToolError;
}
pub struct McpAppsGetResource;
impl Method for McpAppsGetResource {
    const NAME: &'static str = names::MCP_APPS_GET_RESOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpAppsGetResourceParams;
    type Answer = shapes::McpAppsGetResourceResult;
    type Error = McpAppsGetResourceError;
}
pub struct McpAppsRelease;
impl Method for McpAppsRelease {
    const NAME: &'static str = names::MCP_APPS_RELEASE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::McpAppsReleaseParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = McpAppsReleaseError;
}
pub struct McpAppsSendMessage;
impl Method for McpAppsSendMessage {
    const NAME: &'static str = names::MCP_APPS_SEND_MESSAGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpAppsSendMessageParams;
    type Answer = shapes::McpAppsSendMessageResult;
    type Error = McpAppsSendMessageError;
}
pub struct McpAppsSetModelContext;
impl Method for McpAppsSetModelContext {
    const NAME: &'static str = names::MCP_APPS_SET_MODEL_CONTEXT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::AppCalls;
    const GRANT: Option<&'static str> = Some("plugins.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(370000));
    type Params = shapes::McpAppsSetModelContextParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = McpAppsSetModelContextError;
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
pub struct McpServersDelete;
impl Method for McpServersDelete {
    const NAME: &'static str = names::MCP_SERVERS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(70000));
    type Params = shapes::McpServersDeleteParams;
    type Answer = shapes::McpServersWriteResult;
    type Error = McpServersDeleteError;
}
pub struct McpServersCheck;
impl Method for McpServersCheck {
    const NAME: &'static str = names::MCP_SERVERS_CHECK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::McpServersCheckParams;
    type Answer = shapes::McpServersCheckResult;
    type Error = McpServersCheckError;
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
pub struct PluginsListTrusted;
impl Method for PluginsListTrusted {
    const NAME: &'static str = names::PLUGINS_LIST_TRUSTED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PluginsListTrustedResult;
    type Error = PluginsListTrustedError;
}
pub struct PluginsRevokeTrust;
impl Method for PluginsRevokeTrust {
    const NAME: &'static str = names::PLUGINS_REVOKE_TRUST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsRevokeTrustParams;
    type Answer = shapes::PluginsRevokeTrustResult;
    type Error = PluginsRevokeTrustError;
}
pub struct PluginsCreateStarter;
impl Method for PluginsCreateStarter {
    const NAME: &'static str = names::PLUGINS_CREATE_STARTER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsCreateStarterParams;
    type Answer = shapes::PluginPackageResult;
    type Error = PluginsCreateStarterError;
}
pub struct PluginsReview;
impl Method for PluginsReview {
    const NAME: &'static str = names::PLUGINS_REVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsReviewParams;
    type Answer = shapes::PluginReview;
    type Error = PluginsReviewError;
}
pub struct PluginsInstall;
impl Method for PluginsInstall {
    const NAME: &'static str = names::PLUGINS_INSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsInstallParams;
    type Answer = shapes::PluginsInstallResult;
    type Error = PluginsInstallError;
}
pub struct PluginsUpdate;
impl Method for PluginsUpdate {
    const NAME: &'static str = names::PLUGINS_UPDATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsUpdateParams;
    type Answer = shapes::PluginsUpdateResult;
    type Error = PluginsUpdateError;
}
pub struct PluginsList;
impl Method for PluginsList {
    const NAME: &'static str = names::PLUGINS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PluginsListResult;
    type Error = PluginsListError;
}
pub struct PluginsGetPackage;
impl Method for PluginsGetPackage {
    const NAME: &'static str = names::PLUGINS_GET_PACKAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsGetPackageParams;
    type Answer = shapes::PluginPackageResult;
    type Error = PluginsGetPackageError;
}
pub struct PluginsListCatalog;
impl Method for PluginsListCatalog {
    const NAME: &'static str = names::PLUGINS_LIST_CATALOG;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::PluginsListCatalogResult;
    type Error = PluginsListCatalogError;
}
pub struct PluginsGetCatalogPackage;
impl Method for PluginsGetCatalogPackage {
    const NAME: &'static str = names::PLUGINS_GET_CATALOG_PACKAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsGetCatalogPackageParams;
    type Answer = shapes::PluginPackageResult;
    type Error = PluginsGetCatalogPackageError;
}
pub struct PluginsUninstall;
impl Method for PluginsUninstall {
    const NAME: &'static str = names::PLUGINS_UNINSTALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsUninstallParams;
    type Answer = shapes::PluginsUninstallResult;
    type Error = PluginsUninstallError;
}
pub struct PluginsSetVersionApproved;
impl Method for PluginsSetVersionApproved {
    const NAME: &'static str = names::PLUGINS_SET_VERSION_APPROVED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsSetVersionApprovedParams;
    type Answer = shapes::PluginsSetVersionApprovedResult;
    type Error = PluginsSetVersionApprovedError;
}
pub struct PluginsSetSourceBlocked;
impl Method for PluginsSetSourceBlocked {
    const NAME: &'static str = names::PLUGINS_SET_SOURCE_BLOCKED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsSetSourceBlockedParams;
    type Answer = shapes::PluginsSetSourceBlockedResult;
    type Error = PluginsSetSourceBlockedError;
}
pub struct PluginsSetPinned;
impl Method for PluginsSetPinned {
    const NAME: &'static str = names::PLUGINS_SET_PINNED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsSetPinnedParams;
    type Answer = shapes::PluginsSetPinnedResult;
    type Error = PluginsSetPinnedError;
}
pub struct PluginsGetPermissions;
impl Method for PluginsGetPermissions {
    const NAME: &'static str = names::PLUGINS_GET_PERMISSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsGetPermissionsParams;
    type Answer = shapes::PluginsGetPermissionsResult;
    type Error = PluginsGetPermissionsError;
}
pub struct PluginsSetPermission;
impl Method for PluginsSetPermission {
    const NAME: &'static str = names::PLUGINS_SET_PERMISSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsSetPermissionParams;
    type Answer = shapes::PluginsSetPermissionResult;
    type Error = PluginsSetPermissionError;
}
pub struct PluginsIssueCredential;
impl Method for PluginsIssueCredential {
    const NAME: &'static str = names::PLUGINS_ISSUE_CREDENTIAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsIssueCredentialParams;
    type Answer = shapes::PluginsIssueCredentialResult;
    type Error = PluginsIssueCredentialError;
}
pub struct PluginsRevokeCredentials;
impl Method for PluginsRevokeCredentials {
    const NAME: &'static str = names::PLUGINS_REVOKE_CREDENTIALS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsRevokeCredentialsParams;
    type Answer = shapes::PluginsRevokeCredentialsResult;
    type Error = PluginsRevokeCredentialsError;
}
pub struct PluginsStopSessions;
impl Method for PluginsStopSessions {
    const NAME: &'static str = names::PLUGINS_STOP_SESSIONS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::PluginsStopSessionsParams;
    type Answer = shapes::PluginsStopSessionsResult;
    type Error = PluginsStopSessionsError;
}
pub struct PluginsBeginTransfer;
impl Method for PluginsBeginTransfer {
    const NAME: &'static str = names::PLUGINS_BEGIN_TRANSFER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsBeginTransferParams;
    type Answer = shapes::PluginsBeginTransferResult;
    type Error = PluginsBeginTransferError;
}
pub struct PluginsWriteTransfer;
impl Method for PluginsWriteTransfer {
    const NAME: &'static str = names::PLUGINS_WRITE_TRANSFER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsWriteTransferParams;
    type Answer = shapes::PluginsWriteTransferResult;
    type Error = PluginsWriteTransferError;
}
pub struct PluginsReadTransfer;
impl Method for PluginsReadTransfer {
    const NAME: &'static str = names::PLUGINS_READ_TRANSFER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("plugins.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PluginsReadTransferParams;
    type Answer = shapes::PluginsReadTransferResult;
    type Error = PluginsReadTransferError;
}
pub struct GithubSetLiveEvents;
impl Method for GithubSetLiveEvents {
    const NAME: &'static str = names::GITHUB_SET_LIVE_EVENTS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::GithubSetLiveEventsParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubSetLiveEventsError;
}
pub struct GithubGetStatus;
impl Method for GithubGetStatus {
    const NAME: &'static str = names::GITHUB_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubGetStatusError;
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
pub struct GithubCancelConnect;
impl Method for GithubCancelConnect {
    const NAME: &'static str = names::GITHUB_CANCEL_CONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = NoParams;
    type Answer = shapes::GithubConnection;
    type Error = GithubCancelConnectError;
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
pub struct GithubListRepositories;
impl Method for GithubListRepositories {
    const NAME: &'static str = names::GITHUB_LIST_REPOSITORIES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = NoParams;
    type Answer = shapes::GithubListRepositoriesResult;
    type Error = GithubListRepositoriesError;
}
pub struct GithubGetFeed;
impl Method for GithubGetFeed {
    const NAME: &'static str = names::GITHUB_GET_FEED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubGetFeedParams;
    type Answer = shapes::GithubGetFeedResult;
    type Error = GithubGetFeedError;
}
pub struct GithubListIssues;
impl Method for GithubListIssues {
    const NAME: &'static str = names::GITHUB_LIST_ISSUES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubListIssuesParams;
    type Answer = shapes::GithubListIssuesResult;
    type Error = GithubListIssuesError;
}
pub struct GithubGetDescription;
impl Method for GithubGetDescription {
    const NAME: &'static str = names::GITHUB_GET_DESCRIPTION;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubGetDescriptionParams;
    type Answer = shapes::GithubGetDescriptionResult;
    type Error = GithubGetDescriptionError;
}
pub struct GithubFindPull;
impl Method for GithubFindPull {
    const NAME: &'static str = names::GITHUB_FIND_PULL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubFindPullParams;
    type Answer = shapes::GithubFindPullResult;
    type Error = GithubFindPullError;
}
pub struct GithubGetPull;
impl Method for GithubGetPull {
    const NAME: &'static str = names::GITHUB_GET_PULL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubGetPullParams;
    type Answer = shapes::GithubGetPullResult;
    type Error = GithubGetPullError;
}
pub struct GithubListPullFiles;
impl Method for GithubListPullFiles {
    const NAME: &'static str = names::GITHUB_LIST_PULL_FILES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubListPullFilesParams;
    type Answer = shapes::GithubListPullFilesResult;
    type Error = GithubListPullFilesError;
}
pub struct GithubMergePull;
impl Method for GithubMergePull {
    const NAME: &'static str = names::GITHUB_MERGE_PULL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubMergePullParams;
    type Answer = shapes::GithubMergePullResult;
    type Error = GithubMergePullError;
}
pub struct GithubCreateIssue;
impl Method for GithubCreateIssue {
    const NAME: &'static str = names::GITHUB_CREATE_ISSUE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubCreateIssueParams;
    type Answer = shapes::GithubCreateIssueResult;
    type Error = GithubCreateIssueError;
}
pub struct GithubListComments;
impl Method for GithubListComments {
    const NAME: &'static str = names::GITHUB_LIST_COMMENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubListCommentsParams;
    type Answer = shapes::GithubListCommentsResult;
    type Error = GithubListCommentsError;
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
pub struct GithubAddReaction;
impl Method for GithubAddReaction {
    const NAME: &'static str = names::GITHUB_ADD_REACTION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubAddReactionParams;
    type Answer = shapes::GithubAddReactionResult;
    type Error = GithubAddReactionError;
}
pub struct GithubRemoveReaction;
impl Method for GithubRemoveReaction {
    const NAME: &'static str = names::GITHUB_REMOVE_REACTION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::GithubRemoveReactionParams;
    type Answer = shapes::GithubRemoveReactionResult;
    type Error = GithubRemoveReactionError;
}
pub struct IssuesCreate;
impl Method for IssuesCreate {
    const NAME: &'static str = names::ISSUES_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["startLead"], Duration::from_millis(363000));
    type Params = shapes::IssuesCreateParams;
    type Answer = shapes::IssuesCreateResult;
    type Error = IssuesCreateError;
}
pub struct IssuesList;
impl Method for IssuesList {
    const NAME: &'static str = names::ISSUES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesListParams;
    type Answer = shapes::IssuesListResult;
    type Error = IssuesListError;
}
pub struct IssuesGet;
impl Method for IssuesGet {
    const NAME: &'static str = names::ISSUES_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesGetParams;
    type Answer = shapes::IssuesGetResult;
    type Error = IssuesGetError;
}
pub struct IssuesOpenSlot;
impl Method for IssuesOpenSlot {
    const NAME: &'static str = names::ISSUES_OPEN_SLOT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::IssuesOpenSlotParams;
    type Answer = shapes::IssuesOpenSlotResult;
    type Error = IssuesOpenSlotError;
}
pub struct IssuesCallSlot;
impl Method for IssuesCallSlot {
    const NAME: &'static str = names::ISSUES_CALL_SLOT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(150000));
    type Params = shapes::IssuesCallSlotParams;
    type Answer = shapes::IssuesCallSlotResult;
    type Error = IssuesCallSlotError;
}
pub struct IssuesCloseSlot;
impl Method for IssuesCloseSlot {
    const NAME: &'static str = names::ISSUES_CLOSE_SLOT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesCloseSlotParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = IssuesCloseSlotError;
}
pub struct IssuesGetText;
impl Method for IssuesGetText {
    const NAME: &'static str = names::ISSUES_GET_TEXT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesGetTextParams;
    type Answer = shapes::IssuesGetTextResult;
    type Error = IssuesGetTextError;
}
pub struct IssuesUpdate;
impl Method for IssuesUpdate {
    const NAME: &'static str = names::ISSUES_UPDATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesUpdateParams;
    type Answer = shapes::IssuesUpdateResult;
    type Error = IssuesUpdateError;
}
pub struct IssuesSetStatus;
impl Method for IssuesSetStatus {
    const NAME: &'static str = names::ISSUES_SET_STATUS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesSetStatusParams;
    type Answer = shapes::IssuesSetStatusResult;
    type Error = IssuesSetStatusError;
}
pub struct IssuesSetLead;
impl Method for IssuesSetLead {
    const NAME: &'static str = names::ISSUES_SET_LEAD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["startLead"], Duration::from_millis(363000));
    type Params = shapes::IssuesSetLeadParams;
    type Answer = shapes::IssuesSetLeadResult;
    type Error = IssuesSetLeadError;
}
pub struct IssuesSetHelper;
impl Method for IssuesSetHelper {
    const NAME: &'static str = names::ISSUES_SET_HELPER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesSetHelperParams;
    type Answer = shapes::IssuesSetHelperResult;
    type Error = IssuesSetHelperError;
}
pub struct IssuesAddComment;
impl Method for IssuesAddComment {
    const NAME: &'static str = names::ISSUES_ADD_COMMENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesAddCommentParams;
    type Answer = shapes::IssuesAddCommentResult;
    type Error = IssuesAddCommentError;
}
pub struct IssuesSetExternalLink;
impl Method for IssuesSetExternalLink {
    const NAME: &'static str = names::ISSUES_SET_EXTERNAL_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesSetExternalLinkParams;
    type Answer = shapes::IssuesSetExternalLinkResult;
    type Error = IssuesSetExternalLinkError;
}
pub struct IssuesGetSource;
impl Method for IssuesGetSource {
    const NAME: &'static str = names::ISSUES_GET_SOURCE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesGetSourceParams;
    type Answer = shapes::IssueSourceResult;
    type Error = IssuesGetSourceError;
}
pub struct IssuesSetSource;
impl Method for IssuesSetSource {
    const NAME: &'static str = names::ISSUES_SET_SOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssuesSetSourceParams;
    type Answer = shapes::IssueSourceResult;
    type Error = IssuesSetSourceError;
}
pub struct IssuesSyncSource;
impl Method for IssuesSyncSource {
    const NAME: &'static str = names::ISSUES_SYNC_SOURCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::IssuesSyncSourceParams;
    type Answer = shapes::IssuesSyncSourceResult;
    type Error = IssuesSyncSourceError;
}
pub struct IssuesGetGithub;
impl Method for IssuesGetGithub {
    const NAME: &'static str = names::ISSUES_GET_GITHUB;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::IssuesGetGithubParams;
    type Answer = shapes::IssuesGetGithubResult;
    type Error = IssuesGetGithubError;
}
pub struct IssuesFollow;
impl Method for IssuesFollow {
    const NAME: &'static str = names::ISSUES_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = IssuesFollowError;
}
pub struct IssuesListChildren;
impl Method for IssuesListChildren {
    const NAME: &'static str = names::ISSUES_LIST_CHILDREN;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("issues.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::IssuesListChildrenParams;
    type Answer = shapes::IssuesListChildrenResult;
    type Error = IssuesListChildrenError;
}
pub struct ArtifactsCreateBlank;
impl Method for ArtifactsCreateBlank {
    const NAME: &'static str = names::ARTIFACTS_CREATE_BLANK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsCreateBlankParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactsCreateBlankError;
}
pub struct ArtifactsRename;
impl Method for ArtifactsRename {
    const NAME: &'static str = names::ARTIFACTS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsRenameParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactsRenameError;
}
pub struct ArtifactsMove;
impl Method for ArtifactsMove {
    const NAME: &'static str = names::ARTIFACTS_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsMoveParams;
    type Answer = shapes::ArtifactPlacement;
    type Error = ArtifactsMoveError;
}
pub struct ArtifactsDelete;
impl Method for ArtifactsDelete {
    const NAME: &'static str = names::ARTIFACTS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsDeleteParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactsDeleteError;
}
pub struct ArtifactsListSessions;
impl Method for ArtifactsListSessions {
    const NAME: &'static str = names::ARTIFACTS_LIST_SESSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsListSessionsParams;
    type Answer = shapes::ArtifactsListSessionsResult;
    type Error = ArtifactsListSessionsError;
}
pub struct ArtifactsLinkSession;
impl Method for ArtifactsLinkSession {
    const NAME: &'static str = names::ARTIFACTS_LINK_SESSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactLinkParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactsLinkSessionError;
}
pub struct ArtifactsUnlinkSession;
impl Method for ArtifactsUnlinkSession {
    const NAME: &'static str = names::ARTIFACTS_UNLINK_SESSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactLinkParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = ArtifactsUnlinkSessionError;
}
pub struct ArtifactsFollow;
impl Method for ArtifactsFollow {
    const NAME: &'static str = names::ARTIFACTS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ArtifactsFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ArtifactsFollowError;
}
pub struct KeptPagesAdd;
impl Method for KeptPagesAdd {
    const NAME: &'static str = names::KEPT_PAGES_ADD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::KeptPagesAddParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = KeptPagesAddError;
}
pub struct KeptPagesRemove;
impl Method for KeptPagesRemove {
    const NAME: &'static str = names::KEPT_PAGES_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::KeptPagesRemoveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = KeptPagesRemoveError;
}
pub struct KeptPagesFollow;
impl Method for KeptPagesFollow {
    const NAME: &'static str = names::KEPT_PAGES_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::KeptPagesFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = KeptPagesFollowError;
}
pub struct FoldersList;
impl Method for FoldersList {
    const NAME: &'static str = names::FOLDERS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FoldersListParams;
    type Answer = shapes::FoldersListResult;
    type Error = FoldersListError;
}
pub struct FoldersCreate;
impl Method for FoldersCreate {
    const NAME: &'static str = names::FOLDERS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FoldersCreateParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FoldersCreateError;
}
pub struct FoldersRename;
impl Method for FoldersRename {
    const NAME: &'static str = names::FOLDERS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FoldersRenameParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FoldersRenameError;
}
pub struct FoldersMove;
impl Method for FoldersMove {
    const NAME: &'static str = names::FOLDERS_MOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FoldersMoveParams;
    type Answer = shapes::FolderChangeResult;
    type Error = FoldersMoveError;
}
pub struct FoldersDelete;
impl Method for FoldersDelete {
    const NAME: &'static str = names::FOLDERS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::FoldersDeleteParams;
    type Answer = shapes::LibraryChangeResult;
    type Error = FoldersDeleteError;
}
pub struct WorkflowsList;
impl Method for WorkflowsList {
    const NAME: &'static str = names::WORKFLOWS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::WorkflowsListResult;
    type Error = WorkflowsListError;
}
pub struct WorkflowsFollowList;
impl Method for WorkflowsFollowList {
    const NAME: &'static str = names::WORKFLOWS_FOLLOW_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowsFollowListParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowsFollowListError;
}
pub struct WorkflowsGet;
impl Method for WorkflowsGet {
    const NAME: &'static str = names::WORKFLOWS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowsGetParams;
    type Answer = shapes::WorkflowsGetResult;
    type Error = WorkflowsGetError;
}
pub struct WorkflowsSave;
impl Method for WorkflowsSave {
    const NAME: &'static str = names::WORKFLOWS_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowsSaveParams;
    type Answer = shapes::WorkflowsSaveResult;
    type Error = WorkflowsSaveError;
}
pub struct WorkflowsDelete;
impl Method for WorkflowsDelete {
    const NAME: &'static str = names::WORKFLOWS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowsDeleteParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowsDeleteError;
}
pub struct WorkflowsRunScript;
impl Method for WorkflowsRunScript {
    const NAME: &'static str = names::WORKFLOWS_RUN_SCRIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::WorkflowsRunScriptParams;
    type Answer = shapes::WorkflowsRunScriptResult;
    type Error = WorkflowsRunScriptError;
}
pub struct WorkflowRunsList;
impl Method for WorkflowRunsList {
    const NAME: &'static str = names::WORKFLOW_RUNS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsListParams;
    type Answer = shapes::WorkflowRunsListResult;
    type Error = WorkflowRunsListError;
}
pub struct WorkflowRunsFollowList;
impl Method for WorkflowRunsFollowList {
    const NAME: &'static str = names::WORKFLOW_RUNS_FOLLOW_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsFollowListParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowRunsFollowListError;
}
pub struct WorkflowRunsGet;
impl Method for WorkflowRunsGet {
    const NAME: &'static str = names::WORKFLOW_RUNS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunParams;
    type Answer = shapes::WorkflowRun;
    type Error = WorkflowRunsGetError;
}
pub struct WorkflowRunsFollowView;
impl Method for WorkflowRunsFollowView {
    const NAME: &'static str = names::WORKFLOW_RUNS_FOLLOW_VIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsFollowViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowRunsFollowViewError;
}
pub struct WorkflowRunsGetStep;
impl Method for WorkflowRunsGetStep {
    const NAME: &'static str = names::WORKFLOW_RUNS_GET_STEP;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsGetStepParams;
    type Answer = shapes::WorkflowRunsGetStepResult;
    type Error = WorkflowRunsGetStepError;
}
pub struct WorkflowRunsStart;
impl Method for WorkflowRunsStart {
    const NAME: &'static str = names::WORKFLOW_RUNS_START;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsStartParams;
    type Answer = shapes::WorkflowRunSummary;
    type Error = WorkflowRunsStartError;
}
pub struct WorkflowRunsAnswer;
impl Method for WorkflowRunsAnswer {
    const NAME: &'static str = names::WORKFLOW_RUNS_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunsAnswerParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowRunsAnswerError;
}
pub struct WorkflowRunsStop;
impl Method for WorkflowRunsStop {
    const NAME: &'static str = names::WORKFLOW_RUNS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunChangeParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowRunsStopError;
}
pub struct WorkflowRunsRetry;
impl Method for WorkflowRunsRetry {
    const NAME: &'static str = names::WORKFLOW_RUNS_RETRY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("workflows.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WorkflowRunChangeParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = WorkflowRunsRetryError;
}
pub struct DefinitionsList;
impl Method for DefinitionsList {
    const NAME: &'static str = names::DEFINITIONS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsListParams;
    type Answer = shapes::DefinitionsListResult;
    type Error = DefinitionsListError;
}
pub struct DefinitionsGet;
impl Method for DefinitionsGet {
    const NAME: &'static str = names::DEFINITIONS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsGetParams;
    type Answer = shapes::DefinitionsGetResult;
    type Error = DefinitionsGetError;
}
pub struct DefinitionsReadFile;
impl Method for DefinitionsReadFile {
    const NAME: &'static str = names::DEFINITIONS_READ_FILE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsReadFileParams;
    type Answer = shapes::DefinitionsReadFileResult;
    type Error = DefinitionsReadFileError;
}
pub struct DefinitionsListVersions;
impl Method for DefinitionsListVersions {
    const NAME: &'static str = names::DEFINITIONS_LIST_VERSIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsListVersionsParams;
    type Answer = shapes::DefinitionsListVersionsResult;
    type Error = DefinitionsListVersionsError;
}
pub struct DefinitionsListNumbers;
impl Method for DefinitionsListNumbers {
    const NAME: &'static str = names::DEFINITIONS_LIST_NUMBERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsListNumbersParams;
    type Answer = shapes::DefinitionsListNumbersResult;
    type Error = DefinitionsListNumbersError;
}
pub struct DefinitionsListTurns;
impl Method for DefinitionsListTurns {
    const NAME: &'static str = names::DEFINITIONS_LIST_TURNS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsListTurnsParams;
    type Answer = shapes::DefinitionsListTurnsResult;
    type Error = DefinitionsListTurnsError;
}
pub struct DefinitionsConvert;
impl Method for DefinitionsConvert {
    const NAME: &'static str = names::DEFINITIONS_CONVERT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsConvertParams;
    type Answer = shapes::DefinitionsConvertResult;
    type Error = DefinitionsConvertError;
}
pub struct DefinitionsSave;
impl Method for DefinitionsSave {
    const NAME: &'static str = names::DEFINITIONS_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsSaveParams;
    type Answer = shapes::DefinitionChanged;
    type Error = DefinitionsSaveError;
}
pub struct DefinitionsSetInUse;
impl Method for DefinitionsSetInUse {
    const NAME: &'static str = names::DEFINITIONS_SET_IN_USE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsSetInUseParams;
    type Answer = shapes::DefinitionChanged;
    type Error = DefinitionsSetInUseError;
}
pub struct DefinitionsSetArchived;
impl Method for DefinitionsSetArchived {
    const NAME: &'static str = names::DEFINITIONS_SET_ARCHIVED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsSetArchivedParams;
    type Answer = shapes::DefinitionChanged;
    type Error = DefinitionsSetArchivedError;
}
pub struct DefinitionsSetLook;
impl Method for DefinitionsSetLook {
    const NAME: &'static str = names::DEFINITIONS_SET_LOOK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsSetLookParams;
    type Answer = shapes::DefinitionChanged;
    type Error = DefinitionsSetLookError;
}
pub struct DefinitionsListFound;
impl Method for DefinitionsListFound {
    const NAME: &'static str = names::DEFINITIONS_LIST_FOUND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsListFoundParams;
    type Answer = shapes::DefinitionsListFoundResult;
    type Error = DefinitionsListFoundError;
}
pub struct DefinitionsAddFound;
impl Method for DefinitionsAddFound {
    const NAME: &'static str = names::DEFINITIONS_ADD_FOUND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("agents.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DefinitionsAddFoundParams;
    type Answer = shapes::DefinitionChanged;
    type Error = DefinitionsAddFoundError;
}
