#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{
    ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit, UnlistedCode, WithDetails,
};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const SESSIONS_CREATE: &str = "sessions.create";
    pub const SESSIONS_GET: &str = "sessions.get";
    pub const SESSIONS_GET_RECORDS_HEAD: &str = "sessions.getRecordsHead";
    pub const SESSIONS_LIST_RECORDS: &str = "sessions.listRecords";
    pub const SESSIONS_LIST: &str = "sessions.list";
    pub const SESSIONS_LIST_ALL: &str = "sessions.listAll";
    pub const SESSIONS_SEND: &str = "sessions.send";
    pub const SESSIONS_STEER: &str = "sessions.steer";
    pub const TURNS_REMOVE: &str = "turns.remove";
    pub const TURNS_STOP: &str = "turns.stop";
    pub const SESSIONS_GET_RECEIPT: &str = "sessions.getReceipt";
    pub const SESSIONS_ADD_NOTE: &str = "sessions.addNote";
    pub const SESSIONS_GET_NOTE: &str = "sessions.getNote";
    pub const REVIEWS_ANSWER: &str = "reviews.answer";
    pub const REVIEWS_READ: &str = "reviews.read";
    pub const QUESTIONS_READ: &str = "questions.read";
    pub const QUESTIONS_ANSWER: &str = "questions.answer";
    pub const REVIEWS_CANCEL: &str = "reviews.cancel";
    pub const TIMERS_PRESS: &str = "timers.press";
    pub const SESSIONS_CLOSE: &str = "sessions.close";
    pub const SESSIONS_ARCHIVE: &str = "sessions.archive";
    pub const SESSIONS_UNARCHIVE: &str = "sessions.unarchive";
    pub const SESSIONS_SET_COMPANION: &str = "sessions.setCompanion";
    pub const SESSIONS_REMOVE_COMPANION: &str = "sessions.removeCompanion";
    pub const SESSIONS_RENAME: &str = "sessions.rename";
    pub const SESSIONS_LIST_DECISIONS: &str = "sessions.listDecisions";
    pub const DECISIONS_SET_AUTO_PICK: &str = "decisions.setAutoPick";
    pub const DECISIONS_EXPLAIN: &str = "decisions.explain";
    pub const DECISIONS_LIST_SETTLED: &str = "decisions.listSettled";
    pub const DECISIONS_GET_OVERVIEW: &str = "decisions.getOverview";
    pub const DECISIONS_GET_HELPER: &str = "decisions.getHelper";
    pub const DECISIONS_SET_HELPER: &str = "decisions.setHelper";
    pub const DECISIONS_GET_HELPER_QUEUE: &str = "decisions.getHelperQueue";
    pub const DECISIONS_SHOW_ANYWAY: &str = "decisions.showAnyway";
    pub const DECISIONS_DELETE_HELPER_NOTE: &str = "decisions.deleteHelperNote";
    pub const PROJECTS_LIST_RULES: &str = "projects.listRules";
    pub const PROJECTS_CHANGE_RULE: &str = "projects.changeRule";
    pub const SESSIONS_DELETE: &str = "sessions.delete";
    pub const SESSIONS_REORDER_TURNS: &str = "sessions.reorderTurns";
    pub const ATTACHMENTS_BEGIN_UPLOAD: &str = "attachments.beginUpload";
    pub const ATTACHMENTS_WRITE_UPLOAD: &str = "attachments.writeUpload";
    pub const SESSIONS_SET_APPROVAL_MODE: &str = "sessions.setApprovalMode";
    pub const SESSIONS_GET_CATALOG_HEAD: &str = "sessions.getCatalogHead";
    pub const SESSIONS_LIST_CATALOG: &str = "sessions.listCatalog";
    pub const SESSIONS_GET_CATALOG_ENTRY: &str = "sessions.getCatalogEntry";
    pub const SESSIONS_FOLLOW_VIEW: &str = "sessions.followView";
    pub const TURNS_FOLLOW_VIEW: &str = "turns.followView";
    pub const SESSIONS_FOLLOW_LIST: &str = "sessions.followList";
    pub const PERMISSION_RULES_LIST: &str = "permissionRules.list";
    pub const PERMISSION_RULES_REVOKE: &str = "permissionRules.revoke";
    pub const PROJECTS_CREATE: &str = "projects.create";
    pub const PROJECTS_LIST: &str = "projects.list";
    pub const PROJECTS_SET_COORDINATOR: &str = "projects.setCoordinator";
    pub const PROJECTS_SET_OWN_BRANCHES: &str = "projects.setOwnBranches";
    pub const PROJECTS_SET_DEFAULTS: &str = "projects.setDefaults";
    pub const PROJECTS_SET_HOME: &str = "projects.setHome";
    pub const PROJECTS_PACK_FOLDER: &str = "projects.packFolder";
    pub const PROJECTS_READ_FOLDER_PACK: &str = "projects.readFolderPack";
    pub const PROJECTS_GET_ICON: &str = "projects.getIcon";
    pub const PROJECTS_WRITE_FOLDER_PACK: &str = "projects.writeFolderPack";
    pub const REPLY_STYLES_GET: &str = "replyStyles.get";
    pub const REPLY_STYLES_SET: &str = "replyStyles.set";
    pub const STEP_AGENTS_GET: &str = "stepAgents.get";
    pub const STEP_AGENTS_SET: &str = "stepAgents.set";
    pub const SESSIONS_FOLLOW: &str = "sessions.follow";
    pub const SESSIONS_GET_EARLIER: &str = "sessions.getEarlier";
    pub const SESSIONS_GET_IDENTITY: &str = "sessions.getIdentity";
    pub const SESSIONS_GET_TRANSCRIPT: &str = "sessions.getTranscript";
    pub const SESSIONS_SEARCH_TRANSCRIPT: &str = "sessions.searchTranscript";
    pub const ATTACHMENTS_READ: &str = "attachments.read";
    pub const SESSIONS_GET_ACTIVE_TURN: &str = "sessions.getActiveTurn";
    pub const SESSIONS_SET_MODEL: &str = "sessions.setModel";
    pub const SESSIONS_SET_AGENT: &str = "sessions.setAgent";
    pub const SESSIONS_START_FRESH: &str = "sessions.startFresh";
    pub const SESSIONS_GET_SETUP: &str = "sessions.getSetup";
    pub const SESSIONS_ANSWER_SETUP: &str = "sessions.answerSetup";
    pub const SESSIONS_RETRY_SETUP: &str = "sessions.retrySetup";
    pub const SESSIONS_CLOSE_SETUP: &str = "sessions.closeSetup";
    pub const SESSIONS_GET_WORK: &str = "sessions.getWork";
    pub const SESSIONS_ADD_WORK: &str = "sessions.addWork";
    pub const SESSIONS_UNDO_WORK: &str = "sessions.undoWork";
    pub const SESSIONS_FORK: &str = "sessions.fork";
    pub const SESSIONS_GET_WEBHOOK_CURSOR: &str = "sessions.getWebhookCursor";
    pub const SESSIONS_RESET_WEBHOOK_CURSOR: &str = "sessions.resetWebhookCursor";
    pub const SESSIONS_RESET_SANDBOX: &str = "sessions.resetSandbox";
    pub const VOICE_GET_STATUS: &str = "voice.getStatus";
    pub const VOICE_SET_KEY: &str = "voice.setKey";
    pub const VOICE_DELETE_KEY: &str = "voice.deleteKey";
    pub const VOICE_START_CALL: &str = "voice.startCall";
    pub const VOICE_CALL_TOOL: &str = "voice.callTool";
    pub const VOICE_RENEW_CALL: &str = "voice.renewCall";
    pub const VOICE_END_CALL: &str = "voice.endCall";
    pub const CHANGES_LIST: &str = "changes.list";
    pub const CHANGES_READ_FILE: &str = "changes.readFile";
    pub const CHANGES_GET_GUIDE: &str = "changes.getGuide";
    pub const PULL_GUIDES_GET: &str = "pullGuides.get";
    pub const CHANGES_SET_GUIDE: &str = "changes.setGuide";
    pub const PROJECT_FILES_LIST: &str = "projectFiles.list";
    pub const PROJECT_FILES_SEARCH: &str = "projectFiles.search";
    pub const PROJECT_FILES_READ: &str = "projectFiles.read";
    pub const PROJECT_FILES_GET_BRANCH: &str = "projectFiles.getBranch";
    pub const PROJECTS_LIST_BRANCHES: &str = "projects.listBranches";
    pub const SESSIONS_SET_PROFILE: &str = "sessions.setProfile";
    pub const SCORECARD_GET_OVERVIEW: &str = "scorecard.getOverview";
    pub const SCORECARD_LIST_TOOLS: &str = "scorecard.listTools";
    pub const SCORECARD_LIST_MORE_TOOLS: &str = "scorecard.listMoreTools";
    pub const SCORECARD_LIST_RUNS: &str = "scorecard.listRuns";
    pub const SCORECARD_LIST_MORE_RUNS: &str = "scorecard.listMoreRuns";
    pub const SCORECARD_LIST_RULES: &str = "scorecard.listRules";
    pub const SCORECARD_LIST_STEERS: &str = "scorecard.listSteers";
    pub const SCORECARD_LIST_MORE_STEERS: &str = "scorecard.listMoreSteers";
    pub const SCORECARD_SEND_STEERS: &str = "scorecard.sendSteers";
    pub const PROJECTS_MARK_STEERS_EVALUATED: &str = "projects.markSteersEvaluated";
    pub const ALL: &[&str] = &[
        SESSIONS_CREATE,
        SESSIONS_GET,
        SESSIONS_GET_RECORDS_HEAD,
        SESSIONS_LIST_RECORDS,
        SESSIONS_LIST,
        SESSIONS_LIST_ALL,
        SESSIONS_SEND,
        SESSIONS_STEER,
        TURNS_REMOVE,
        TURNS_STOP,
        SESSIONS_GET_RECEIPT,
        SESSIONS_ADD_NOTE,
        SESSIONS_GET_NOTE,
        REVIEWS_ANSWER,
        REVIEWS_READ,
        QUESTIONS_READ,
        QUESTIONS_ANSWER,
        REVIEWS_CANCEL,
        TIMERS_PRESS,
        SESSIONS_CLOSE,
        SESSIONS_ARCHIVE,
        SESSIONS_UNARCHIVE,
        SESSIONS_SET_COMPANION,
        SESSIONS_REMOVE_COMPANION,
        SESSIONS_RENAME,
        SESSIONS_LIST_DECISIONS,
        DECISIONS_SET_AUTO_PICK,
        DECISIONS_EXPLAIN,
        DECISIONS_LIST_SETTLED,
        DECISIONS_GET_OVERVIEW,
        DECISIONS_GET_HELPER,
        DECISIONS_SET_HELPER,
        DECISIONS_GET_HELPER_QUEUE,
        DECISIONS_SHOW_ANYWAY,
        DECISIONS_DELETE_HELPER_NOTE,
        PROJECTS_LIST_RULES,
        PROJECTS_CHANGE_RULE,
        SESSIONS_DELETE,
        SESSIONS_REORDER_TURNS,
        ATTACHMENTS_BEGIN_UPLOAD,
        ATTACHMENTS_WRITE_UPLOAD,
        SESSIONS_SET_APPROVAL_MODE,
        SESSIONS_GET_CATALOG_HEAD,
        SESSIONS_LIST_CATALOG,
        SESSIONS_GET_CATALOG_ENTRY,
        SESSIONS_FOLLOW_VIEW,
        TURNS_FOLLOW_VIEW,
        SESSIONS_FOLLOW_LIST,
        PERMISSION_RULES_LIST,
        PERMISSION_RULES_REVOKE,
        PROJECTS_CREATE,
        PROJECTS_LIST,
        PROJECTS_SET_COORDINATOR,
        PROJECTS_SET_OWN_BRANCHES,
        PROJECTS_SET_DEFAULTS,
        PROJECTS_SET_HOME,
        PROJECTS_PACK_FOLDER,
        PROJECTS_READ_FOLDER_PACK,
        PROJECTS_GET_ICON,
        PROJECTS_WRITE_FOLDER_PACK,
        REPLY_STYLES_GET,
        REPLY_STYLES_SET,
        STEP_AGENTS_GET,
        STEP_AGENTS_SET,
        SESSIONS_FOLLOW,
        SESSIONS_GET_EARLIER,
        SESSIONS_GET_IDENTITY,
        SESSIONS_GET_TRANSCRIPT,
        SESSIONS_SEARCH_TRANSCRIPT,
        ATTACHMENTS_READ,
        SESSIONS_GET_ACTIVE_TURN,
        SESSIONS_SET_MODEL,
        SESSIONS_SET_AGENT,
        SESSIONS_START_FRESH,
        SESSIONS_GET_SETUP,
        SESSIONS_ANSWER_SETUP,
        SESSIONS_RETRY_SETUP,
        SESSIONS_CLOSE_SETUP,
        SESSIONS_GET_WORK,
        SESSIONS_ADD_WORK,
        SESSIONS_UNDO_WORK,
        SESSIONS_FORK,
        SESSIONS_GET_WEBHOOK_CURSOR,
        SESSIONS_RESET_WEBHOOK_CURSOR,
        SESSIONS_RESET_SANDBOX,
        VOICE_GET_STATUS,
        VOICE_SET_KEY,
        VOICE_DELETE_KEY,
        VOICE_START_CALL,
        VOICE_CALL_TOOL,
        VOICE_RENEW_CALL,
        VOICE_END_CALL,
        CHANGES_LIST,
        CHANGES_READ_FILE,
        CHANGES_GET_GUIDE,
        PULL_GUIDES_GET,
        CHANGES_SET_GUIDE,
        PROJECT_FILES_LIST,
        PROJECT_FILES_SEARCH,
        PROJECT_FILES_READ,
        PROJECT_FILES_GET_BRANCH,
        PROJECTS_LIST_BRANCHES,
        SESSIONS_SET_PROFILE,
        SCORECARD_GET_OVERVIEW,
        SCORECARD_LIST_TOOLS,
        SCORECARD_LIST_MORE_TOOLS,
        SCORECARD_LIST_RUNS,
        SCORECARD_LIST_MORE_RUNS,
        SCORECARD_LIST_RULES,
        SCORECARD_LIST_STEERS,
        SCORECARD_LIST_MORE_STEERS,
        SCORECARD_SEND_STEERS,
        PROJECTS_MARK_STEERS_EVALUATED,
    ];
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsCreateError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    ProjectNotFound,
    PluginLimitReached,
    Revoked,
    OwnerRequired,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    DrivePolicyUnenforceable,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
    TurnRunning,
    NotARepository,
    BranchNotFound,
    FolderOnOtherBranch,
    OwnCopyNotMade,
    DefinitionNotFound,
    DefinitionNotUsable,
}
impl ErrorCode for SessionsCreateError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ProjectNotFound => "project_not_found",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::Revoked => "revoked",
            Self::OwnerRequired => "owner_required",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
            Self::NotARepository => "not_a_repository",
            Self::BranchNotFound => "branch_not_found",
            Self::FolderOnOtherBranch => "folder_on_other_branch",
            Self::OwnCopyNotMade => "own_copy_not_made",
            Self::DefinitionNotFound => "definition_not_found",
            Self::DefinitionNotUsable => "definition_not_usable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsCreateError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "project_not_found" => Some(Self::ProjectNotFound),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "revoked" => Some(Self::Revoked),
            "owner_required" => Some(Self::OwnerRequired),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "drive_policy_unenforceable" => Some(Self::DrivePolicyUnenforceable),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "not_a_repository" => Some(Self::NotARepository),
            "branch_not_found" => Some(Self::BranchNotFound),
            "folder_on_other_branch" => Some(Self::FolderOnOtherBranch),
            "own_copy_not_made" => Some(Self::OwnCopyNotMade),
            "definition_not_found" => Some(Self::DefinitionNotFound),
            "definition_not_usable" => Some(Self::DefinitionNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsGetError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    OwnerRequired,
    Revoked,
}
impl ErrorCode for SessionsGetError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::OwnerRequired => "owner_required",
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
impl ReadBack for SessionsGetError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "owner_required" => Some(Self::OwnerRequired),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetRecordsHeadError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    HistoryPruned,
    RecordTooLarge,
    SourcePreparing,
}
impl ErrorCode for SessionsGetRecordsHeadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::ReadTimeout => "read_timeout",
            Self::HistoryPruned => "history_pruned",
            Self::RecordTooLarge => "record_too_large",
            Self::SourcePreparing => "source_preparing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsListRecordsError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    HistoryPruned,
    RecordTooLarge,
    SourcePreparing,
}
impl ErrorCode for SessionsListRecordsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::ReadTimeout => "read_timeout",
            Self::HistoryPruned => "history_pruned",
            Self::RecordTooLarge => "record_too_large",
            Self::SourcePreparing => "source_preparing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsListError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionSetupChanged,
}
impl ErrorCode for SessionsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionSetupChanged => "session_setup_changed",
        }
    }
}
impl ReadBack for SessionsListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsListAllError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionSetupChanged,
}
impl ErrorCode for SessionsListAllError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionSetupChanged => "session_setup_changed",
        }
    }
}
impl ReadBack for SessionsListAllError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsSendError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    SteeringUnconfirmed,
    Revoked,
    RevokedAfterSave,
    UnavailableAfterSave,
    ShareCommentOnly,
    StalePermission,
    AskNotSettled,
    SelectionChanged,
    TurnRunning,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
    ProfileRequired,
    ProfileNotUsable,
    OwnerRequired,
    ModelAccountMissing,
    DrivePolicyUnenforceable,
    PluginLimitReached,
    ImageInputUnsupported,
    AttachmentNotFound,
    AttachmentUnavailable,
    CommentTargetGone,
    NoteLimitReached,
    OutputLimitReached,
}
impl ErrorCode for SessionsSendError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::SteeringUnconfirmed => "steering_unconfirmed",
            Self::Revoked => "revoked",
            Self::RevokedAfterSave => "revoked_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
            Self::AskNotSettled => "ask_not_settled",
            Self::SelectionChanged => "selection_changed",
            Self::TurnRunning => "turn_running",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::OwnerRequired => "owner_required",
            Self::ModelAccountMissing => "model_account_missing",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::CommentTargetGone => "comment_target_gone",
            Self::NoteLimitReached => "note_limit_reached",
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
impl ReadBack for SessionsSendError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "steering_unconfirmed" => Some(Self::SteeringUnconfirmed),
            "revoked" => Some(Self::Revoked),
            "revoked_after_save" => Some(Self::RevokedAfterSave),
            "unavailable_after_save" => Some(Self::UnavailableAfterSave),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "stale_permission" => Some(Self::StalePermission),
            "ask_not_settled" => Some(Self::AskNotSettled),
            "selection_changed" => Some(Self::SelectionChanged),
            "turn_running" => Some(Self::TurnRunning),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "owner_required" => Some(Self::OwnerRequired),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "drive_policy_unenforceable" => Some(Self::DrivePolicyUnenforceable),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "comment_target_gone" => Some(Self::CommentTargetGone),
            "note_limit_reached" => Some(Self::NoteLimitReached),
            "output_limit_reached" => Some(Self::OutputLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsSteerError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    SteeringUnconfirmed,
    Revoked,
    RevokedAfterSave,
    UnavailableAfterSave,
    ShareCommentOnly,
    StalePermission,
    AskNotSettled,
    SelectionChanged,
    TurnRunning,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
    ProfileRequired,
    ProfileNotUsable,
    OwnerRequired,
    ModelAccountMissing,
    DrivePolicyUnenforceable,
    PluginLimitReached,
    ImageInputUnsupported,
    AttachmentNotFound,
    AttachmentUnavailable,
    CommentTargetGone,
    NoteLimitReached,
    OutputLimitReached,
}
impl ErrorCode for SessionsSteerError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::SteeringUnconfirmed => "steering_unconfirmed",
            Self::Revoked => "revoked",
            Self::RevokedAfterSave => "revoked_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
            Self::AskNotSettled => "ask_not_settled",
            Self::SelectionChanged => "selection_changed",
            Self::TurnRunning => "turn_running",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::OwnerRequired => "owner_required",
            Self::ModelAccountMissing => "model_account_missing",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::CommentTargetGone => "comment_target_gone",
            Self::NoteLimitReached => "note_limit_reached",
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
impl ReadBack for SessionsSteerError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "steering_unconfirmed" => Some(Self::SteeringUnconfirmed),
            "revoked" => Some(Self::Revoked),
            "revoked_after_save" => Some(Self::RevokedAfterSave),
            "unavailable_after_save" => Some(Self::UnavailableAfterSave),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "stale_permission" => Some(Self::StalePermission),
            "ask_not_settled" => Some(Self::AskNotSettled),
            "selection_changed" => Some(Self::SelectionChanged),
            "turn_running" => Some(Self::TurnRunning),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "owner_required" => Some(Self::OwnerRequired),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "drive_policy_unenforceable" => Some(Self::DrivePolicyUnenforceable),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "comment_target_gone" => Some(Self::CommentTargetGone),
            "note_limit_reached" => Some(Self::NoteLimitReached),
            "output_limit_reached" => Some(Self::OutputLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnsRemoveError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
}
impl ErrorCode for TurnsRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for TurnsRemoveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnsStopError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    SteeringUnconfirmed,
    TurnRunning,
    Revoked,
    RevokedAfterSave,
    UnavailableAfterSave,
    ShareCommentOnly,
}
impl ErrorCode for TurnsStopError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::SteeringUnconfirmed => "steering_unconfirmed",
            Self::TurnRunning => "turn_running",
            Self::Revoked => "revoked",
            Self::RevokedAfterSave => "revoked_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for TurnsStopError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "steering_unconfirmed" => Some(Self::SteeringUnconfirmed),
            "turn_running" => Some(Self::TurnRunning),
            "revoked" => Some(Self::Revoked),
            "revoked_after_save" => Some(Self::RevokedAfterSave),
            "unavailable_after_save" => Some(Self::UnavailableAfterSave),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetReceiptError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    SubmissionUnresolved,
    ProjectNotFound,
}
impl ErrorCode for SessionsGetReceiptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for SessionsGetReceiptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsAddNoteError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    NoteLimitReached,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for SessionsAddNoteError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::NoteLimitReached => "note_limit_reached",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsAddNoteError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "note_limit_reached" => Some(Self::NoteLimitReached),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetNoteError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for SessionsGetNoteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
}
impl ReadBack for SessionsGetNoteError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewsAnswerError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ReviewsAnswerError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::StalePermission => "stale_permission",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ReviewsAnswerError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "stale_permission" => Some(Self::StalePermission),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewsReadError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    StalePermission,
}
impl ErrorCode for ReviewsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
        }
    }
}
impl ReadBack for ReviewsReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "stale_permission" => Some(Self::StalePermission),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestionsReadError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    StalePermission,
}
impl ErrorCode for QuestionsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
        }
    }
}
impl ReadBack for QuestionsReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "stale_permission" => Some(Self::StalePermission),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionsAnswerError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for QuestionsAnswerError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::StalePermission => "stale_permission",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for QuestionsAnswerError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "stale_permission" => Some(Self::StalePermission),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewsCancelError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ReviewsCancelError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::StalePermission => "stale_permission",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ReviewsCancelError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "stale_permission" => Some(Self::StalePermission),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimersPressError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for TimersPressError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for TimersPressError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsCloseError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    AttachmentCleanupUnavailable,
}
impl ErrorCode for SessionsCloseError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::AttachmentCleanupUnavailable => "attachment_cleanup_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsCloseError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "attachment_cleanup_unavailable" => Some(Self::AttachmentCleanupUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsSetCompanionError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    PluginLimitReached,
}
impl ErrorCode for SessionsSetCompanionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::PluginLimitReached => "plugin_limit_reached",
        }
    }
}
impl ReadBack for SessionsSetCompanionError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsRemoveCompanionError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsRemoveCompanionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsRemoveCompanionError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsReorderTurnsError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
}
impl ErrorCode for SessionsReorderTurnsError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsReorderTurnsError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentsBeginUploadError {
    SessionNotFound,
    SessionDeleted,
    ImageInputUnsupported,
    AttachmentLimitReached,
    AuditUnavailable,
}
impl ErrorCode for AttachmentsBeginUploadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentLimitReached => "attachment_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AttachmentsBeginUploadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_limit_reached" => Some(Self::AttachmentLimitReached),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentsWriteUploadError {
    UploadTicketInvalid,
    UploadFailed,
    ImageInputUnsupported,
    UnsupportedImage,
    ImageTooLarge,
    AuditUnavailable,
}
impl ErrorCode for AttachmentsWriteUploadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::UploadTicketInvalid => "upload_ticket_invalid",
            Self::UploadFailed => "upload_failed",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::UnsupportedImage => "unsupported_image",
            Self::ImageTooLarge => "image_too_large",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AttachmentsWriteUploadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "upload_ticket_invalid" => Some(Self::UploadTicketInvalid),
            "upload_failed" => Some(Self::UploadFailed),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "unsupported_image" => Some(Self::UnsupportedImage),
            "image_too_large" => Some(Self::ImageTooLarge),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsSetApprovalModeError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
}
impl ErrorCode for SessionsSetApprovalModeError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsSetApprovalModeError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetCatalogHeadError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for SessionsGetCatalogHeadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::ReadTimeout => "read_timeout",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsListCatalogError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for SessionsListCatalogError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::ReadTimeout => "read_timeout",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetCatalogEntryError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for SessionsGetCatalogEntryError {
    fn code(&self) -> &'static str {
        match *self {
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::ReadTimeout => "read_timeout",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsFollowViewError {
    FollowLimitReached,
}
impl ErrorCode for SessionsFollowViewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnsFollowViewError {
    FollowLimitReached,
    TurnNotFound,
}
impl ErrorCode for TurnsFollowViewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::TurnNotFound => "turn_not_found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsFollowListError {
    FollowLimitReached,
}
impl ErrorCode for SessionsFollowListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsCreateError {
    OwnerRequired,
    ProjectFolderNotFound,
    ProjectFolderNotADirectory,
    ProjectFolderRefused,
    ProjectResourceNotFound,
    ProjectLimitReached,
    ProjectIssuesSourceNotFound,
    ProjectIssuesSourceNotConnected,
    ProjectIssuesSourceUnauthorized,
    ProjectIssuesSourceUnreachable,
}
impl ErrorCode for ProjectsCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
            Self::ProjectFolderNotFound => "project_folder_not_found",
            Self::ProjectFolderNotADirectory => "project_folder_not_a_directory",
            Self::ProjectFolderRefused => "project_folder_refused",
            Self::ProjectResourceNotFound => "project_resource_not_found",
            Self::ProjectLimitReached => "project_limit_reached",
            Self::ProjectIssuesSourceNotFound => "project_issues_source_not_found",
            Self::ProjectIssuesSourceNotConnected => "project_issues_source_not_connected",
            Self::ProjectIssuesSourceUnauthorized => "project_issues_source_unauthorized",
            Self::ProjectIssuesSourceUnreachable => "project_issues_source_unreachable",
        }
    }
}
impl ReadBack for ProjectsCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            "project_folder_not_found" => Some(Self::ProjectFolderNotFound),
            "project_folder_not_a_directory" => Some(Self::ProjectFolderNotADirectory),
            "project_folder_refused" => Some(Self::ProjectFolderRefused),
            "project_resource_not_found" => Some(Self::ProjectResourceNotFound),
            "project_limit_reached" => Some(Self::ProjectLimitReached),
            "project_issues_source_not_found" => Some(Self::ProjectIssuesSourceNotFound),
            "project_issues_source_not_connected" => Some(Self::ProjectIssuesSourceNotConnected),
            "project_issues_source_unauthorized" => Some(Self::ProjectIssuesSourceUnauthorized),
            "project_issues_source_unreachable" => Some(Self::ProjectIssuesSourceUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsListError {
    OwnerRequired,
}
impl ErrorCode for ProjectsListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
        }
    }
}
impl ReadBack for ProjectsListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsSetCoordinatorError {
    OwnerRequired,
}
impl ErrorCode for ProjectsSetCoordinatorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
        }
    }
}
impl ReadBack for ProjectsSetCoordinatorError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsSetOwnBranchesError {
    OwnerRequired,
}
impl ErrorCode for ProjectsSetOwnBranchesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
        }
    }
}
impl ReadBack for ProjectsSetOwnBranchesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsSetDefaultsError {
    OwnerRequired,
}
impl ErrorCode for ProjectsSetDefaultsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
        }
    }
}
impl ReadBack for ProjectsSetDefaultsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsSetHomeError {
    OwnerRequired,
    BoxNotFound,
}
impl ErrorCode for ProjectsSetHomeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
            Self::BoxNotFound => "box_not_found",
        }
    }
}
impl ReadBack for ProjectsSetHomeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            "box_not_found" => Some(Self::BoxNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsPackFolderError {
    OwnerRequired,
    ProjectFolderTooLarge,
}
impl ErrorCode for ProjectsPackFolderError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
            Self::ProjectFolderTooLarge => "project_folder_too_large",
        }
    }
}
impl ReadBack for ProjectsPackFolderError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            "project_folder_too_large" => Some(Self::ProjectFolderTooLarge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsReadFolderPackError {
    OwnerRequired,
    FolderPackGone,
}
impl ErrorCode for ProjectsReadFolderPackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
            Self::FolderPackGone => "folder_pack_gone",
        }
    }
}
impl ReadBack for ProjectsReadFolderPackError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            "folder_pack_gone" => Some(Self::FolderPackGone),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsGetIconError {
    OwnerRequired,
}
impl ErrorCode for ProjectsGetIconError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
        }
    }
}
impl ReadBack for ProjectsGetIconError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsWriteFolderPackError {
    OwnerRequired,
    ProjectFolderTooLarge,
    FolderPackMismatch,
}
impl ErrorCode for ProjectsWriteFolderPackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::OwnerRequired => "owner_required",
            Self::ProjectFolderTooLarge => "project_folder_too_large",
            Self::FolderPackMismatch => "folder_pack_mismatch",
        }
    }
}
impl ReadBack for ProjectsWriteFolderPackError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "owner_required" => Some(Self::OwnerRequired),
            "project_folder_too_large" => Some(Self::ProjectFolderTooLarge),
            "folder_pack_mismatch" => Some(Self::FolderPackMismatch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAgentsGetError {
    ProjectNotFound,
}
impl ErrorCode for StepAgentsGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for StepAgentsGetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAgentsSetError {
    ProjectNotFound,
}
impl ErrorCode for StepAgentsSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for StepAgentsSetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsFollowError {
    FollowLimitReached,
    EventsUnsupported,
    EventHistoryPruned,
    EventHistoryGap,
    EventTooLarge,
}
impl ErrorCode for SessionsFollowError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
            Self::EventsUnsupported => "events_unsupported",
            Self::EventHistoryPruned => "event_history_pruned",
            Self::EventHistoryGap => "event_history_gap",
            Self::EventTooLarge => "event_too_large",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsGetEarlierError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
}
impl ErrorCode for SessionsGetEarlierError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsGetEarlierError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetIdentityError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentOperationFailed,
}
impl ErrorCode for SessionsGetIdentityError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for SessionsGetIdentityError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetTranscriptError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentOperationFailed,
}
impl ErrorCode for SessionsGetTranscriptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for SessionsGetTranscriptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsSearchTranscriptError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentOperationFailed,
}
impl ErrorCode for SessionsSearchTranscriptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for SessionsSearchTranscriptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentsReadError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionClosed,
    SessionSetupChanged,
    AgentOperationFailed,
    AttachmentNotFound,
    AttachmentUnavailable,
}
impl ErrorCode for AttachmentsReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
        }
    }
}
impl ReadBack for AttachmentsReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsGetActiveTurnError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
}
impl ErrorCode for SessionsGetActiveTurnError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsGetActiveTurnError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsSetModelError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SelectionChanged,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for SessionsSetModelError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SelectionChanged => "selection_changed",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsSetModelError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "selection_changed" => Some(Self::SelectionChanged),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsSetAgentError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for SessionsSetAgentError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
            Self::ProfileNotUsable => "profile_not_usable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsSetAgentError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsStartFreshError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
}
impl ErrorCode for SessionsStartFreshError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsStartFreshError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetSetupError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsGetSetupError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsGetSetupError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsAnswerSetupError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsAnswerSetupError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsAnswerSetupError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsRetrySetupError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsRetrySetupError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsRetrySetupError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsCloseSetupError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsCloseSetupError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsCloseSetupError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetWorkError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for SessionsGetWorkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for SessionsGetWorkError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsAddWorkError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    TurnRunning,
}
impl ErrorCode for SessionsAddWorkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::TurnRunning => "turn_running",
        }
    }
}
impl ReadBack for SessionsAddWorkError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "turn_running" => Some(Self::TurnRunning),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsUndoWorkError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    TurnRunning,
}
impl ErrorCode for SessionsUndoWorkError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::TurnRunning => "turn_running",
        }
    }
}
impl ReadBack for SessionsUndoWorkError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "turn_running" => Some(Self::TurnRunning),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionsForkError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    ProjectNotFound,
    PluginLimitReached,
    Revoked,
    OwnerRequired,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    DrivePolicyUnenforceable,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
    TurnRunning,
}
impl ErrorCode for SessionsForkError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ProjectNotFound => "project_not_found",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::Revoked => "revoked",
            Self::OwnerRequired => "owner_required",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for SessionsForkError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "project_not_found" => Some(Self::ProjectNotFound),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "revoked" => Some(Self::Revoked),
            "owner_required" => Some(Self::OwnerRequired),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "drive_policy_unenforceable" => Some(Self::DrivePolicyUnenforceable),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsGetWebhookCursorError {
    SessionNotFound,
}
impl ErrorCode for SessionsGetWebhookCursorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
        }
    }
}
impl ReadBack for SessionsGetWebhookCursorError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsResetWebhookCursorError {
    SessionNotFound,
}
impl ErrorCode for SessionsResetWebhookCursorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
        }
    }
}
impl ReadBack for SessionsResetWebhookCursorError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsResetSandboxError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    AgentUnsupported,
    SandboxResetDenied,
    EnvironmentNotConfigured,
    TurnRunning,
    SessionSetupChanged,
}
impl ErrorCode for SessionsResetSandboxError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::AgentUnsupported => "agent_unsupported",
            Self::SandboxResetDenied => "sandbox_reset_denied",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::TurnRunning => "turn_running",
            Self::SessionSetupChanged => "session_setup_changed",
        }
    }
}
impl ReadBack for SessionsResetSandboxError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "sandbox_reset_denied" => Some(Self::SandboxResetDenied),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "turn_running" => Some(Self::TurnRunning),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceGetStatusError {
    VaultLocked,
}
impl ErrorCode for VoiceGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSetKeyError {
    VaultLocked,
    AuditUnavailable,
}
impl ErrorCode for VoiceSetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceDeleteKeyError {
    VaultLocked,
    AuditUnavailable,
}
impl ErrorCode for VoiceDeleteKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStartCallError {
    SessionNotFound,
    SessionDeleted,
    VaultLocked,
    VoiceKeyMissing,
    VoiceKeyRejected,
    VoiceUnreachable,
    AuditUnavailable,
}
impl ErrorCode for VoiceStartCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::VaultLocked => "vault_locked",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for VoiceStartCallError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "vault_locked" => Some(Self::VaultLocked),
            "voice_key_missing" => Some(Self::VoiceKeyMissing),
            "voice_key_rejected" => Some(Self::VoiceKeyRejected),
            "voice_unreachable" => Some(Self::VoiceUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceCallToolError {
    VoiceGrantUnknown,
    SessionNotFound,
    SessionDeleted,
    DecisionNotWaiting,
    AuditUnavailable,
}
impl ErrorCode for VoiceCallToolError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for VoiceCallToolError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "voice_grant_unknown" => Some(Self::VoiceGrantUnknown),
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "decision_not_waiting" => Some(Self::DecisionNotWaiting),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRenewCallError {
    VoiceGrantUnknown,
}
impl ErrorCode for VoiceRenewCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceEndCallError {
    VoiceGrantUnknown,
    AuditUnavailable,
}
impl ErrorCode for VoiceEndCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesListError {
    SessionNotFound,
    NotARepository,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "not_a_repository" => Some(Self::NotARepository),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesReadFileError {
    SessionNotFound,
    NotARepository,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesReadFileError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesReadFileError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "not_a_repository" => Some(Self::NotARepository),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesGetGuideError {
    SessionNotFound,
    NotARepository,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesGetGuideError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesGetGuideError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "not_a_repository" => Some(Self::NotARepository),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullGuidesGetError {}
impl ErrorCode for PullGuidesGetError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesSetGuideError {
    SessionNotFound,
    NotARepository,
    ChangesGitUnavailable,
    ChangesGitFailed,
    GuideUnknownPath,
    GuideIncomplete,
    GuidePartsOutOfRange,
    GuideBadRange,
    GuideBadSequence,
    GuideTooLarge,
}
impl ErrorCode for ChangesSetGuideError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
            Self::GuideUnknownPath => "guide_unknown_path",
            Self::GuideIncomplete => "guide_incomplete",
            Self::GuidePartsOutOfRange => "guide_parts_out_of_range",
            Self::GuideBadRange => "guide_bad_range",
            Self::GuideBadSequence => "guide_bad_sequence",
            Self::GuideTooLarge => "guide_too_large",
        }
    }
}
impl ReadBack for ChangesSetGuideError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "not_a_repository" => Some(Self::NotARepository),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            "guide_unknown_path" => Some(Self::GuideUnknownPath),
            "guide_incomplete" => Some(Self::GuideIncomplete),
            "guide_parts_out_of_range" => Some(Self::GuidePartsOutOfRange),
            "guide_bad_range" => Some(Self::GuideBadRange),
            "guide_bad_sequence" => Some(Self::GuideBadSequence),
            "guide_too_large" => Some(Self::GuideTooLarge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFilesListError {
    ProjectNotFound,
    PathNotFound,
    NotAFolder,
}
impl ErrorCode for ProjectFilesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
        }
    }
}
impl ReadBack for ProjectFilesListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            "path_not_found" => Some(Self::PathNotFound),
            "not_a_folder" => Some(Self::NotAFolder),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFilesSearchError {
    ProjectNotFound,
}
impl ErrorCode for ProjectFilesSearchError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for ProjectFilesSearchError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFilesReadError {
    ProjectNotFound,
}
impl ErrorCode for ProjectFilesReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for ProjectFilesReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFilesGetBranchError {
    ProjectNotFound,
}
impl ErrorCode for ProjectFilesGetBranchError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for ProjectFilesGetBranchError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsListBranchesError {
    ProjectNotFound,
    NotARepository,
}
impl ErrorCode for ProjectsListBranchesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
            Self::NotARepository => "not_a_repository",
        }
    }
}
impl ReadBack for ProjectsListBranchesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            "not_a_repository" => Some(Self::NotARepository),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionsSetProfileError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ProfileNotUsable,
    SessionSetupChanged,
    Revoked,
}
impl ErrorCode for SessionsSetProfileError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::Revoked => "revoked",
        }
    }
}
impl ReadBack for SessionsSetProfileError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardGetOverviewError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for ScorecardGetOverviewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for ScorecardGetOverviewError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListToolsError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for ScorecardListToolsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for ScorecardListToolsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListMoreToolsError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    Moved,
}
impl ErrorCode for ScorecardListMoreToolsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::Moved => "moved",
        }
    }
}
impl ReadBack for ScorecardListMoreToolsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "moved" => Some(Self::Moved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListRunsError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for ScorecardListRunsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for ScorecardListRunsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListMoreRunsError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    Moved,
}
impl ErrorCode for ScorecardListMoreRunsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::Moved => "moved",
        }
    }
}
impl ReadBack for ScorecardListMoreRunsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "moved" => Some(Self::Moved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListRulesError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
}
impl ErrorCode for ScorecardListRulesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
        }
    }
}
impl ReadBack for ScorecardListRulesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListSteersError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ProjectNotFound,
}
impl ErrorCode for ScorecardListSteersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for ScorecardListSteersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScorecardListMoreSteersError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ProjectNotFound,
    Moved,
}
impl ErrorCode for ScorecardListMoreSteersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ProjectNotFound => "project_not_found",
            Self::Moved => "moved",
        }
    }
}
impl ReadBack for ScorecardListMoreSteersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "project_not_found" => Some(Self::ProjectNotFound),
            "moved" => Some(Self::Moved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScorecardSendSteersError {
    SessionNotFound,
    SessionDeleted,
    CapabilitiesRefused,
    SessionUnreadable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    SessionLimitReached,
    SessionClosed,
    SessionSetupChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::SessionAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ModelChangeUncertain,
    SubmissionUnresolved,
    ProjectNotFound,
    PluginLimitReached,
    Revoked,
    OwnerRequired,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    DrivePolicyUnenforceable,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
    TurnRunning,
}
impl ErrorCode for ScorecardSendSteersError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionDeleted => "session_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::SessionUnreadable => "session_unreadable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::SessionLimitReached => "session_limit_reached",
            Self::SessionClosed => "session_closed",
            Self::SessionSetupChanged => "session_setup_changed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentNotConfigured => "agent_not_configured",
            Self::AgentUnsupported => "agent_unsupported",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignInRequired => "agent_sign_in_required",
            Self::AgentStartupDeadline => "agent_startup_deadline",
            Self::AgentExited(_) => "agent_exited",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::SandboxUnavailable => "sandbox_unavailable",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::EnvironmentUnavailable => "environment_unavailable",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelNotOfferedByProvider => "model_not_offered_by_provider",
            Self::ApprovalModeUnavailable => "approval_mode_unavailable",
            Self::ApprovalModeUncertain => "approval_mode_uncertain",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ProjectNotFound => "project_not_found",
            Self::PluginLimitReached => "plugin_limit_reached",
            Self::Revoked => "revoked",
            Self::OwnerRequired => "owner_required",
            Self::ProfileRequired => "profile_required",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ModelAccountMissing => "model_account_missing",
            Self::DrivePolicyUnenforceable => "drive_policy_unenforceable",
            Self::ApprovalModeNotApplied => "approval_mode_not_applied",
            Self::ModelChangeNotApplied => "model_change_not_applied",
            Self::TurnRunning => "turn_running",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::AgentExited(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for ScorecardSendSteersError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "session_not_found" => Some(Self::SessionNotFound),
            "session_deleted" => Some(Self::SessionDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "session_unreadable" => Some(Self::SessionUnreadable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "session_limit_reached" => Some(Self::SessionLimitReached),
            "session_closed" => Some(Self::SessionClosed),
            "session_setup_changed" => Some(Self::SessionSetupChanged),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "context_not_restored" => Some(Self::ContextNotRestored),
            "agent_not_configured" => Some(Self::AgentNotConfigured),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_sign_in_required" => Some(Self::AgentSignInRequired),
            "agent_startup_deadline" => Some(Self::AgentStartupDeadline),
            "agent_exited" => Some(Self::AgentExited(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "sandbox_unavailable" => Some(Self::SandboxUnavailable),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "environment_unavailable" => Some(Self::EnvironmentUnavailable),
            "model_unavailable" => Some(Self::ModelUnavailable),
            "model_not_offered_by_provider" => Some(Self::ModelNotOfferedByProvider),
            "approval_mode_unavailable" => Some(Self::ApprovalModeUnavailable),
            "approval_mode_uncertain" => Some(Self::ApprovalModeUncertain),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "project_not_found" => Some(Self::ProjectNotFound),
            "plugin_limit_reached" => Some(Self::PluginLimitReached),
            "revoked" => Some(Self::Revoked),
            "owner_required" => Some(Self::OwnerRequired),
            "profile_required" => Some(Self::ProfileRequired),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "model_account_missing" => Some(Self::ModelAccountMissing),
            "drive_policy_unenforceable" => Some(Self::DrivePolicyUnenforceable),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectsMarkSteersEvaluatedError {
    ProjectNotFound,
}
impl ErrorCode for ProjectsMarkSteersEvaluatedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ProjectNotFound => "project_not_found",
        }
    }
}
impl ReadBack for ProjectsMarkSteersEvaluatedError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}
pub struct SessionsCreate;
impl Method for SessionsCreate {
    const NAME: &'static str = names::SESSIONS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsCreateParams;
    type Answer = shapes::SessionCreateResult;
    type Error = SessionsCreateError;
}
pub struct SessionsGet;
impl Method for SessionsGet {
    const NAME: &'static str = names::SESSIONS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetParams;
    type Answer = shapes::SessionView;
    type Error = SessionsGetError;
}
pub struct SessionsGetRecordsHead;
impl Method for SessionsGetRecordsHead {
    const NAME: &'static str = names::SESSIONS_GET_RECORDS_HEAD;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsGetRecordsHeadParams;
    type Answer = shapes::SessionsGetRecordsHeadResult;
    type Error = SessionsGetRecordsHeadError;
}
pub struct SessionsListRecords;
impl Method for SessionsListRecords {
    const NAME: &'static str = names::SESSIONS_LIST_RECORDS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsListRecordsParams;
    type Answer = shapes::SessionsListRecordsResult;
    type Error = SessionsListRecordsError;
}
pub struct SessionsList;
impl Method for SessionsList {
    const NAME: &'static str = names::SESSIONS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsListParams;
    type Answer = shapes::SessionsListResult;
    type Error = SessionsListError;
}
pub struct SessionsListAll;
impl Method for SessionsListAll {
    const NAME: &'static str = names::SESSIONS_LIST_ALL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsListAllParams;
    type Answer = shapes::SessionsListAllResult;
    type Error = SessionsListAllError;
}
pub struct SessionsSend;
impl Method for SessionsSend {
    const NAME: &'static str = names::SESSIONS_SEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionSendParams;
    type Answer = shapes::SessionReceipt;
    type Error = SessionsSendError;
}
pub struct SessionsSteer;
impl Method for SessionsSteer {
    const NAME: &'static str = names::SESSIONS_STEER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionSendParams;
    type Answer = shapes::SessionReceipt;
    type Error = SessionsSteerError;
}
pub struct TurnsRemove;
impl Method for TurnsRemove {
    const NAME: &'static str = names::TURNS_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::TurnsRemoveParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = TurnsRemoveError;
}
pub struct TurnsStop;
impl Method for TurnsStop {
    const NAME: &'static str = names::TURNS_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::TurnsStopParams;
    type Answer = shapes::SessionCommandReceipt;
    type Error = TurnsStopError;
}
pub struct SessionsGetReceipt;
impl Method for SessionsGetReceipt {
    const NAME: &'static str = names::SESSIONS_GET_RECEIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetReceiptParams;
    type Answer = shapes::SessionsGetReceiptResult;
    type Error = SessionsGetReceiptError;
}
pub struct SessionsAddNote;
impl Method for SessionsAddNote {
    const NAME: &'static str = names::SESSIONS_ADD_NOTE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsAddNoteParams;
    type Answer = shapes::SessionMessageReceipt;
    type Error = SessionsAddNoteError;
}
pub struct SessionsGetNote;
impl Method for SessionsGetNote {
    const NAME: &'static str = names::SESSIONS_GET_NOTE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetNoteParams;
    type Answer = shapes::SessionsGetNoteResult;
    type Error = SessionsGetNoteError;
}
pub struct ReviewsAnswer;
impl Method for ReviewsAnswer {
    const NAME: &'static str = names::REVIEWS_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReviewsAnswerParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = WithDetails<ReviewsAnswerError, shapes::SessionPermissionAnswerErrorDetails>;
}
pub struct ReviewsRead;
impl Method for ReviewsRead {
    const NAME: &'static str = names::REVIEWS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReviewsReadParams;
    type Answer = shapes::ReviewsReadResult;
    type Error = ReviewsReadError;
}
pub struct QuestionsRead;
impl Method for QuestionsRead {
    const NAME: &'static str = names::QUESTIONS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::QuestionsReadParams;
    type Answer = shapes::QuestionsReadResult;
    type Error = QuestionsReadError;
}
pub struct QuestionsAnswer;
impl Method for QuestionsAnswer {
    const NAME: &'static str = names::QUESTIONS_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::QuestionsAnswerParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = QuestionsAnswerError;
}
pub struct ReviewsCancel;
impl Method for ReviewsCancel {
    const NAME: &'static str = names::REVIEWS_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReviewsCancelParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = ReviewsCancelError;
}
pub struct TimersPress;
impl Method for TimersPress {
    const NAME: &'static str = names::TIMERS_PRESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TimersPressParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = TimersPressError;
}
pub struct SessionsClose;
impl Method for SessionsClose {
    const NAME: &'static str = names::SESSIONS_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsCloseParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = SessionsCloseError;
}
pub struct SessionsArchive;
impl Method for SessionsArchive {
    const NAME: &'static str = names::SESSIONS_ARCHIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsArchiveParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct SessionsUnarchive;
impl Method for SessionsUnarchive {
    const NAME: &'static str = names::SESSIONS_UNARCHIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsArchiveParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct SessionsSetCompanion;
impl Method for SessionsSetCompanion {
    const NAME: &'static str = names::SESSIONS_SET_COMPANION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsSetCompanionParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = SessionsSetCompanionError;
}
pub struct SessionsRemoveCompanion;
impl Method for SessionsRemoveCompanion {
    const NAME: &'static str = names::SESSIONS_REMOVE_COMPANION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsRemoveCompanionParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = SessionsRemoveCompanionError;
}
pub struct SessionsRename;
impl Method for SessionsRename {
    const NAME: &'static str = names::SESSIONS_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsRenameParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct SessionsListDecisions;
impl Method for SessionsListDecisions {
    const NAME: &'static str = names::SESSIONS_LIST_DECISIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsListDecisionsParams;
    type Answer = shapes::SessionsListDecisionsResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsSetAutoPick;
impl Method for DecisionsSetAutoPick {
    const NAME: &'static str = names::DECISIONS_SET_AUTO_PICK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsSetAutoPickParams;
    type Answer = shapes::DecisionsSetAutoPickResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsExplain;
impl Method for DecisionsExplain {
    const NAME: &'static str = names::DECISIONS_EXPLAIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsExplainParams;
    type Answer = shapes::DecisionsExplainResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsListSettled;
impl Method for DecisionsListSettled {
    const NAME: &'static str = names::DECISIONS_LIST_SETTLED;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsListSettledParams;
    type Answer = shapes::DecisionsListSettledResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsGetOverview;
impl Method for DecisionsGetOverview {
    const NAME: &'static str = names::DECISIONS_GET_OVERVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsGetOverviewParams;
    type Answer = shapes::DecisionsGetOverviewResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsGetHelper;
impl Method for DecisionsGetHelper {
    const NAME: &'static str = names::DECISIONS_GET_HELPER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsGetHelperParams;
    type Answer = shapes::DecisionHelperSettingsState;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsSetHelper;
impl Method for DecisionsSetHelper {
    const NAME: &'static str = names::DECISIONS_SET_HELPER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsSetHelperParams;
    type Answer = shapes::DecisionsSetHelperResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsGetHelperQueue;
impl Method for DecisionsGetHelperQueue {
    const NAME: &'static str = names::DECISIONS_GET_HELPER_QUEUE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsGetHelperQueueParams;
    type Answer = shapes::DecisionsGetHelperQueueResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsShowAnyway;
impl Method for DecisionsShowAnyway {
    const NAME: &'static str = names::DECISIONS_SHOW_ANYWAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsShowAnywayParams;
    type Answer = shapes::DecisionsShowAnywayResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct DecisionsDeleteHelperNote;
impl Method for DecisionsDeleteHelperNote {
    const NAME: &'static str = names::DECISIONS_DELETE_HELPER_NOTE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionsDeleteHelperNoteParams;
    type Answer = shapes::DecisionsDeleteHelperNoteResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct ProjectsListRules;
impl Method for ProjectsListRules {
    const NAME: &'static str = names::PROJECTS_LIST_RULES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsListRulesParams;
    type Answer = shapes::ProjectsListRulesResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct ProjectsChangeRule;
impl Method for ProjectsChangeRule {
    const NAME: &'static str = names::PROJECTS_CHANGE_RULE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsChangeRuleParams;
    type Answer = shapes::ProjectsChangeRuleResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct SessionsDelete;
impl Method for SessionsDelete {
    const NAME: &'static str = names::SESSIONS_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Deletions;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::SessionsDeleteParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = nessa_product_values::shapes::SessionErrorCode;
}
pub struct SessionsReorderTurns;
impl Method for SessionsReorderTurns {
    const NAME: &'static str = names::SESSIONS_REORDER_TURNS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsReorderTurnsParams;
    type Answer = shapes::SessionsReorderTurnsResult;
    type Error = SessionsReorderTurnsError;
}
pub struct AttachmentsBeginUpload;
impl Method for AttachmentsBeginUpload {
    const NAME: &'static str = names::ATTACHMENTS_BEGIN_UPLOAD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::UploadBegins;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::AttachmentsBeginUploadParams;
    type Answer = shapes::AttachmentsBeginUploadResult;
    type Error = AttachmentsBeginUploadError;
}
pub struct AttachmentsWriteUpload;
impl Method for AttachmentsWriteUpload {
    const NAME: &'static str = names::ATTACHMENTS_WRITE_UPLOAD;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(180000));
    type Params = shapes::AttachmentsWriteUploadParams;
    type Answer = shapes::AttachmentsWriteUploadResult;
    type Error = AttachmentsWriteUploadError;
}
pub struct SessionsSetApprovalMode;
impl Method for SessionsSetApprovalMode {
    const NAME: &'static str = names::SESSIONS_SET_APPROVAL_MODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsSetApprovalModeParams;
    type Answer = shapes::SessionsSetApprovalModeResult;
    type Error =
        WithDetails<SessionsSetApprovalModeError, shapes::SessionPermissionAnswerErrorDetails>;
}
pub struct SessionsGetCatalogHead;
impl Method for SessionsGetCatalogHead {
    const NAME: &'static str = names::SESSIONS_GET_CATALOG_HEAD;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsGetCatalogHeadParams;
    type Answer = shapes::SessionsGetCatalogHeadResult;
    type Error = SessionsGetCatalogHeadError;
}
pub struct SessionsListCatalog;
impl Method for SessionsListCatalog {
    const NAME: &'static str = names::SESSIONS_LIST_CATALOG;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsListCatalogParams;
    type Answer = shapes::SessionsListCatalogResult;
    type Error = SessionsListCatalogError;
}
pub struct SessionsGetCatalogEntry;
impl Method for SessionsGetCatalogEntry {
    const NAME: &'static str = names::SESSIONS_GET_CATALOG_ENTRY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsGetCatalogEntryParams;
    type Answer = shapes::SessionsGetCatalogEntryResult;
    type Error = SessionsGetCatalogEntryError;
}
pub struct SessionsFollowView;
impl Method for SessionsFollowView {
    const NAME: &'static str = names::SESSIONS_FOLLOW_VIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsFollowViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionsFollowViewError;
}
pub struct TurnsFollowView;
impl Method for TurnsFollowView {
    const NAME: &'static str = names::TURNS_FOLLOW_VIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::TurnsFollowViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = TurnsFollowViewError;
}
pub struct SessionsFollowList;
impl Method for SessionsFollowList {
    const NAME: &'static str = names::SESSIONS_FOLLOW_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsFollowListParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionsFollowListError;
}
pub struct PermissionRulesList;
impl Method for PermissionRulesList {
    const NAME: &'static str = names::PERMISSION_RULES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PermissionRulesListParams;
    type Answer = shapes::PermissionRulesListResult;
    type Error = UnlistedCode;
}
pub struct PermissionRulesRevoke;
impl Method for PermissionRulesRevoke {
    const NAME: &'static str = names::PERMISSION_RULES_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PermissionRulesRevokeParams;
    type Answer = shapes::PermissionRulesRevokeResult;
    type Error = UnlistedCode;
}
pub struct ProjectsCreate;
impl Method for ProjectsCreate {
    const NAME: &'static str = names::PROJECTS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::ProjectsCreateParams;
    type Answer = shapes::ProjectsCreateResult;
    type Error = ProjectsCreateError;
}
pub struct ProjectsList;
impl Method for ProjectsList {
    const NAME: &'static str = names::PROJECTS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsListParams;
    type Answer = shapes::ProjectsListResult;
    type Error = ProjectsListError;
}
pub struct ProjectsSetCoordinator;
impl Method for ProjectsSetCoordinator {
    const NAME: &'static str = names::PROJECTS_SET_COORDINATOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsSetCoordinatorParams;
    type Answer = shapes::ProjectsSetCoordinatorResult;
    type Error = ProjectsSetCoordinatorError;
}
pub struct ProjectsSetOwnBranches;
impl Method for ProjectsSetOwnBranches {
    const NAME: &'static str = names::PROJECTS_SET_OWN_BRANCHES;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsSetOwnBranchesParams;
    type Answer = shapes::ProjectsSetOwnBranchesResult;
    type Error = ProjectsSetOwnBranchesError;
}
pub struct ProjectsSetDefaults;
impl Method for ProjectsSetDefaults {
    const NAME: &'static str = names::PROJECTS_SET_DEFAULTS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsSetDefaultsParams;
    type Answer = shapes::ProjectsSetDefaultsResult;
    type Error = ProjectsSetDefaultsError;
}
pub struct ProjectsSetHome;
impl Method for ProjectsSetHome {
    const NAME: &'static str = names::PROJECTS_SET_HOME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsSetHomeParams;
    type Answer = shapes::ProjectsSetHomeResult;
    type Error = ProjectsSetHomeError;
}
pub struct ProjectsPackFolder;
impl Method for ProjectsPackFolder {
    const NAME: &'static str = names::PROJECTS_PACK_FOLDER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ProjectsPackFolderParams;
    type Answer = shapes::ProjectsPackFolderResult;
    type Error = ProjectsPackFolderError;
}
pub struct ProjectsReadFolderPack;
impl Method for ProjectsReadFolderPack {
    const NAME: &'static str = names::PROJECTS_READ_FOLDER_PACK;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsReadFolderPackParams;
    type Answer = shapes::ProjectsReadFolderPackResult;
    type Error = ProjectsReadFolderPackError;
}
pub struct ProjectsGetIcon;
impl Method for ProjectsGetIcon {
    const NAME: &'static str = names::PROJECTS_GET_ICON;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsGetIconParams;
    type Answer = shapes::ProjectsGetIconResult;
    type Error = ProjectsGetIconError;
}
pub struct ProjectsWriteFolderPack;
impl Method for ProjectsWriteFolderPack {
    const NAME: &'static str = names::PROJECTS_WRITE_FOLDER_PACK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ProjectsWriteFolderPackParams;
    type Answer = shapes::ProjectsWriteFolderPackResult;
    type Error = ProjectsWriteFolderPackError;
}
pub struct ReplyStylesGet;
impl Method for ReplyStylesGet {
    const NAME: &'static str = names::REPLY_STYLES_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReplyStylesGetParams;
    type Answer = shapes::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct ReplyStylesSet;
impl Method for ReplyStylesSet {
    const NAME: &'static str = names::REPLY_STYLES_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReplyStylesSetParams;
    type Answer = shapes::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct StepAgentsGet;
impl Method for StepAgentsGet {
    const NAME: &'static str = names::STEP_AGENTS_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::StepAgentsGetParams;
    type Answer = shapes::StepAgents;
    type Error = StepAgentsGetError;
}
pub struct StepAgentsSet;
impl Method for StepAgentsSet {
    const NAME: &'static str = names::STEP_AGENTS_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::StepAgentsSetParams;
    type Answer = shapes::StepAgents;
    type Error = StepAgentsSetError;
}
pub struct SessionsFollow;
impl Method for SessionsFollow {
    const NAME: &'static str = names::SESSIONS_FOLLOW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsFollowParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = SessionsFollowError;
}
pub struct SessionsGetEarlier;
impl Method for SessionsGetEarlier {
    const NAME: &'static str = names::SESSIONS_GET_EARLIER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetEarlierParams;
    type Answer = shapes::SessionEarlier;
    type Error = SessionsGetEarlierError;
}
pub struct SessionsGetIdentity;
impl Method for SessionsGetIdentity {
    const NAME: &'static str = names::SESSIONS_GET_IDENTITY;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetIdentityParams;
    type Answer = shapes::SessionIdentity;
    type Error = SessionsGetIdentityError;
}
pub struct SessionsGetTranscript;
impl Method for SessionsGetTranscript {
    const NAME: &'static str = names::SESSIONS_GET_TRANSCRIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetTranscriptParams;
    type Answer = shapes::TranscriptPage;
    type Error = SessionsGetTranscriptError;
}
pub struct SessionsSearchTranscript;
impl Method for SessionsSearchTranscript {
    const NAME: &'static str = names::SESSIONS_SEARCH_TRANSCRIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsSearchTranscriptParams;
    type Answer = shapes::TranscriptPage;
    type Error = SessionsSearchTranscriptError;
}
pub struct AttachmentsRead;
impl Method for AttachmentsRead {
    const NAME: &'static str = names::ATTACHMENTS_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AttachmentsReadParams;
    type Answer = shapes::TranscriptAttachmentRange;
    type Error = AttachmentsReadError;
}
pub struct SessionsGetActiveTurn;
impl Method for SessionsGetActiveTurn {
    const NAME: &'static str = names::SESSIONS_GET_ACTIVE_TURN;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::SessionsGetParams;
    type Answer = shapes::SessionsGetActiveTurnResult;
    type Error = SessionsGetActiveTurnError;
}
pub struct SessionsSetModel;
impl Method for SessionsSetModel {
    const NAME: &'static str = names::SESSIONS_SET_MODEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsSetModelParams;
    type Answer = shapes::SessionsSetModelResult;
    type Error = WithDetails<SessionsSetModelError, shapes::SessionSelectionErrorDetails>;
}
pub struct SessionsSetAgent;
impl Method for SessionsSetAgent {
    const NAME: &'static str = names::SESSIONS_SET_AGENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsSetAgentParams;
    type Answer = shapes::SessionsSetAgentResult;
    type Error = WithDetails<SessionsSetAgentError, shapes::SessionSelectionErrorDetails>;
}
pub struct SessionsStartFresh;
impl Method for SessionsStartFresh {
    const NAME: &'static str = names::SESSIONS_START_FRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsStartFreshParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = SessionsStartFreshError;
}
pub struct SessionsGetSetup;
impl Method for SessionsGetSetup {
    const NAME: &'static str = names::SESSIONS_GET_SETUP;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetSetupParams;
    type Answer = shapes::SessionsGetSetupResult;
    type Error = SessionsGetSetupError;
}
pub struct SessionsAnswerSetup;
impl Method for SessionsAnswerSetup {
    const NAME: &'static str = names::SESSIONS_ANSWER_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsAnswerSetupParams;
    type Answer = shapes::SessionsSetupResult;
    type Error = SessionsAnswerSetupError;
}
pub struct SessionsRetrySetup;
impl Method for SessionsRetrySetup {
    const NAME: &'static str = names::SESSIONS_RETRY_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsRetrySetupParams;
    type Answer = shapes::SessionsSetupResult;
    type Error = SessionsRetrySetupError;
}
pub struct SessionsCloseSetup;
impl Method for SessionsCloseSetup {
    const NAME: &'static str = names::SESSIONS_CLOSE_SETUP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsCloseSetupParams;
    type Answer = shapes::SessionsSetupResult;
    type Error = SessionsCloseSetupError;
}
pub struct SessionsGetWork;
impl Method for SessionsGetWork {
    const NAME: &'static str = names::SESSIONS_GET_WORK;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsGetWorkParams;
    type Answer = shapes::SessionsGetWorkResult;
    type Error = SessionsGetWorkError;
}
pub struct SessionsAddWork;
impl Method for SessionsAddWork {
    const NAME: &'static str = names::SESSIONS_ADD_WORK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionsAddWorkParams;
    type Answer = shapes::SessionsWorkResult;
    type Error = SessionsAddWorkError;
}
pub struct SessionsUndoWork;
impl Method for SessionsUndoWork {
    const NAME: &'static str = names::SESSIONS_UNDO_WORK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::SessionsUndoWorkParams;
    type Answer = shapes::SessionsWorkResult;
    type Error = SessionsUndoWorkError;
}
pub struct SessionsFork;
impl Method for SessionsFork {
    const NAME: &'static str = names::SESSIONS_FORK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsForkParams;
    type Answer = shapes::SessionCreateResult;
    type Error = SessionsForkError;
}
pub struct SessionsGetWebhookCursor;
impl Method for SessionsGetWebhookCursor {
    const NAME: &'static str = names::SESSIONS_GET_WEBHOOK_CURSOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.manage");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["includeSourceHead"], Duration::from_millis(40000));
    type Params = shapes::SessionsGetWebhookCursorParams;
    type Answer = shapes::SessionsGetWebhookCursorResult;
    type Error = SessionsGetWebhookCursorError;
}
pub struct SessionsResetWebhookCursor;
impl Method for SessionsResetWebhookCursor {
    const NAME: &'static str = names::SESSIONS_RESET_WEBHOOK_CURSOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsResetWebhookCursorParams;
    type Answer = shapes::SessionsResetWebhookCursorResult;
    type Error = SessionsResetWebhookCursorError;
}
pub struct SessionsResetSandbox;
impl Method for SessionsResetSandbox {
    const NAME: &'static str = names::SESSIONS_RESET_SANDBOX;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::SessionsResetSandboxParams;
    type Answer = shapes::SessionsResetSandboxResult;
    type Error = SessionsResetSandboxError;
}
pub struct VoiceGetStatus;
impl Method for VoiceGetStatus {
    const NAME: &'static str = names::VOICE_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceGetStatusError;
}
pub struct VoiceSetKey;
impl Method for VoiceSetKey {
    const NAME: &'static str = names::VOICE_SET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceSetKeyParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceSetKeyError;
}
pub struct VoiceDeleteKey;
impl Method for VoiceDeleteKey {
    const NAME: &'static str = names::VOICE_DELETE_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceDeleteKeyError;
}
pub struct VoiceStartCall;
impl Method for VoiceStartCall {
    const NAME: &'static str = names::VOICE_START_CALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceStartCallParams;
    type Answer = shapes::VoiceCall;
    type Error = VoiceStartCallError;
}
pub struct VoiceCallTool;
impl Method for VoiceCallTool {
    const NAME: &'static str = names::VOICE_CALL_TOOL;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceCallToolParams;
    type Answer = shapes::VoiceCallToolResult;
    type Error = VoiceCallToolError;
}
pub struct VoiceRenewCall;
impl Method for VoiceRenewCall {
    const NAME: &'static str = names::VOICE_RENEW_CALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceCallLeaseParams;
    type Answer = shapes::VoiceRenewCallResult;
    type Error = VoiceRenewCallError;
}
pub struct VoiceEndCall;
impl Method for VoiceEndCall {
    const NAME: &'static str = names::VOICE_END_CALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceCallLeaseParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = VoiceEndCallError;
}
pub struct ChangesList;
impl Method for ChangesList {
    const NAME: &'static str = names::CHANGES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesListParams;
    type Answer = shapes::ChangesListResult;
    type Error = WithDetails<ChangesListError, shapes::ChangesErrorDetails>;
}
pub struct ChangesReadFile;
impl Method for ChangesReadFile {
    const NAME: &'static str = names::CHANGES_READ_FILE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesReadFileParams;
    type Answer = shapes::ChangesReadFileResult;
    type Error = WithDetails<ChangesReadFileError, shapes::ChangesErrorDetails>;
}
pub struct ChangesGetGuide;
impl Method for ChangesGetGuide {
    const NAME: &'static str = names::CHANGES_GET_GUIDE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesGetGuideParams;
    type Answer = shapes::ChangesGetGuideResult;
    type Error = WithDetails<ChangesGetGuideError, shapes::ChangesErrorDetails>;
}
pub struct PullGuidesGet;
impl Method for PullGuidesGet {
    const NAME: &'static str = names::PULL_GUIDES_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("issues.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::PullGuidesGetParams;
    type Answer = shapes::PullGuidesGetResult;
    type Error = PullGuidesGetError;
}
pub struct ChangesSetGuide;
impl Method for ChangesSetGuide {
    const NAME: &'static str = names::CHANGES_SET_GUIDE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesSetGuideParams;
    type Answer = shapes::ChangesSetGuideResult;
    type Error = WithDetails<ChangesSetGuideError, shapes::ChangesErrorDetails>;
}
pub struct ProjectFilesList;
impl Method for ProjectFilesList {
    const NAME: &'static str = names::PROJECT_FILES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectFilesListParams;
    type Answer = shapes::ProjectFilesListResult;
    type Error = ProjectFilesListError;
}
pub struct ProjectFilesSearch;
impl Method for ProjectFilesSearch {
    const NAME: &'static str = names::PROJECT_FILES_SEARCH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectFilesSearchParams;
    type Answer = shapes::ProjectFilesSearchResult;
    type Error = ProjectFilesSearchError;
}
pub struct ProjectFilesRead;
impl Method for ProjectFilesRead {
    const NAME: &'static str = names::PROJECT_FILES_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectFilesReadParams;
    type Answer = shapes::ProjectFilesReadResult;
    type Error = ProjectFilesReadError;
}
pub struct ProjectFilesGetBranch;
impl Method for ProjectFilesGetBranch {
    const NAME: &'static str = names::PROJECT_FILES_GET_BRANCH;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectFilesGetBranchParams;
    type Answer = shapes::ProjectFilesGetBranchResult;
    type Error = ProjectFilesGetBranchError;
}
pub struct ProjectsListBranches;
impl Method for ProjectsListBranches {
    const NAME: &'static str = names::PROJECTS_LIST_BRANCHES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsListBranchesParams;
    type Answer = shapes::ProjectsListBranchesResult;
    type Error = ProjectsListBranchesError;
}
pub struct SessionsSetProfile;
impl Method for SessionsSetProfile {
    const NAME: &'static str = names::SESSIONS_SET_PROFILE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::SessionsSetProfileParams;
    type Answer = nessa_product_values::shapes::SessionMutationResult;
    type Error = SessionsSetProfileError;
}
pub struct ScorecardGetOverview;
impl Method for ScorecardGetOverview {
    const NAME: &'static str = names::SCORECARD_GET_OVERVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardGetOverviewParams;
    type Answer = shapes::ScorecardOverview;
    type Error = ScorecardGetOverviewError;
}
pub struct ScorecardListTools;
impl Method for ScorecardListTools {
    const NAME: &'static str = names::SCORECARD_LIST_TOOLS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListToolsParams;
    type Answer = shapes::ScorecardListToolsResult;
    type Error = ScorecardListToolsError;
}
pub struct ScorecardListMoreTools;
impl Method for ScorecardListMoreTools {
    const NAME: &'static str = names::SCORECARD_LIST_MORE_TOOLS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListMoreToolsParams;
    type Answer = shapes::ScorecardListMoreToolsResult;
    type Error = ScorecardListMoreToolsError;
}
pub struct ScorecardListRuns;
impl Method for ScorecardListRuns {
    const NAME: &'static str = names::SCORECARD_LIST_RUNS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListRunsParams;
    type Answer = shapes::ScorecardListRunsResult;
    type Error = ScorecardListRunsError;
}
pub struct ScorecardListMoreRuns;
impl Method for ScorecardListMoreRuns {
    const NAME: &'static str = names::SCORECARD_LIST_MORE_RUNS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListMoreRunsParams;
    type Answer = shapes::ScorecardListMoreRunsResult;
    type Error = ScorecardListMoreRunsError;
}
pub struct ScorecardListRules;
impl Method for ScorecardListRules {
    const NAME: &'static str = names::SCORECARD_LIST_RULES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListRulesParams;
    type Answer = shapes::ScorecardListRulesResult;
    type Error = ScorecardListRulesError;
}
pub struct ScorecardListSteers;
impl Method for ScorecardListSteers {
    const NAME: &'static str = names::SCORECARD_LIST_STEERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListSteersParams;
    type Answer = shapes::ScorecardListSteersResult;
    type Error = ScorecardListSteersError;
}
pub struct ScorecardListMoreSteers;
impl Method for ScorecardListMoreSteers {
    const NAME: &'static str = names::SCORECARD_LIST_MORE_STEERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ScorecardListMoreSteersParams;
    type Answer = shapes::ScorecardListMoreSteersResult;
    type Error = ScorecardListMoreSteersError;
}
pub struct ScorecardSendSteers;
impl Method for ScorecardSendSteers {
    const NAME: &'static str = names::SCORECARD_SEND_STEERS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ScorecardSendSteersParams;
    type Answer = shapes::ScorecardSendSteersResult;
    type Error = ScorecardSendSteersError;
}
pub struct ProjectsMarkSteersEvaluated;
impl Method for ProjectsMarkSteersEvaluated {
    const NAME: &'static str = names::PROJECTS_MARK_STEERS_EVALUATED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectsMarkSteersEvaluatedParams;
    type Answer = shapes::ProjectsMarkSteersEvaluatedResult;
    type Error = ProjectsMarkSteersEvaluatedError;
}
