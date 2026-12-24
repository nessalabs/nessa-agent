#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{
    ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit, UnlistedCode, WithDetails,
};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const CONVERSATION_CREATE: &str = "conversation.create";
    pub const CONVERSATION_READ: &str = "conversation.read";
    pub const CONVERSATION_RECORDS_HEAD: &str = "conversation.recordsHead";
    pub const CONVERSATION_RECORDS_PAGE: &str = "conversation.recordsPage";
    pub const CONVERSATION_LIST: &str = "conversation.list";
    pub const CONVERSATION_OBSERVE: &str = "conversation.observe";
    pub const CONVERSATION_SEND: &str = "conversation.send";
    pub const CONVERSATION_STEER: &str = "conversation.steer";
    pub const CONVERSATION_REMOVE: &str = "conversation.remove";
    pub const CONVERSATION_STOP: &str = "conversation.stop";
    pub const CONVERSATION_RECEIPT: &str = "conversation.receipt";
    pub const CONVERSATION_MESSAGE: &str = "conversation.message";
    pub const CONVERSATION_MESSAGE_STATUS: &str = "conversation.messageStatus";
    pub const CONVERSATION_ANSWER: &str = "conversation.answer";
    pub const CONVERSATION_PERMISSION_REVIEW: &str = "conversation.permissionReview";
    pub const CONVERSATION_QUESTION_REVIEW: &str = "conversation.questionReview";
    pub const CONVERSATION_ANSWER_QUESTION: &str = "conversation.answerQuestion";
    pub const CONVERSATION_CANCEL: &str = "conversation.cancel";
    pub const CONVERSATION_CLOSE: &str = "conversation.close";
    pub const CONVERSATION_ARCHIVE: &str = "conversation.archive";
    pub const CONVERSATION_UNARCHIVE: &str = "conversation.unarchive";
    pub const CONVERSATION_RENAME: &str = "conversation.rename";
    pub const CONVERSATION_DECISIONS: &str = "conversation.decisions";
    pub const CONVERSATION_PAUSE_AUTO_PICK: &str = "conversation.pauseAutoPick";
    pub const DECISION_EXPLAIN: &str = "decision.explain";
    pub const DECISION_LOG: &str = "decision.log";
    pub const DECISION_OVERVIEW: &str = "decision.overview";
    pub const DECISION_HELPER_SETTINGS: &str = "decision.helperSettings";
    pub const DECISION_SET_HELPER: &str = "decision.setHelper";
    pub const DECISION_HELPER_QUEUE: &str = "decision.helperQueue";
    pub const DECISION_SHOW_ANYWAY: &str = "decision.showAnyway";
    pub const DECISION_FORGET_NOTE: &str = "decision.forgetNote";
    pub const PROJECT_RULES: &str = "project.rules";
    pub const RULE_CHANGE: &str = "rule.change";
    pub const CONVERSATION_DELETE: &str = "conversation.delete";
    pub const CONVERSATION_REORDER: &str = "conversation.reorder";
    pub const ATTACHMENT_BEGIN: &str = "attachment.begin";
    pub const ATTACHMENT_WRITE: &str = "attachment.write";
    pub const CONVERSATION_SET_APPROVAL_MODE: &str = "conversation.setApprovalMode";
    pub const CONVERSATION_CATALOGUE_HEAD: &str = "conversation.catalogueHead";
    pub const CONVERSATION_CATALOGUE_MANIFEST: &str = "conversation.catalogueManifest";
    pub const CONVERSATION_CATALOGUE_RESOLVE: &str = "conversation.catalogueResolve";
    pub const CONVERSATION_FOLLOW_VIEW: &str = "conversation.followView";
    pub const CONVERSATION_FOLLOW_LIST: &str = "conversation.followList";
    pub const CONVERSATION_PERMISSION_RULES: &str = "conversation.permissionRules";
    pub const CONVERSATION_REVOKE_PERMISSION_RULE: &str = "conversation.revokePermissionRule";
    pub const CHANNEL_CREATE: &str = "channel.create";
    pub const CHANNEL_LIST: &str = "channel.list";
    pub const CHANNEL_SET_COORDINATOR: &str = "channel.setCoordinator";
    pub const CHANNEL_SET_DEFAULTS: &str = "channel.setDefaults";
    pub const CHANNEL_SET_HOME: &str = "channel.setHome";
    pub const CHANNEL_FOLDER_PACK: &str = "channel.folderPack";
    pub const CHANNEL_FOLDER_READ: &str = "channel.folderRead";
    pub const CHANNEL_ICON: &str = "channel.icon";
    pub const CHANNEL_FOLDER_SEED: &str = "channel.folderSeed";
    pub const REPLY_STYLE_READ: &str = "replyStyle.read";
    pub const REPLY_STYLE_SET: &str = "replyStyle.set";
    pub const CONVERSATION_FOLLOW_EVENTS: &str = "conversation.followEvents";
    pub const CONVERSATION_READ_EARLIER: &str = "conversation.readEarlier";
    pub const CONVERSATION_WHOAMI: &str = "conversation.whoami";
    pub const CONVERSATION_READ_TRANSCRIPT: &str = "conversation.readTranscript";
    pub const CONVERSATION_SEARCH_TRANSCRIPT: &str = "conversation.searchTranscript";
    pub const CONVERSATION_READ_ATTACHMENT: &str = "conversation.readAttachment";
    pub const CONVERSATION_PEEK: &str = "conversation.peek";
    pub const CONVERSATION_SET_MODEL: &str = "conversation.setModel";
    pub const CONVERSATION_SWITCH_AGENT: &str = "conversation.switchAgent";
    pub const CONVERSATION_START_FRESH: &str = "conversation.startFresh";
    pub const CONVERSATION_FORK: &str = "conversation.fork";
    pub const CONVERSATION_WEBHOOK_CURSOR: &str = "conversation.webhook.cursor";
    pub const CONVERSATION_WEBHOOK_RESET: &str = "conversation.webhook.reset";
    pub const CONVERSATION_RESET_SANDBOX: &str = "conversation.resetSandbox";
    pub const VOICE_STATUS: &str = "voice.status";
    pub const VOICE_SAVE_KEY: &str = "voice.saveKey";
    pub const VOICE_FORGET_KEY: &str = "voice.forgetKey";
    pub const VOICE_START_CALL: &str = "voice.startCall";
    pub const VOICE_READ: &str = "voice.read";
    pub const VOICE_RENEW_CALL: &str = "voice.renewCall";
    pub const VOICE_END_CALL: &str = "voice.endCall";
    pub const CHANGES_READ: &str = "changes.read";
    pub const CHANGES_FILE: &str = "changes.file";
    pub const CHANGES_GUIDE_READ: &str = "changes.guide.read";
    pub const CHANGES_GUIDE_SET: &str = "changes.guide.set";
    pub const CONVERSATION_SET_PROFILE: &str = "conversation.setProfile";
    pub const ALL: &[&str] = &[
        CONVERSATION_CREATE,
        CONVERSATION_READ,
        CONVERSATION_RECORDS_HEAD,
        CONVERSATION_RECORDS_PAGE,
        CONVERSATION_LIST,
        CONVERSATION_OBSERVE,
        CONVERSATION_SEND,
        CONVERSATION_STEER,
        CONVERSATION_REMOVE,
        CONVERSATION_STOP,
        CONVERSATION_RECEIPT,
        CONVERSATION_MESSAGE,
        CONVERSATION_MESSAGE_STATUS,
        CONVERSATION_ANSWER,
        CONVERSATION_PERMISSION_REVIEW,
        CONVERSATION_QUESTION_REVIEW,
        CONVERSATION_ANSWER_QUESTION,
        CONVERSATION_CANCEL,
        CONVERSATION_CLOSE,
        CONVERSATION_ARCHIVE,
        CONVERSATION_UNARCHIVE,
        CONVERSATION_RENAME,
        CONVERSATION_DECISIONS,
        CONVERSATION_PAUSE_AUTO_PICK,
        DECISION_EXPLAIN,
        DECISION_LOG,
        DECISION_OVERVIEW,
        DECISION_HELPER_SETTINGS,
        DECISION_SET_HELPER,
        DECISION_HELPER_QUEUE,
        DECISION_SHOW_ANYWAY,
        DECISION_FORGET_NOTE,
        PROJECT_RULES,
        RULE_CHANGE,
        CONVERSATION_DELETE,
        CONVERSATION_REORDER,
        ATTACHMENT_BEGIN,
        ATTACHMENT_WRITE,
        CONVERSATION_SET_APPROVAL_MODE,
        CONVERSATION_CATALOGUE_HEAD,
        CONVERSATION_CATALOGUE_MANIFEST,
        CONVERSATION_CATALOGUE_RESOLVE,
        CONVERSATION_FOLLOW_VIEW,
        CONVERSATION_FOLLOW_LIST,
        CONVERSATION_PERMISSION_RULES,
        CONVERSATION_REVOKE_PERMISSION_RULE,
        CHANNEL_CREATE,
        CHANNEL_LIST,
        CHANNEL_SET_COORDINATOR,
        CHANNEL_SET_DEFAULTS,
        CHANNEL_SET_HOME,
        CHANNEL_FOLDER_PACK,
        CHANNEL_FOLDER_READ,
        CHANNEL_ICON,
        CHANNEL_FOLDER_SEED,
        REPLY_STYLE_READ,
        REPLY_STYLE_SET,
        CONVERSATION_FOLLOW_EVENTS,
        CONVERSATION_READ_EARLIER,
        CONVERSATION_WHOAMI,
        CONVERSATION_READ_TRANSCRIPT,
        CONVERSATION_SEARCH_TRANSCRIPT,
        CONVERSATION_READ_ATTACHMENT,
        CONVERSATION_PEEK,
        CONVERSATION_SET_MODEL,
        CONVERSATION_SWITCH_AGENT,
        CONVERSATION_START_FRESH,
        CONVERSATION_FORK,
        CONVERSATION_WEBHOOK_CURSOR,
        CONVERSATION_WEBHOOK_RESET,
        CONVERSATION_RESET_SANDBOX,
        VOICE_STATUS,
        VOICE_SAVE_KEY,
        VOICE_FORGET_KEY,
        VOICE_START_CALL,
        VOICE_READ,
        VOICE_RENEW_CALL,
        VOICE_END_CALL,
        CHANGES_READ,
        CHANGES_FILE,
        CHANGES_GUIDE_READ,
        CHANGES_GUIDE_SET,
        CONVERSATION_SET_PROFILE,
    ];
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationCreateError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionConflict,
    SubmissionUnresolved,
    ChannelNotFound,
    AppLimitReached,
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
impl ErrorCode for ConversationCreateError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionConflict => "submission_conflict",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ChannelNotFound => "channel_not_found",
            Self::AppLimitReached => "app_limit_reached",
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
impl ReadBack for ConversationCreateError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_conflict" => Some(Self::SubmissionConflict),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "channel_not_found" => Some(Self::ChannelNotFound),
            "app_limit_reached" => Some(Self::AppLimitReached),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationReadError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    OwnerRequired,
    Revoked,
}
impl ErrorCode for ConversationReadError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationReadError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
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
pub enum ConversationRecordsHeadError {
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
impl ErrorCode for ConversationRecordsHeadError {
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
pub enum ConversationRecordsPageError {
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
impl ErrorCode for ConversationRecordsPageError {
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
pub enum ConversationListError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationConfigurationChanged,
}
impl ErrorCode for ConversationListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
        }
    }
}
impl ReadBack for ConversationListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationObserveError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationConfigurationChanged,
}
impl ErrorCode for ConversationObserveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
        }
    }
}
impl ReadBack for ConversationObserveError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSendError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionConflict,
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
    AppLimitReached,
    ImageInputUnsupported,
    AttachmentNotFound,
    AttachmentUnavailable,
    CommentTargetGone,
    MessageQuotaExceeded,
    OutputsFull,
}
impl ErrorCode for ConversationSendError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionConflict => "submission_conflict",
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
            Self::AppLimitReached => "app_limit_reached",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::CommentTargetGone => "comment_target_gone",
            Self::MessageQuotaExceeded => "message_quota_exceeded",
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
impl ReadBack for ConversationSendError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_conflict" => Some(Self::SubmissionConflict),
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
            "app_limit_reached" => Some(Self::AppLimitReached),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "comment_target_gone" => Some(Self::CommentTargetGone),
            "message_quota_exceeded" => Some(Self::MessageQuotaExceeded),
            "outputs_full" => Some(Self::OutputsFull),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSteerError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionConflict,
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
    AppLimitReached,
    ImageInputUnsupported,
    AttachmentNotFound,
    AttachmentUnavailable,
    CommentTargetGone,
    MessageQuotaExceeded,
    OutputsFull,
}
impl ErrorCode for ConversationSteerError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionConflict => "submission_conflict",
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
            Self::AppLimitReached => "app_limit_reached",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::CommentTargetGone => "comment_target_gone",
            Self::MessageQuotaExceeded => "message_quota_exceeded",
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
impl ReadBack for ConversationSteerError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_conflict" => Some(Self::SubmissionConflict),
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
            "app_limit_reached" => Some(Self::AppLimitReached),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "comment_target_gone" => Some(Self::CommentTargetGone),
            "message_quota_exceeded" => Some(Self::MessageQuotaExceeded),
            "outputs_full" => Some(Self::OutputsFull),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationRemoveError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationRemoveError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationRemoveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationStopError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionConflict,
    SubmissionUnresolved,
    SteeringUnconfirmed,
    TurnRunning,
    Revoked,
    RevokedAfterSave,
    UnavailableAfterSave,
    ShareCommentOnly,
}
impl ErrorCode for ConversationStopError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionConflict => "submission_conflict",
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
impl ReadBack for ConversationStopError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_conflict" => Some(Self::SubmissionConflict),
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
pub enum ConversationReceiptError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    SubmissionConflict,
    SubmissionUnresolved,
    ChannelNotFound,
}
impl ErrorCode for ConversationReceiptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::SubmissionConflict => "submission_conflict",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ChannelNotFound => "channel_not_found",
        }
    }
}
impl ReadBack for ConversationReceiptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            "submission_conflict" => Some(Self::SubmissionConflict),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "channel_not_found" => Some(Self::ChannelNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationMessageError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    IdempotencyConflict,
    MessageQuotaExceeded,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ConversationMessageError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::MessageQuotaExceeded => "message_quota_exceeded",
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
impl ReadBack for ConversationMessageError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "idempotency_conflict" => Some(Self::IdempotencyConflict),
            "message_quota_exceeded" => Some(Self::MessageQuotaExceeded),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationMessageStatusError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ConversationMessageStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
        }
    }
}
impl ReadBack for ConversationMessageStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_unavailable" => Some(Self::AgentUnavailable),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "revoked" => Some(Self::Revoked),
            "share_comment_only" => Some(Self::ShareCommentOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationAnswerError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ConversationAnswerError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationAnswerError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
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
pub enum ConversationPermissionReviewError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    StalePermission,
}
impl ErrorCode for ConversationPermissionReviewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
        }
    }
}
impl ReadBack for ConversationPermissionReviewError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
pub enum ConversationQuestionReviewError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentUnavailable,
    AgentOperationFailed,
    Revoked,
    ShareCommentOnly,
    StalePermission,
}
impl ErrorCode for ConversationQuestionReviewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::Revoked => "revoked",
            Self::ShareCommentOnly => "share_comment_only",
            Self::StalePermission => "stale_permission",
        }
    }
}
impl ReadBack for ConversationQuestionReviewError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
pub enum ConversationAnswerQuestionError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ConversationAnswerQuestionError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationAnswerQuestionError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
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
pub enum ConversationCancelError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    StalePermission,
    SubmissionUnresolved,
    Revoked,
    ShareCommentOnly,
}
impl ErrorCode for ConversationCancelError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationCancelError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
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
pub enum ConversationCloseError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    AttachmentCleanupUnavailable,
}
impl ErrorCode for ConversationCloseError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationCloseError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "attachment_cleanup_unavailable" => Some(Self::AttachmentCleanupUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationReorderError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionUnresolved,
}
impl ErrorCode for ConversationReorderError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationReorderError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentBeginError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    ImageInputUnsupported,
    AttachmentCapacity,
    AttachmentStorageUnavailable,
    AuditUnavailable,
}
impl ErrorCode for AttachmentBeginError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::AttachmentCapacity => "attachment_capacity",
            Self::AttachmentStorageUnavailable => "attachment_storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AttachmentBeginError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "attachment_capacity" => Some(Self::AttachmentCapacity),
            "attachment_storage_unavailable" => Some(Self::AttachmentStorageUnavailable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentWriteError {
    ConversationsNotConfigured,
    UploadTicketInvalid,
    UploadFailed,
    ImageInputUnsupported,
    UnsupportedImage,
    ImageTooLarge,
    AttachmentStorageUnavailable,
    AuditUnavailable,
}
impl ErrorCode for AttachmentWriteError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::UploadTicketInvalid => "upload_ticket_invalid",
            Self::UploadFailed => "upload_failed",
            Self::ImageInputUnsupported => "image_input_unsupported",
            Self::UnsupportedImage => "unsupported_image",
            Self::ImageTooLarge => "image_too_large",
            Self::AttachmentStorageUnavailable => "attachment_storage_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AttachmentWriteError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "upload_ticket_invalid" => Some(Self::UploadTicketInvalid),
            "upload_failed" => Some(Self::UploadFailed),
            "image_input_unsupported" => Some(Self::ImageInputUnsupported),
            "unsupported_image" => Some(Self::UnsupportedImage),
            "image_too_large" => Some(Self::ImageTooLarge),
            "attachment_storage_unavailable" => Some(Self::AttachmentStorageUnavailable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSetApprovalModeError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    ApprovalModeNotApplied,
    ModelChangeNotApplied,
}
impl ErrorCode for ConversationSetApprovalModeError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationSetApprovalModeError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "approval_mode_not_applied" => Some(Self::ApprovalModeNotApplied),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationCatalogueHeadError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for ConversationCatalogueHeadError {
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
pub enum ConversationCatalogueManifestError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for ConversationCatalogueManifestError {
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
pub enum ConversationCatalogueResolveError {
    WrongOwner,
    WrongReceiver,
    StaleEpoch,
    Unverifiable,
    IdentityChanged,
    ReadTimeout,
    SourceUnavailable,
    OversizedEntry,
}
impl ErrorCode for ConversationCatalogueResolveError {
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
pub enum ConversationFollowViewError {
    FollowLimitReached,
}
impl ErrorCode for ConversationFollowViewError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationFollowListError {
    FollowLimitReached,
}
impl ErrorCode for ConversationFollowListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::FollowLimitReached => "follow_limit_reached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelCreateError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
    ChannelFolderNotFound,
    ChannelFolderNotADirectory,
    ChannelFolderRefused,
    ChannelResourceNotFound,
    ChannelLimitReached,
    ChannelRequestConflict,
    ChannelIssuesSourceNotFound,
    ChannelIssuesSourceNotConnected,
    ChannelIssuesSourceUnauthorized,
    ChannelIssuesSourceUnreachable,
}
impl ErrorCode for ChannelCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::ChannelFolderNotFound => "channel_folder_not_found",
            Self::ChannelFolderNotADirectory => "channel_folder_not_a_directory",
            Self::ChannelFolderRefused => "channel_folder_refused",
            Self::ChannelResourceNotFound => "channel_resource_not_found",
            Self::ChannelLimitReached => "channel_limit_reached",
            Self::ChannelRequestConflict => "channel_request_conflict",
            Self::ChannelIssuesSourceNotFound => "channel_issues_source_not_found",
            Self::ChannelIssuesSourceNotConnected => "channel_issues_source_not_connected",
            Self::ChannelIssuesSourceUnauthorized => "channel_issues_source_unauthorized",
            Self::ChannelIssuesSourceUnreachable => "channel_issues_source_unreachable",
        }
    }
}
impl ReadBack for ChannelCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "channel_folder_not_found" => Some(Self::ChannelFolderNotFound),
            "channel_folder_not_a_directory" => Some(Self::ChannelFolderNotADirectory),
            "channel_folder_refused" => Some(Self::ChannelFolderRefused),
            "channel_resource_not_found" => Some(Self::ChannelResourceNotFound),
            "channel_limit_reached" => Some(Self::ChannelLimitReached),
            "channel_request_conflict" => Some(Self::ChannelRequestConflict),
            "channel_issues_source_not_found" => Some(Self::ChannelIssuesSourceNotFound),
            "channel_issues_source_not_connected" => Some(Self::ChannelIssuesSourceNotConnected),
            "channel_issues_source_unauthorized" => Some(Self::ChannelIssuesSourceUnauthorized),
            "channel_issues_source_unreachable" => Some(Self::ChannelIssuesSourceUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelListError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
}
impl ErrorCode for ChannelListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
        }
    }
}
impl ReadBack for ChannelListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelSetCoordinatorError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
}
impl ErrorCode for ChannelSetCoordinatorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
        }
    }
}
impl ReadBack for ChannelSetCoordinatorError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelSetDefaultsError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
}
impl ErrorCode for ChannelSetDefaultsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
        }
    }
}
impl ReadBack for ChannelSetDefaultsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelSetHomeError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
    PlaceChanged,
    BoxNotFound,
}
impl ErrorCode for ChannelSetHomeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::PlaceChanged => "place_changed",
            Self::BoxNotFound => "box_not_found",
        }
    }
}
impl ReadBack for ChannelSetHomeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "place_changed" => Some(Self::PlaceChanged),
            "box_not_found" => Some(Self::BoxNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFolderPackError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
    ChannelFolderTooLarge,
}
impl ErrorCode for ChannelFolderPackError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::ChannelFolderTooLarge => "channel_folder_too_large",
        }
    }
}
impl ReadBack for ChannelFolderPackError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "channel_folder_too_large" => Some(Self::ChannelFolderTooLarge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFolderReadError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
    ChannelCopyGone,
}
impl ErrorCode for ChannelFolderReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::ChannelCopyGone => "channel_copy_gone",
        }
    }
}
impl ReadBack for ChannelFolderReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "channel_copy_gone" => Some(Self::ChannelCopyGone),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelIconError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
}
impl ErrorCode for ChannelIconError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
        }
    }
}
impl ReadBack for ChannelIconError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFolderSeedError {
    ConversationsNotConfigured,
    OwnerRequired,
    ChannelStorageUnavailable,
    ChannelFolderTooLarge,
    ChannelCopyMismatch,
}
impl ErrorCode for ChannelFolderSeedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::OwnerRequired => "owner_required",
            Self::ChannelStorageUnavailable => "channel_storage_unavailable",
            Self::ChannelFolderTooLarge => "channel_folder_too_large",
            Self::ChannelCopyMismatch => "channel_copy_mismatch",
        }
    }
}
impl ReadBack for ChannelFolderSeedError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "owner_required" => Some(Self::OwnerRequired),
            "channel_storage_unavailable" => Some(Self::ChannelStorageUnavailable),
            "channel_folder_too_large" => Some(Self::ChannelFolderTooLarge),
            "channel_copy_mismatch" => Some(Self::ChannelCopyMismatch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationFollowEventsError {
    FollowLimitReached,
    EventsUnsupported,
    EventHistoryPruned,
    EventHistoryGap,
    EventTooLarge,
}
impl ErrorCode for ConversationFollowEventsError {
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
pub enum ConversationReadEarlierError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationReadEarlierError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationReadEarlierError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationWhoamiError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentOperationFailed,
}
impl ErrorCode for ConversationWhoamiError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for ConversationWhoamiError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationReadTranscriptError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentOperationFailed,
}
impl ErrorCode for ConversationReadTranscriptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for ConversationReadTranscriptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationSearchTranscriptError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentOperationFailed,
}
impl ErrorCode for ConversationSearchTranscriptError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
        }
    }
}
impl ReadBack for ConversationSearchTranscriptError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationReadAttachmentError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationClosed,
    ConversationConfigurationChanged,
    AgentOperationFailed,
    AttachmentNotFound,
    AttachmentUnavailable,
    AttachmentStorageUnavailable,
}
impl ErrorCode for ConversationReadAttachmentError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::AgentOperationFailed => "agent_operation_failed",
            Self::AttachmentNotFound => "attachment_not_found",
            Self::AttachmentUnavailable => "attachment_unavailable",
            Self::AttachmentStorageUnavailable => "attachment_storage_unavailable",
        }
    }
}
impl ReadBack for ConversationReadAttachmentError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "agent_operation_failed" => Some(Self::AgentOperationFailed),
            "attachment_not_found" => Some(Self::AttachmentNotFound),
            "attachment_unavailable" => Some(Self::AttachmentUnavailable),
            "attachment_storage_unavailable" => Some(Self::AttachmentStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationPeekError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationPeekError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationPeekError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationSetModelError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SelectionChanged,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for ConversationSetModelError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationSetModelError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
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
pub enum ConversationSwitchAgentError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    ModelChangeNotApplied,
    TurnRunning,
    ProfileNotUsable,
}
impl ErrorCode for ConversationSwitchAgentError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationSwitchAgentError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "model_change_not_applied" => Some(Self::ModelChangeNotApplied),
            "turn_running" => Some(Self::TurnRunning),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationStartFreshError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
}
impl ErrorCode for ConversationStartFreshError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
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
impl ReadBack for ConversationStartFreshError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationForkError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    ConversationCapacity,
    ConversationClosed,
    ConversationConfigurationChanged,
    AuditUnavailable,
    ContextNotRestored,
    AgentNotConfigured,
    AgentUnsupported,
    AgentUnavailable,
    AgentSignInRequired,
    AgentStartupDeadline,
    AgentExited(Option<nessa_product_values::shapes::ConversationAgentExit>),
    AgentOperationFailed,
    SandboxUnavailable,
    EnvironmentNotConfigured,
    EnvironmentUnavailable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    ApprovalModeUncertain,
    ApprovalRequestConflict,
    ModelChangeUncertain,
    SubmissionConflict,
    SubmissionUnresolved,
    ChannelNotFound,
    AppLimitReached,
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
impl ErrorCode for ConversationForkError {
    fn code(&self) -> &'static str {
        match self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::ConversationCapacity => "conversation_capacity",
            Self::ConversationClosed => "conversation_closed",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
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
            Self::ApprovalRequestConflict => "approval_request_conflict",
            Self::ModelChangeUncertain => "model_change_uncertain",
            Self::SubmissionConflict => "submission_conflict",
            Self::SubmissionUnresolved => "submission_unresolved",
            Self::ChannelNotFound => "channel_not_found",
            Self::AppLimitReached => "app_limit_reached",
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
impl ReadBack for ConversationForkError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "conversation_capacity" => Some(Self::ConversationCapacity),
            "conversation_closed" => Some(Self::ConversationClosed),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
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
            "approval_request_conflict" => Some(Self::ApprovalRequestConflict),
            "model_change_uncertain" => Some(Self::ModelChangeUncertain),
            "submission_conflict" => Some(Self::SubmissionConflict),
            "submission_unresolved" => Some(Self::SubmissionUnresolved),
            "channel_not_found" => Some(Self::ChannelNotFound),
            "app_limit_reached" => Some(Self::AppLimitReached),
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
pub enum ConversationWebhookCursorError {
    ConversationsNotConfigured,
    ConversationNotFound,
}
impl ErrorCode for ConversationWebhookCursorError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}
impl ReadBack for ConversationWebhookCursorError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationWebhookResetError {
    ConversationsNotConfigured,
    ConversationNotFound,
}
impl ErrorCode for ConversationWebhookResetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
        }
    }
}
impl ReadBack for ConversationWebhookResetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationResetSandboxError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    AgentUnsupported,
    SandboxResetDenied,
    EnvironmentNotConfigured,
    TurnRunning,
    ConversationConfigurationChanged,
}
impl ErrorCode for ConversationResetSandboxError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::AgentUnsupported => "agent_unsupported",
            Self::SandboxResetDenied => "sandbox_reset_denied",
            Self::EnvironmentNotConfigured => "environment_not_configured",
            Self::TurnRunning => "turn_running",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
        }
    }
}
impl ReadBack for ConversationResetSandboxError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "agent_unsupported" => Some(Self::AgentUnsupported),
            "sandbox_reset_denied" => Some(Self::SandboxResetDenied),
            "environment_not_configured" => Some(Self::EnvironmentNotConfigured),
            "turn_running" => Some(Self::TurnRunning),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStatusError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
}
impl ErrorCode for VoiceStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSaveKeyError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceSaveKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceForgetKeyError {
    VoiceNotConfigured,
    VaultLocked,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceForgetKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStartCallError {
    VoiceNotConfigured,
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    VaultLocked,
    VoiceKeyMissing,
    VoiceKeyRejected,
    VoiceUnreachable,
    VoiceStorageUnavailable,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceStartCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::VaultLocked => "vault_locked",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}
impl ReadBack for VoiceStartCallError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "voice_not_configured" => Some(Self::VoiceNotConfigured),
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "vault_locked" => Some(Self::VaultLocked),
            "voice_key_missing" => Some(Self::VoiceKeyMissing),
            "voice_key_rejected" => Some(Self::VoiceKeyRejected),
            "voice_unreachable" => Some(Self::VoiceUnreachable),
            "voice_storage_unavailable" => Some(Self::VoiceStorageUnavailable),
            "voice_audit_unavailable" => Some(Self::VoiceAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceReadError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
    ConversationNotFound,
    ConversationDeleted,
    DecisionNotWaiting,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}
impl ReadBack for VoiceReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "voice_not_configured" => Some(Self::VoiceNotConfigured),
            "voice_grant_unknown" => Some(Self::VoiceGrantUnknown),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "decision_not_waiting" => Some(Self::DecisionNotWaiting),
            "voice_audit_unavailable" => Some(Self::VoiceAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRenewCallError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
}
impl ErrorCode for VoiceRenewCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceEndCallError {
    VoiceNotConfigured,
    VoiceGrantUnknown,
    VoiceAuditUnavailable,
}
impl ErrorCode for VoiceEndCallError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesReadError {
    ConversationNotFound,
    ChangesUnavailable,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ChangesUnavailable => "changes_unavailable",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "changes_unavailable" => Some(Self::ChangesUnavailable),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesFileError {
    ConversationNotFound,
    ChangesUnavailable,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesFileError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ChangesUnavailable => "changes_unavailable",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesFileError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "changes_unavailable" => Some(Self::ChangesUnavailable),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesGuideReadError {
    ConversationNotFound,
    ChangesUnavailable,
    ChangesGitUnavailable,
    ChangesGitFailed,
}
impl ErrorCode for ChangesGuideReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ChangesUnavailable => "changes_unavailable",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
        }
    }
}
impl ReadBack for ChangesGuideReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "changes_unavailable" => Some(Self::ChangesUnavailable),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesGuideSetError {
    ConversationNotFound,
    ChangesUnavailable,
    ChangesGitUnavailable,
    ChangesGitFailed,
    GuideStale,
    GuideUnknownPath,
    GuideIncomplete,
    GuidePartsOutOfRange,
    GuideBadRange,
    GuideBadSequence,
    GuideTooLarge,
}
impl ErrorCode for ChangesGuideSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationNotFound => "conversation_not_found",
            Self::ChangesUnavailable => "changes_unavailable",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
            Self::GuideStale => "guide_stale",
            Self::GuideUnknownPath => "guide_unknown_path",
            Self::GuideIncomplete => "guide_incomplete",
            Self::GuidePartsOutOfRange => "guide_parts_out_of_range",
            Self::GuideBadRange => "guide_bad_range",
            Self::GuideBadSequence => "guide_bad_sequence",
            Self::GuideTooLarge => "guide_too_large",
        }
    }
}
impl ReadBack for ChangesGuideSetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "changes_unavailable" => Some(Self::ChangesUnavailable),
            "changes_git_unavailable" => Some(Self::ChangesGitUnavailable),
            "changes_git_failed" => Some(Self::ChangesGitFailed),
            "guide_stale" => Some(Self::GuideStale),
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
pub enum ConversationSetProfileError {
    ConversationsNotConfigured,
    ConversationNotFound,
    ConversationDeleted,
    CapabilitiesRefused,
    ConversationStateUnreadable,
    ConversationStorageUnavailable,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    IdempotencyConflict,
    ProfileNotUsable,
    ConversationConfigurationChanged,
    Revoked,
}
impl ErrorCode for ConversationSetProfileError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationDeleted => "conversation_deleted",
            Self::CapabilitiesRefused => "capabilities_refused",
            Self::ConversationStateUnreadable => "conversation_state_unreadable",
            Self::ConversationStorageUnavailable => "conversation_storage_unavailable",
            Self::DeferredSourceUnavailable => "deferred_source_unavailable",
            Self::DeferredSourceChanged => "deferred_source_changed",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::ProfileNotUsable => "profile_not_usable",
            Self::ConversationConfigurationChanged => "conversation_configuration_changed",
            Self::Revoked => "revoked",
        }
    }
}
impl ReadBack for ConversationSetProfileError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "conversations_not_configured" => Some(Self::ConversationsNotConfigured),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_deleted" => Some(Self::ConversationDeleted),
            "capabilities_refused" => Some(Self::CapabilitiesRefused),
            "conversation_state_unreadable" => Some(Self::ConversationStateUnreadable),
            "conversation_storage_unavailable" => Some(Self::ConversationStorageUnavailable),
            "deferred_source_unavailable" => Some(Self::DeferredSourceUnavailable),
            "deferred_source_changed" => Some(Self::DeferredSourceChanged),
            "idempotency_conflict" => Some(Self::IdempotencyConflict),
            "profile_not_usable" => Some(Self::ProfileNotUsable),
            "conversation_configuration_changed" => Some(Self::ConversationConfigurationChanged),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }
}
pub struct ConversationCreate;
impl Method for ConversationCreate {
    const NAME: &'static str = names::CONVERSATION_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationCreateParams;
    type Answer = shapes::ConversationCreateResult;
    type Error = ConversationCreateError;
}
pub struct ConversationRead;
impl Method for ConversationRead {
    const NAME: &'static str = names::CONVERSATION_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationReadParams;
    type Answer = shapes::ConversationView;
    type Error = ConversationReadError;
}
pub struct ConversationRecordsHead;
impl Method for ConversationRecordsHead {
    const NAME: &'static str = names::CONVERSATION_RECORDS_HEAD;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationRecordsHeadParams;
    type Answer = shapes::ConversationRecordsHeadResult;
    type Error = ConversationRecordsHeadError;
}
pub struct ConversationRecordsPage;
impl Method for ConversationRecordsPage {
    const NAME: &'static str = names::CONVERSATION_RECORDS_PAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationRecordsPageParams;
    type Answer = shapes::ConversationRecordsPageResult;
    type Error = ConversationRecordsPageError;
}
pub struct ConversationList;
impl Method for ConversationList {
    const NAME: &'static str = names::CONVERSATION_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationListParams;
    type Answer = shapes::ConversationListResult;
    type Error = ConversationListError;
}
pub struct ConversationObserve;
impl Method for ConversationObserve {
    const NAME: &'static str = names::CONVERSATION_OBSERVE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationObserveParams;
    type Answer = shapes::ConversationObserveResult;
    type Error = ConversationObserveError;
}
pub struct ConversationSend;
impl Method for ConversationSend {
    const NAME: &'static str = names::CONVERSATION_SEND;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationSendParams;
    type Answer = shapes::ConversationReceipt;
    type Error = ConversationSendError;
}
pub struct ConversationSteer;
impl Method for ConversationSteer {
    const NAME: &'static str = names::CONVERSATION_STEER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationSendParams;
    type Answer = shapes::ConversationReceipt;
    type Error = ConversationSteerError;
}
pub struct ConversationRemove;
impl Method for ConversationRemove {
    const NAME: &'static str = names::CONVERSATION_REMOVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationRemoveParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationRemoveError;
}
pub struct ConversationStop;
impl Method for ConversationStop {
    const NAME: &'static str = names::CONVERSATION_STOP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationStopParams;
    type Answer = shapes::ConversationCommandReceipt;
    type Error = ConversationStopError;
}
pub struct ConversationReceipt;
impl Method for ConversationReceipt {
    const NAME: &'static str = names::CONVERSATION_RECEIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationReceiptParams;
    type Answer = shapes::ConversationReceiptResult;
    type Error = ConversationReceiptError;
}
pub struct ConversationMessage;
impl Method for ConversationMessage {
    const NAME: &'static str = names::CONVERSATION_MESSAGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationMessageParams;
    type Answer = shapes::ConversationMessageReceipt;
    type Error = ConversationMessageError;
}
pub struct ConversationMessageStatus;
impl Method for ConversationMessageStatus {
    const NAME: &'static str = names::CONVERSATION_MESSAGE_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationMessageStatusParams;
    type Answer = shapes::ConversationMessageStatusResult;
    type Error = ConversationMessageStatusError;
}
pub struct ConversationAnswer;
impl Method for ConversationAnswer {
    const NAME: &'static str = names::CONVERSATION_ANSWER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationAnswerParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error =
        WithDetails<ConversationAnswerError, shapes::ConversationPermissionAnswerErrorDetails>;
}
pub struct ConversationPermissionReview;
impl Method for ConversationPermissionReview {
    const NAME: &'static str = names::CONVERSATION_PERMISSION_REVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationPermissionReviewParams;
    type Answer = shapes::ConversationPermissionReviewResult;
    type Error = ConversationPermissionReviewError;
}
pub struct ConversationQuestionReview;
impl Method for ConversationQuestionReview {
    const NAME: &'static str = names::CONVERSATION_QUESTION_REVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationQuestionReviewParams;
    type Answer = shapes::ConversationQuestionReviewResult;
    type Error = ConversationQuestionReviewError;
}
pub struct ConversationAnswerQuestion;
impl Method for ConversationAnswerQuestion {
    const NAME: &'static str = names::CONVERSATION_ANSWER_QUESTION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationAnswerQuestionParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationAnswerQuestionError;
}
pub struct ConversationCancel;
impl Method for ConversationCancel {
    const NAME: &'static str = names::CONVERSATION_CANCEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationCancelParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationCancelError;
}
pub struct ConversationClose;
impl Method for ConversationClose {
    const NAME: &'static str = names::CONVERSATION_CLOSE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationCloseParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationCloseError;
}
pub struct ConversationArchive;
impl Method for ConversationArchive {
    const NAME: &'static str = names::CONVERSATION_ARCHIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationArchiveParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationUnarchive;
impl Method for ConversationUnarchive {
    const NAME: &'static str = names::CONVERSATION_UNARCHIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationArchiveParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationRename;
impl Method for ConversationRename {
    const NAME: &'static str = names::CONVERSATION_RENAME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationRenameParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationDecisions;
impl Method for ConversationDecisions {
    const NAME: &'static str = names::CONVERSATION_DECISIONS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationDecisionsParams;
    type Answer = shapes::ConversationDecisionsResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationPauseAutoPick;
impl Method for ConversationPauseAutoPick {
    const NAME: &'static str = names::CONVERSATION_PAUSE_AUTO_PICK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationPauseAutoPickParams;
    type Answer = shapes::ConversationPauseAutoPickResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionExplain;
impl Method for DecisionExplain {
    const NAME: &'static str = names::DECISION_EXPLAIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionExplainParams;
    type Answer = shapes::DecisionExplainResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionLog;
impl Method for DecisionLog {
    const NAME: &'static str = names::DECISION_LOG;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionLogParams;
    type Answer = shapes::DecisionLogResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionOverview;
impl Method for DecisionOverview {
    const NAME: &'static str = names::DECISION_OVERVIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionOverviewParams;
    type Answer = shapes::DecisionOverviewResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionHelperSettings;
impl Method for DecisionHelperSettings {
    const NAME: &'static str = names::DECISION_HELPER_SETTINGS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionHelperSettingsParams;
    type Answer = shapes::DecisionHelperSettingsState;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionSetHelper;
impl Method for DecisionSetHelper {
    const NAME: &'static str = names::DECISION_SET_HELPER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionSetHelperParams;
    type Answer = shapes::DecisionSetHelperResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionHelperQueue;
impl Method for DecisionHelperQueue {
    const NAME: &'static str = names::DECISION_HELPER_QUEUE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionHelperQueueParams;
    type Answer = shapes::DecisionHelperQueueResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionShowAnyway;
impl Method for DecisionShowAnyway {
    const NAME: &'static str = names::DECISION_SHOW_ANYWAY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionShowAnywayParams;
    type Answer = shapes::DecisionShowAnywayResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct DecisionForgetNote;
impl Method for DecisionForgetNote {
    const NAME: &'static str = names::DECISION_FORGET_NOTE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DecisionForgetNoteParams;
    type Answer = shapes::DecisionForgetNoteResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ProjectRules;
impl Method for ProjectRules {
    const NAME: &'static str = names::PROJECT_RULES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ProjectRulesParams;
    type Answer = shapes::ProjectRulesResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct RuleChange;
impl Method for RuleChange {
    const NAME: &'static str = names::RULE_CHANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::RuleChangeParams;
    type Answer = shapes::RuleChangeResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationDelete;
impl Method for ConversationDelete {
    const NAME: &'static str = names::CONVERSATION_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Deletions;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(243000));
    type Params = shapes::ConversationDeleteParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = nessa_product_values::shapes::ConversationErrorCode;
}
pub struct ConversationReorder;
impl Method for ConversationReorder {
    const NAME: &'static str = names::CONVERSATION_REORDER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Controls;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationReorderParams;
    type Answer = shapes::ConversationReorderResult;
    type Error = ConversationReorderError;
}
pub struct AttachmentBegin;
impl Method for AttachmentBegin {
    const NAME: &'static str = names::ATTACHMENT_BEGIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::UploadBegins;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::AttachmentBeginParams;
    type Answer = shapes::AttachmentBeginResult;
    type Error = AttachmentBeginError;
}
pub struct AttachmentWrite;
impl Method for AttachmentWrite {
    const NAME: &'static str = names::ATTACHMENT_WRITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("artifacts.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(180000));
    type Params = shapes::AttachmentWriteParams;
    type Answer = shapes::AttachmentWriteResult;
    type Error = AttachmentWriteError;
}
pub struct ConversationSetApprovalMode;
impl Method for ConversationSetApprovalMode {
    const NAME: &'static str = names::CONVERSATION_SET_APPROVAL_MODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationSetApprovalModeParams;
    type Answer = shapes::ConversationSetApprovalModeResult;
    type Error = WithDetails<
        ConversationSetApprovalModeError,
        shapes::ConversationPermissionAnswerErrorDetails,
    >;
}
pub struct ConversationCatalogueHead;
impl Method for ConversationCatalogueHead {
    const NAME: &'static str = names::CONVERSATION_CATALOGUE_HEAD;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationCatalogueHeadParams;
    type Answer = shapes::ConversationCatalogueHeadResult;
    type Error = ConversationCatalogueHeadError;
}
pub struct ConversationCatalogueManifest;
impl Method for ConversationCatalogueManifest {
    const NAME: &'static str = names::CONVERSATION_CATALOGUE_MANIFEST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationCatalogueManifestParams;
    type Answer = shapes::ConversationCatalogueManifestResult;
    type Error = ConversationCatalogueManifestError;
}
pub struct ConversationCatalogueResolve;
impl Method for ConversationCatalogueResolve {
    const NAME: &'static str = names::CONVERSATION_CATALOGUE_RESOLVE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::RecordReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationCatalogueResolveParams;
    type Answer = shapes::ConversationCatalogueResolveResult;
    type Error = ConversationCatalogueResolveError;
}
pub struct ConversationFollowView;
impl Method for ConversationFollowView {
    const NAME: &'static str = names::CONVERSATION_FOLLOW_VIEW;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationFollowViewParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ConversationFollowViewError;
}
pub struct ConversationFollowList;
impl Method for ConversationFollowList {
    const NAME: &'static str = names::CONVERSATION_FOLLOW_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationFollowListParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ConversationFollowListError;
}
pub struct ConversationPermissionRules;
impl Method for ConversationPermissionRules {
    const NAME: &'static str = names::CONVERSATION_PERMISSION_RULES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationPermissionRulesParams;
    type Answer = shapes::ConversationPermissionRulesResult;
    type Error = UnlistedCode;
}
pub struct ConversationRevokePermissionRule;
impl Method for ConversationRevokePermissionRule {
    const NAME: &'static str = names::CONVERSATION_REVOKE_PERMISSION_RULE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationRevokePermissionRuleParams;
    type Answer = shapes::ConversationRevokePermissionRuleResult;
    type Error = UnlistedCode;
}
pub struct ChannelCreate;
impl Method for ChannelCreate {
    const NAME: &'static str = names::CHANNEL_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(90000));
    type Params = shapes::ChannelCreateParams;
    type Answer = shapes::ChannelCreateResult;
    type Error = ChannelCreateError;
}
pub struct ChannelList;
impl Method for ChannelList {
    const NAME: &'static str = names::CHANNEL_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelListParams;
    type Answer = shapes::ChannelListResult;
    type Error = ChannelListError;
}
pub struct ChannelSetCoordinator;
impl Method for ChannelSetCoordinator {
    const NAME: &'static str = names::CHANNEL_SET_COORDINATOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelSetCoordinatorParams;
    type Answer = shapes::ChannelSetCoordinatorResult;
    type Error = ChannelSetCoordinatorError;
}
pub struct ChannelSetDefaults;
impl Method for ChannelSetDefaults {
    const NAME: &'static str = names::CHANNEL_SET_DEFAULTS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelSetDefaultsParams;
    type Answer = shapes::ChannelSetDefaultsResult;
    type Error = ChannelSetDefaultsError;
}
pub struct ChannelSetHome;
impl Method for ChannelSetHome {
    const NAME: &'static str = names::CHANNEL_SET_HOME;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelSetHomeParams;
    type Answer = shapes::ChannelSetHomeResult;
    type Error = ChannelSetHomeError;
}
pub struct ChannelFolderPack;
impl Method for ChannelFolderPack {
    const NAME: &'static str = names::CHANNEL_FOLDER_PACK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ChannelFolderPackParams;
    type Answer = shapes::ChannelFolderPackResult;
    type Error = ChannelFolderPackError;
}
pub struct ChannelFolderRead;
impl Method for ChannelFolderRead {
    const NAME: &'static str = names::CHANNEL_FOLDER_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelFolderReadParams;
    type Answer = shapes::ChannelFolderReadResult;
    type Error = ChannelFolderReadError;
}
pub struct ChannelIcon;
impl Method for ChannelIcon {
    const NAME: &'static str = names::CHANNEL_ICON;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ChannelIconParams;
    type Answer = shapes::ChannelIconResult;
    type Error = ChannelIconError;
}
pub struct ChannelFolderSeed;
impl Method for ChannelFolderSeed {
    const NAME: &'static str = names::CHANNEL_FOLDER_SEED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::ChannelFolderSeedParams;
    type Answer = shapes::ChannelFolderSeedResult;
    type Error = ChannelFolderSeedError;
}
pub struct ReplyStyleRead;
impl Method for ReplyStyleRead {
    const NAME: &'static str = names::REPLY_STYLE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReplyStyleReadParams;
    type Answer = shapes::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct ReplyStyleSet;
impl Method for ReplyStyleSet {
    const NAME: &'static str = names::REPLY_STYLE_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ReplyStyleSetParams;
    type Answer = shapes::ReplyStyles;
    type Error = UnlistedCode;
}
pub struct ConversationFollowEvents;
impl Method for ConversationFollowEvents {
    const NAME: &'static str = names::CONVERSATION_FOLLOW_EVENTS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationFollowEventsParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = ConversationFollowEventsError;
}
pub struct ConversationReadEarlier;
impl Method for ConversationReadEarlier {
    const NAME: &'static str = names::CONVERSATION_READ_EARLIER;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationReadEarlierParams;
    type Answer = shapes::ConversationEarlier;
    type Error = ConversationReadEarlierError;
}
pub struct ConversationWhoami;
impl Method for ConversationWhoami {
    const NAME: &'static str = names::CONVERSATION_WHOAMI;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationWhoamiParams;
    type Answer = shapes::SessionIdentity;
    type Error = ConversationWhoamiError;
}
pub struct ConversationReadTranscript;
impl Method for ConversationReadTranscript {
    const NAME: &'static str = names::CONVERSATION_READ_TRANSCRIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationReadTranscriptParams;
    type Answer = shapes::TranscriptPage;
    type Error = ConversationReadTranscriptError;
}
pub struct ConversationSearchTranscript;
impl Method for ConversationSearchTranscript {
    const NAME: &'static str = names::CONVERSATION_SEARCH_TRANSCRIPT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationSearchTranscriptParams;
    type Answer = shapes::TranscriptPage;
    type Error = ConversationSearchTranscriptError;
}
pub struct ConversationReadAttachment;
impl Method for ConversationReadAttachment {
    const NAME: &'static str = names::CONVERSATION_READ_ATTACHMENT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("sessions.history");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationReadAttachmentParams;
    type Answer = shapes::TranscriptAttachmentRange;
    type Error = ConversationReadAttachmentError;
}
pub struct ConversationPeek;
impl Method for ConversationPeek {
    const NAME: &'static str = names::CONVERSATION_PEEK;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::ConversationReadParams;
    type Answer = shapes::ConversationPeekResult;
    type Error = ConversationPeekError;
}
pub struct ConversationSetModel;
impl Method for ConversationSetModel {
    const NAME: &'static str = names::CONVERSATION_SET_MODEL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationSetModelParams;
    type Answer = shapes::ConversationSetModelResult;
    type Error = WithDetails<ConversationSetModelError, shapes::ConversationSelectionErrorDetails>;
}
pub struct ConversationSwitchAgent;
impl Method for ConversationSwitchAgent {
    const NAME: &'static str = names::CONVERSATION_SWITCH_AGENT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationSwitchAgentParams;
    type Answer = shapes::ConversationSwitchAgentResult;
    type Error =
        WithDetails<ConversationSwitchAgentError, shapes::ConversationSelectionErrorDetails>;
}
pub struct ConversationStartFresh;
impl Method for ConversationStartFresh {
    const NAME: &'static str = names::CONVERSATION_START_FRESH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationStartFreshParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationStartFreshError;
}
pub struct ConversationFork;
impl Method for ConversationFork {
    const NAME: &'static str = names::CONVERSATION_FORK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationForkParams;
    type Answer = shapes::ConversationCreateResult;
    type Error = ConversationForkError;
}
pub struct ConversationWebhookCursor;
impl Method for ConversationWebhookCursor {
    const NAME: &'static str = names::CONVERSATION_WEBHOOK_CURSOR;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.manage");
    const ANSWERED_WITHIN: TimeLimit =
        TimeLimit::With(&["includeSourceHead"], Duration::from_millis(40000));
    type Params = shapes::ConversationWebhookCursorParams;
    type Answer = shapes::ConversationWebhookCursorResult;
    type Error = ConversationWebhookCursorError;
}
pub struct ConversationWebhookReset;
impl Method for ConversationWebhookReset {
    const NAME: &'static str = names::CONVERSATION_WEBHOOK_RESET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationWebhookResetParams;
    type Answer = shapes::ConversationWebhookResetResult;
    type Error = ConversationWebhookResetError;
}
pub struct ConversationResetSandbox;
impl Method for ConversationResetSandbox {
    const NAME: &'static str = names::CONVERSATION_RESET_SANDBOX;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(363000));
    type Params = shapes::ConversationResetSandboxParams;
    type Answer = shapes::ConversationResetSandboxResult;
    type Error = ConversationResetSandboxError;
}
pub struct VoiceStatus;
impl Method for VoiceStatus {
    const NAME: &'static str = names::VOICE_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceStatusError;
}
pub struct VoiceSaveKey;
impl Method for VoiceSaveKey {
    const NAME: &'static str = names::VOICE_SAVE_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceSaveKeyParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceSaveKeyError;
}
pub struct VoiceForgetKey;
impl Method for VoiceForgetKey {
    const NAME: &'static str = names::VOICE_FORGET_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::VoiceStatus;
    type Error = VoiceForgetKeyError;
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
pub struct VoiceRead;
impl Method for VoiceRead {
    const NAME: &'static str = names::VOICE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceReadParams;
    type Answer = shapes::VoiceReadResult;
    type Error = VoiceReadError;
}
pub struct VoiceRenewCall;
impl Method for VoiceRenewCall {
    const NAME: &'static str = names::VOICE_RENEW_CALL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("voice.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::VoiceCallLeaseParams;
    type Answer = shapes::VoiceCallLeaseResult;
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
pub struct ChangesRead;
impl Method for ChangesRead {
    const NAME: &'static str = names::CHANGES_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesReadParams;
    type Answer = shapes::ChangesReadResult;
    type Error = WithDetails<ChangesReadError, shapes::ChangesErrorDetails>;
}
pub struct ChangesFile;
impl Method for ChangesFile {
    const NAME: &'static str = names::CHANGES_FILE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesFileParams;
    type Answer = shapes::ChangesFileResult;
    type Error = WithDetails<ChangesFileError, shapes::ChangesErrorDetails>;
}
pub struct ChangesGuideRead;
impl Method for ChangesGuideRead {
    const NAME: &'static str = names::CHANGES_GUIDE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesGuideReadParams;
    type Answer = shapes::ChangesGuideReadResult;
    type Error = WithDetails<ChangesGuideReadError, shapes::ChangesErrorDetails>;
}
pub struct ChangesGuideSet;
impl Method for ChangesGuideSet {
    const NAME: &'static str = names::CHANGES_GUIDE_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ChangeReads;
    const GRANT: Option<&'static str> = Some("projects.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(60000));
    type Params = shapes::ChangesGuideSetParams;
    type Answer = shapes::ChangesGuideSetResult;
    type Error = WithDetails<ChangesGuideSetError, shapes::ChangesErrorDetails>;
}
pub struct ConversationSetProfile;
impl Method for ConversationSetProfile {
    const NAME: &'static str = names::CONVERSATION_SET_PROFILE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("sessions.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::ConversationSetProfileParams;
    type Answer = nessa_product_values::shapes::ConversationMutationResult;
    type Error = ConversationSetProfileError;
}
