#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const NESSA_CLOUD_STATUS: &str = "nessaCloud.status";
    pub const NESSA_CLOUD_SIGN_IN: &str = "nessaCloud.signIn";
    pub const NESSA_CLOUD_CANCEL_SIGN_IN: &str = "nessaCloud.cancelSignIn";
    pub const NESSA_CLOUD_DISCONNECT: &str = "nessaCloud.disconnect";
    pub const NESSA_CLOUD_HOOKS_LIST: &str = "nessaCloudHooks.list";
    pub const NESSA_CLOUD_HOOKS_CREATE: &str = "nessaCloudHooks.create";
    pub const NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET: &str = "nessaCloudHooks.setSigningSecret";
    pub const NESSA_CLOUD_HOOKS_REVOKE: &str = "nessaCloudHooks.revoke";
    pub const NESSA_CLOUD_HOOKS_DEAD_LETTERS: &str = "nessaCloudHooks.deadLetters";
    pub const NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER: &str = "nessaCloudHooks.dismissDeadLetter";
    pub const DOC_JOIN: &str = "doc.join";
    pub const DOC_KEEP: &str = "doc.keep";
    pub const DOC_PERSON_KEY: &str = "doc.personKey";
    pub const DOC_PART: &str = "doc.part";
    pub const DOC_CHANGE: &str = "doc.change";
    pub const DOC_PRESENCE: &str = "doc.presence";
    pub const DOC_DONE: &str = "doc.done";
    pub const DOC_LEAVE: &str = "doc.leave";
    pub const PAGE_LIST: &str = "page.list";
    pub const PAGE_FIND: &str = "page.find";
    pub const PAGE_READ: &str = "page.read";
    pub const PAGE_RELEASES: &str = "page.releases";
    pub const PAGE_SAVES: &str = "page.saves";
    pub const PAGE_VISITS: &str = "page.visits";
    pub const PAGE_PUBLISH: &str = "page.publish";
    pub const PAGE_RESTORE: &str = "page.restore";
    pub const PAGE_RESTORE_SAVE: &str = "page.restoreSave";
    pub const PAGE_SET_ACCESS: &str = "page.setAccess";
    pub const PAGE_REPLACE_LINK: &str = "page.replaceLink";
    pub const PAGE_SET_OPTIONS: &str = "page.setOptions";
    pub const PAGE_SET_LIVE: &str = "page.setLive";
    pub const PAGE_SET_SERVER_UNLOCK: &str = "page.setServerUnlock";
    pub const PAGE_TAKE_DOWN: &str = "page.takeDown";
    pub const PAGE_DELETE: &str = "page.delete";
    pub const PAGE_INVITE: &str = "page.invite";
    pub const PAGE_SET_ROLE: &str = "page.setRole";
    pub const PAGE_REMOVE_PERSON: &str = "page.removePerson";
    pub const PAGE_PUBLISH_DRAFT: &str = "page.publishDraft";
    pub const PAGE_CLOSE_DRAFT: &str = "page.closeDraft";
    pub const PAGE_PEOPLE: &str = "page.people";
    pub const PAGE_COPY: &str = "page.copy";
    pub const PAGE_CHECK_OUT: &str = "page.checkOut";
    pub const PAGE_STANDING: &str = "page.standing";
    pub const COPIES_STATUS: &str = "copies.status";
    pub const COPIES_SET: &str = "copies.set";
    pub const COPIES_SET_ARTIFACT: &str = "copies.setArtifact";
    pub const COPIES_COMPUTERS: &str = "copies.computers";
    pub const COPIES_LIST: &str = "copies.list";
    pub const COPIES_FIND: &str = "copies.find";
    pub const COPIES_READ: &str = "copies.read";
    pub const ACCOUNT_KEY_STATUS: &str = "accountKey.status";
    pub const ACCOUNT_KEY_CREATE: &str = "accountKey.create";
    pub const ACCOUNT_KEY_REQUEST_APPROVAL: &str = "accountKey.requestApproval";
    pub const ACCOUNT_KEY_CONFIRM_REQUEST: &str = "accountKey.confirmRequest";
    pub const ACCOUNT_KEY_CANCEL_REQUEST: &str = "accountKey.cancelRequest";
    pub const ACCOUNT_KEY_APPROVALS: &str = "accountKey.approvals";
    pub const ACCOUNT_KEY_APPROVE: &str = "accountKey.approve";
    pub const ACCOUNT_KEY_DENY: &str = "accountKey.deny";
    pub const ACCOUNT_KEY_RECOVER: &str = "accountKey.recover";
    pub const ACCOUNT_KEY_DEVICES: &str = "accountKey.devices";
    pub const ACCOUNT_KEY_REMOVE_DEVICE: &str = "accountKey.removeDevice";
    pub const ACCOUNT_KEY_SIGN_OUT_DEVICE: &str = "accountKey.signOutDevice";
    pub const ACCOUNT_KEY_REPLACE_CODE: &str = "accountKey.replaceCode";
    pub const ACCOUNT_KEY_ACCEPT_REPLACED: &str = "accountKey.acceptReplaced";
    pub const ACCOUNT_KEY_SET_SERVER_ACCESS: &str = "accountKey.setServerAccess";
    pub const ACCOUNT_KEY_UNLOCKS: &str = "accountKey.unlocks";
    pub const NESSA_CLOUD_USAGE: &str = "nessaCloud.usage";
    pub const ALL: &[&str] = &[
        NESSA_CLOUD_STATUS,
        NESSA_CLOUD_SIGN_IN,
        NESSA_CLOUD_CANCEL_SIGN_IN,
        NESSA_CLOUD_DISCONNECT,
        NESSA_CLOUD_HOOKS_LIST,
        NESSA_CLOUD_HOOKS_CREATE,
        NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET,
        NESSA_CLOUD_HOOKS_REVOKE,
        NESSA_CLOUD_HOOKS_DEAD_LETTERS,
        NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER,
        DOC_JOIN,
        DOC_KEEP,
        DOC_PERSON_KEY,
        DOC_PART,
        DOC_CHANGE,
        DOC_PRESENCE,
        DOC_DONE,
        DOC_LEAVE,
        PAGE_LIST,
        PAGE_FIND,
        PAGE_READ,
        PAGE_RELEASES,
        PAGE_SAVES,
        PAGE_VISITS,
        PAGE_PUBLISH,
        PAGE_RESTORE,
        PAGE_RESTORE_SAVE,
        PAGE_SET_ACCESS,
        PAGE_REPLACE_LINK,
        PAGE_SET_OPTIONS,
        PAGE_SET_LIVE,
        PAGE_SET_SERVER_UNLOCK,
        PAGE_TAKE_DOWN,
        PAGE_DELETE,
        PAGE_INVITE,
        PAGE_SET_ROLE,
        PAGE_REMOVE_PERSON,
        PAGE_PUBLISH_DRAFT,
        PAGE_CLOSE_DRAFT,
        PAGE_PEOPLE,
        PAGE_COPY,
        PAGE_CHECK_OUT,
        PAGE_STANDING,
        COPIES_STATUS,
        COPIES_SET,
        COPIES_SET_ARTIFACT,
        COPIES_COMPUTERS,
        COPIES_LIST,
        COPIES_FIND,
        COPIES_READ,
        ACCOUNT_KEY_STATUS,
        ACCOUNT_KEY_CREATE,
        ACCOUNT_KEY_REQUEST_APPROVAL,
        ACCOUNT_KEY_CONFIRM_REQUEST,
        ACCOUNT_KEY_CANCEL_REQUEST,
        ACCOUNT_KEY_APPROVALS,
        ACCOUNT_KEY_APPROVE,
        ACCOUNT_KEY_DENY,
        ACCOUNT_KEY_RECOVER,
        ACCOUNT_KEY_DEVICES,
        ACCOUNT_KEY_REMOVE_DEVICE,
        ACCOUNT_KEY_SIGN_OUT_DEVICE,
        ACCOUNT_KEY_REPLACE_CODE,
        ACCOUNT_KEY_ACCEPT_REPLACED,
        ACCOUNT_KEY_SET_SERVER_ACCESS,
        ACCOUNT_KEY_UNLOCKS,
        NESSA_CLOUD_USAGE,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudStatusError {
    VaultLocked,
    NessaCloudNotConfigured,
    NessaCloudStorageUnavailable,
}
impl ErrorCode for NessaCloudStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
        }
    }
}
impl ReadBack for NessaCloudStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudSignInError {
    VaultLocked,
    NessaCloudNotConfigured,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
    NessaCloudCallbackUnavailable,
}
impl ErrorCode for NessaCloudSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::NessaCloudCallbackUnavailable => "nessa_cloud_callback_unavailable",
        }
    }
}
impl ReadBack for NessaCloudSignInError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            "nessa_cloud_callback_unavailable" => Some(Self::NessaCloudCallbackUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudCancelSignInError {
    VaultLocked,
    NessaCloudNotConfigured,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
}
impl ErrorCode for NessaCloudCancelSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
impl ReadBack for NessaCloudCancelSignInError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudDisconnectError {
    VaultLocked,
    NessaCloudNotConfigured,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
}
impl ErrorCode for NessaCloudDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
impl ReadBack for NessaCloudDisconnectError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksListError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
}
impl ErrorCode for NessaCloudHooksListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
        }
    }
}
impl ReadBack for NessaCloudHooksListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksCreateError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
    HookLimitReached,
    ConversationNotFound,
    ConversationForbidden,
    WebhooksPaused,
}
impl ErrorCode for NessaCloudHooksCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationForbidden => "conversation_forbidden",
            Self::WebhooksPaused => "webhooks_paused",
        }
    }
}
impl ReadBack for NessaCloudHooksCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "conversation_not_found" => Some(Self::ConversationNotFound),
            "conversation_forbidden" => Some(Self::ConversationForbidden),
            "webhooks_paused" => Some(Self::WebhooksPaused),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksSetSigningSecretError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
    HookLimitReached,
    HookNotFound,
}
impl ErrorCode for NessaCloudHooksSetSigningSecretError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
        }
    }
}
impl ReadBack for NessaCloudHooksSetSigningSecretError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "hook_not_found" => Some(Self::HookNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksRevokeError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
    HookLimitReached,
    HookNotFound,
    WebhooksPaused,
}
impl ErrorCode for NessaCloudHooksRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
            Self::WebhooksPaused => "webhooks_paused",
        }
    }
}
impl ReadBack for NessaCloudHooksRevokeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "hook_not_found" => Some(Self::HookNotFound),
            "webhooks_paused" => Some(Self::WebhooksPaused),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksDeadLettersError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
}
impl ErrorCode for NessaCloudHooksDeadLettersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
        }
    }
}
impl ReadBack for NessaCloudHooksDeadLettersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudHooksDismissDeadLetterError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    NessaCloudStorageUnavailable,
    NessaCloudAuditUnavailable,
    DeadLetterNotFound,
}
impl ErrorCode for NessaCloudHooksDismissDeadLetterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::DeadLetterNotFound => "dead_letter_not_found",
        }
    }
}
impl ReadBack for NessaCloudHooksDismissDeadLetterError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "nessa_cloud_storage_unavailable" => Some(Self::NessaCloudStorageUnavailable),
            "nessa_cloud_audit_unavailable" => Some(Self::NessaCloudAuditUnavailable),
            "dead_letter_not_found" => Some(Self::DeadLetterNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocJoinError {
    NotAvailableYet,
    ArtifactNotFound,
    NotADocument,
    MissingChanges,
    InvalidChange,
    TooLarge,
    LiveFull,
    LiveEnded,
    VersionCap,
}
impl ErrorCode for DocJoinError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
        }
    }
}
impl ReadBack for DocJoinError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_a_document" => Some(Self::NotADocument),
            "missing_changes" => Some(Self::MissingChanges),
            "invalid_change" => Some(Self::InvalidChange),
            "too_large" => Some(Self::TooLarge),
            "live_full" => Some(Self::LiveFull),
            "live_ended" => Some(Self::LiveEnded),
            "version_cap" => Some(Self::VersionCap),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocKeepError {
    NotAvailableYet,
    ArtifactNotFound,
    NotADocument,
    TooLarge,
    LiveFull,
    LiveEnded,
    VersionCap,
}
impl ErrorCode for DocKeepError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
        }
    }
}
impl ReadBack for DocKeepError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_a_document" => Some(Self::NotADocument),
            "too_large" => Some(Self::TooLarge),
            "live_full" => Some(Self::LiveFull),
            "live_ended" => Some(Self::LiveEnded),
            "version_cap" => Some(Self::VersionCap),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocPersonKeyError {
    NotAvailableYet,
}
impl ErrorCode for DocPersonKeyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
        }
    }
}
impl ReadBack for DocPersonKeyError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocPartError {
    NotAvailableYet,
    LiveEnded,
}
impl ErrorCode for DocPartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::LiveEnded => "live_ended",
        }
    }
}
impl ReadBack for DocPartError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "live_ended" => Some(Self::LiveEnded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocChangeError {
    NotAvailableYet,
    ArtifactNotFound,
    ReadOnly,
    MissingChanges,
    InvalidChange,
    TooLarge,
    LiveFull,
    LiveEnded,
    VersionCap,
}
impl ErrorCode for DocChangeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReadOnly => "read_only",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
        }
    }
}
impl ReadBack for DocChangeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "missing_changes" => Some(Self::MissingChanges),
            "invalid_change" => Some(Self::InvalidChange),
            "too_large" => Some(Self::TooLarge),
            "live_full" => Some(Self::LiveFull),
            "live_ended" => Some(Self::LiveEnded),
            "version_cap" => Some(Self::VersionCap),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocPresenceError {
    NotAvailableYet,
    ArtifactNotFound,
    ReadOnly,
    TooLarge,
    LiveFull,
    LiveEnded,
}
impl ErrorCode for DocPresenceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReadOnly => "read_only",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
        }
    }
}
impl ReadBack for DocPresenceError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "too_large" => Some(Self::TooLarge),
            "live_full" => Some(Self::LiveFull),
            "live_ended" => Some(Self::LiveEnded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocDoneError {
    NotAvailableYet,
    ArtifactNotFound,
    ReadOnly,
    TooLarge,
    LiveEnded,
    VersionCap,
}
impl ErrorCode for DocDoneError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReadOnly => "read_only",
            Self::TooLarge => "too_large",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
        }
    }
}
impl ReadBack for DocDoneError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "too_large" => Some(Self::TooLarge),
            "live_ended" => Some(Self::LiveEnded),
            "version_cap" => Some(Self::VersionCap),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocLeaveError {
    NotAvailableYet,
}
impl ErrorCode for DocLeaveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
        }
    }
}
impl ReadBack for DocLeaveError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageListError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
}
impl ErrorCode for PageListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
        }
    }
}
impl ReadBack for PageListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFindError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
    ArtifactNotFound,
}
impl ErrorCode for PageFindError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}
impl ReadBack for PageFindError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageReadError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
}
impl ErrorCode for PageReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
        }
    }
}
impl ReadBack for PageReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageReleasesError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
}
impl ErrorCode for PageReleasesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
        }
    }
}
impl ReadBack for PageReleasesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSavesError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
    SaveNotFound,
}
impl ErrorCode for PageSavesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::SaveNotFound => "save_not_found",
        }
    }
}
impl ReadBack for PageSavesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "save_not_found" => Some(Self::SaveNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageVisitsError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
}
impl ErrorCode for PageVisitsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
        }
    }
}
impl ReadBack for PageVisitsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagePublishError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    ReleaseNotFound,
    UsernameNeeded,
    AddressTaken,
    SharedContentStays,
    AlreadyPublished(Option<shapes::PageChangedDetails>),
}
impl ErrorCode for PagePublishError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::ReleaseNotFound => "release_not_found",
            Self::UsernameNeeded => "username_needed",
            Self::AddressTaken => "address_taken",
            Self::SharedContentStays => "shared_content_stays",
            Self::AlreadyPublished(_) => "already_published",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            Self::AlreadyPublished(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagePublishError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "username_needed" => Some(Self::UsernameNeeded),
            "address_taken" => Some(Self::AddressTaken),
            "shared_content_stays" => Some(Self::SharedContentStays),
            "already_published" => Some(Self::AlreadyPublished(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageRestoreError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    ReleaseNotFound,
    SharedContentStays,
    NotLive,
}
impl ErrorCode for PageRestoreError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::ReleaseNotFound => "release_not_found",
            Self::SharedContentStays => "shared_content_stays",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageRestoreError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "shared_content_stays" => Some(Self::SharedContentStays),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageRestoreSaveError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    SaveNotFound,
}
impl ErrorCode for PageRestoreSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SaveNotFound => "save_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageRestoreSaveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "save_not_found" => Some(Self::SaveNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSetAccessError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    ReleaseNotFound,
    UsernameNeeded,
    AddressTaken,
    SharedContentStays,
    NotLive,
}
impl ErrorCode for PageSetAccessError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::ReleaseNotFound => "release_not_found",
            Self::UsernameNeeded => "username_needed",
            Self::AddressTaken => "address_taken",
            Self::SharedContentStays => "shared_content_stays",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageSetAccessError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "username_needed" => Some(Self::UsernameNeeded),
            "address_taken" => Some(Self::AddressTaken),
            "shared_content_stays" => Some(Self::SharedContentStays),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageReplaceLinkError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    NotLive,
}
impl ErrorCode for PageReplaceLinkError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageReplaceLinkError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSetOptionsError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    SharedContentStays,
}
impl ErrorCode for PageSetOptionsError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::SharedContentStays => "shared_content_stays",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageSetOptionsError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "shared_content_stays" => Some(Self::SharedContentStays),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSetLiveError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    ArtifactNotFound,
}
impl ErrorCode for PageSetLiveError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageSetLiveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSetServerUnlockError {
    NotAvailableYet,
}
impl ErrorCode for PageSetServerUnlockError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
        }
    }
}
impl ReadBack for PageSetServerUnlockError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageTakeDownError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    NotLive,
}
impl ErrorCode for PageTakeDownError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageTakeDownError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageDeleteError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
}
impl ErrorCode for PageDeleteError {
    fn code(&self) -> &'static str {
        match self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageDeleteError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageInviteError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    PersonNotFound,
    AlreadyInvited,
}
impl ErrorCode for PageInviteError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::AlreadyInvited => "already_invited",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageInviteError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "person_not_found" => Some(Self::PersonNotFound),
            "already_invited" => Some(Self::AlreadyInvited),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSetRoleError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    PersonNotFound,
}
impl ErrorCode for PageSetRoleError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::PersonNotFound => "person_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageSetRoleError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "person_not_found" => Some(Self::PersonNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageRemovePersonError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    PersonNotFound,
}
impl ErrorCode for PageRemovePersonError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::PersonNotFound => "person_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageRemovePersonError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "person_not_found" => Some(Self::PersonNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagePublishDraftError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    DraftNotFound,
    ReleaseNotFound,
    PersonNotFound,
}
impl ErrorCode for PagePublishDraftError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::DraftNotFound => "draft_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::PersonNotFound => "person_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagePublishDraftError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "draft_not_found" => Some(Self::DraftNotFound),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "person_not_found" => Some(Self::PersonNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageCloseDraftError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    DraftNotFound,
    ReleaseNotFound,
}
impl ErrorCode for PageCloseDraftError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::DraftNotFound => "draft_not_found",
            Self::ReleaseNotFound => "release_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageCloseDraftError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "draft_not_found" => Some(Self::DraftNotFound),
            "release_not_found" => Some(Self::ReleaseNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagePeopleError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
}
impl ErrorCode for PagePeopleError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
        }
    }
}
impl ReadBack for PagePeopleError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageCopyError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    FolderNotFound,
    ProjectNotFound,
    LibraryLimitReached,
    VersionCap,
    ReleaseNotFound,
    CopiesOff,
}
impl ErrorCode for PageCopyError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionCap => "version_cap",
            Self::ReleaseNotFound => "release_not_found",
            Self::CopiesOff => "copies_off",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageCopyError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "folder_not_found" => Some(Self::FolderNotFound),
            "project_not_found" => Some(Self::ProjectNotFound),
            "library_limit_reached" => Some(Self::LibraryLimitReached),
            "version_cap" => Some(Self::VersionCap),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "copies_off" => Some(Self::CopiesOff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageCheckOutError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    StaleChange(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    RequestConflict,
    PublishUnconfirmed,
    PageStorageUnavailable,
    PageAuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    FolderNotFound,
    ProjectNotFound,
    LibraryLimitReached,
    VersionCap,
    UnpublishedVersions,
    ReleaseNotFound,
    CopiesOff,
}
impl ErrorCode for PageCheckOutError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::StaleChange(_) => "stale_change",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::RequestConflict => "request_conflict",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionCap => "version_cap",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::ReleaseNotFound => "release_not_found",
            Self::CopiesOff => "copies_off",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageCheckOutError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "access_changed" => Some(Self::AccessChanged),
            "page_limit_reached" => Some(Self::PageLimitReached(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "publishing_paused" => Some(Self::PublishingPaused(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            "page_stopped" => Some(Self::PageStopped),
            "request_conflict" => Some(Self::RequestConflict),
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "page_audit_unavailable" => Some(Self::PageAuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "folder_not_found" => Some(Self::FolderNotFound),
            "project_not_found" => Some(Self::ProjectNotFound),
            "library_limit_reached" => Some(Self::LibraryLimitReached),
            "version_cap" => Some(Self::VersionCap),
            "unpublished_versions" => Some(Self::UnpublishedVersions),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "copies_off" => Some(Self::CopiesOff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageStandingError {
    NotAvailableYet,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    PageNotFound,
    NotAllowed,
    PageStorageUnavailable,
    ArtifactNotFound,
    ReleaseNotFound,
    StaleChange(Option<shapes::PageChangedDetails>),
}
impl ErrorCode for PageStandingError {
    fn code(&self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::PageNotFound => "page_not_found",
            Self::NotAllowed => "not_allowed",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::StaleChange(_) => "stale_change",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::StaleChange(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PageStandingError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "page_not_found" => Some(Self::PageNotFound),
            "not_allowed" => Some(Self::NotAllowed),
            "page_storage_unavailable" => Some(Self::PageStorageUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "stale_change" => Some(Self::StaleChange(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesStatusError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesSetError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    RequestConflict,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::RequestConflict => "request_conflict",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesSetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "request_conflict" => Some(Self::RequestConflict),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesSetArtifactError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotCopyable,
    RequestConflict,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesSetArtifactError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotCopyable => "not_copyable",
            Self::RequestConflict => "request_conflict",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesSetArtifactError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_copyable" => Some(Self::NotCopyable),
            "request_conflict" => Some(Self::RequestConflict),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesComputersError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesComputersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesComputersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesListError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    ComputerNotFound,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "computer_not_found" => Some(Self::ComputerNotFound),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesFindError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesFindError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesFindError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesReadError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    ComputerNotFound,
    CopyNotFound,
    CopyUnreadable,
    CopiesStorageUnavailable,
}
impl ErrorCode for CopiesReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopyNotFound => "copy_not_found",
            Self::CopyUnreadable => "copy_unreadable",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
        }
    }
}
impl ReadBack for CopiesReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "computer_not_found" => Some(Self::ComputerNotFound),
            "copy_not_found" => Some(Self::CopyNotFound),
            "copy_unreadable" => Some(Self::CopyUnreadable),
            "copies_storage_unavailable" => Some(Self::CopiesStorageUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyStatusError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
}
impl ErrorCode for AccountKeyStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyCreateError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    AccountKeyExists,
    RecoveryCodeMissing,
}
impl ErrorCode for AccountKeyCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::RecoveryCodeMissing => "recovery_code_missing",
        }
    }
}
impl ReadBack for AccountKeyCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRequestApprovalError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    AccountKeyExists,
    ApprovalNotFound,
}
impl ErrorCode for AccountKeyRequestApprovalError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::ApprovalNotFound => "approval_not_found",
        }
    }
}
impl ReadBack for AccountKeyRequestApprovalError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyConfirmRequestError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    ApprovalNotFound,
    ApprovalNumberWrong,
}
impl ErrorCode for AccountKeyConfirmRequestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
        }
    }
}
impl ReadBack for AccountKeyConfirmRequestError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "approval_number_wrong" => Some(Self::ApprovalNumberWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyCancelRequestError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    ApprovalNotFound,
}
impl ErrorCode for AccountKeyCancelRequestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
        }
    }
}
impl ReadBack for AccountKeyCancelRequestError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyApprovalsError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
}
impl ErrorCode for AccountKeyApprovalsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyApprovalsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyApproveError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    ApprovalNotFound,
    ApprovalNumberWrong,
    RecoveryCodeNeeded,
}
impl ErrorCode for AccountKeyApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
        }
    }
}
impl ReadBack for AccountKeyApproveError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "approval_number_wrong" => Some(Self::ApprovalNumberWrong),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyDenyError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    ApprovalNotFound,
    RecoveryCodeNeeded,
}
impl ErrorCode for AccountKeyDenyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
        }
    }
}
impl ReadBack for AccountKeyDenyError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRecoverError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    AccountKeyExists,
    RecoveryCodeMissing,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyRecoverError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
        }
    }
}
impl ReadBack for AccountKeyRecoverError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "recovery_code_wrong" => Some(Self::RecoveryCodeWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyDevicesError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
}
impl ErrorCode for AccountKeyDevicesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyDevicesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRemoveDeviceError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    DeviceNotFound,
    LastDevice,
    RecoveryCodeMissing,
    RecoveryCodeNeeded,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyRemoveDeviceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::DeviceNotFound => "device_not_found",
            Self::LastDevice => "last_device",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
        }
    }
}
impl ReadBack for AccountKeyRemoveDeviceError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "device_not_found" => Some(Self::DeviceNotFound),
            "last_device" => Some(Self::LastDevice),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            "recovery_code_wrong" => Some(Self::RecoveryCodeWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeySignOutDeviceError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
}
impl ErrorCode for AccountKeySignOutDeviceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeySignOutDeviceError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyReplaceCodeError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    RecoveryCodeMissing,
    RecoveryCodeNeeded,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyReplaceCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
        }
    }
}
impl ReadBack for AccountKeyReplaceCodeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            "recovery_code_wrong" => Some(Self::RecoveryCodeWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyAcceptReplacedError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    AccountKeyExists,
}
impl ErrorCode for AccountKeyAcceptReplacedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
        }
    }
}
impl ReadBack for AccountKeyAcceptReplacedError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeySetServerAccessError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
    AccountKeyMissing,
    AccountKeyReplaced,
    RequestConflict,
    AccountKeyStorageUnavailable,
    AccountKeyAuditUnavailable,
    NotConfirmed,
    RecoveryCodeMissing,
}
impl ErrorCode for AccountKeySetServerAccessError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
            Self::NotConfirmed => "not_confirmed",
            Self::RecoveryCodeMissing => "recovery_code_missing",
        }
    }
}
impl ReadBack for AccountKeySetServerAccessError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "request_conflict" => Some(Self::RequestConflict),
            "account_key_storage_unavailable" => Some(Self::AccountKeyStorageUnavailable),
            "account_key_audit_unavailable" => Some(Self::AccountKeyAuditUnavailable),
            "not_confirmed" => Some(Self::NotConfirmed),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyUnlocksError {
    NotAvailableYet,
}
impl ErrorCode for AccountKeyUnlocksError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NotAvailableYet => "not_available_yet",
        }
    }
}
impl ReadBack for AccountKeyUnlocksError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "not_available_yet" => Some(Self::NotAvailableYet),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NessaCloudUsageError {
    NessaCloudNotConfigured,
    VaultLocked,
    NessaCloudNotConnected,
    NessaCloudUpstreamUnavailable,
}
impl ErrorCode for NessaCloudUsageError {
    fn code(&self) -> &'static str {
        match *self {
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
        }
    }
}
impl ReadBack for NessaCloudUsageError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "nessa_cloud_not_configured" => Some(Self::NessaCloudNotConfigured),
            "vault_locked" => Some(Self::VaultLocked),
            "nessa_cloud_not_connected" => Some(Self::NessaCloudNotConnected),
            "nessa_cloud_upstream_unavailable" => Some(Self::NessaCloudUpstreamUnavailable),
            _ => None,
        }
    }
}
pub struct NessaCloudStatus;
impl Method for NessaCloudStatus {
    const NAME: &'static str = names::NESSA_CLOUD_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = NessaCloudStatusError;
}
pub struct NessaCloudSignIn;
impl Method for NessaCloudSignIn {
    const NAME: &'static str = names::NESSA_CLOUD_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = NessaCloudSignInError;
}
pub struct NessaCloudCancelSignIn;
impl Method for NessaCloudCancelSignIn {
    const NAME: &'static str = names::NESSA_CLOUD_CANCEL_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = NessaCloudCancelSignInError;
}
pub struct NessaCloudDisconnect;
impl Method for NessaCloudDisconnect {
    const NAME: &'static str = names::NESSA_CLOUD_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = NessaCloudDisconnectError;
}
pub struct NessaCloudHooksList;
impl Method for NessaCloudHooksList {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = NessaCloudHooksListError;
}
pub struct NessaCloudHooksCreate;
impl Method for NessaCloudHooksCreate {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookCreateParams;
    type Answer = shapes::NessaCloudHookCreateResult;
    type Error = NessaCloudHooksCreateError;
}
pub struct NessaCloudHooksSetSigningSecret;
impl Method for NessaCloudHooksSetSigningSecret {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_SET_SIGNING_SECRET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookSetSigningSecretParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = NessaCloudHooksSetSigningSecretError;
}
pub struct NessaCloudHooksRevoke;
impl Method for NessaCloudHooksRevoke {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudHookRevokeParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = NessaCloudHooksRevokeError;
}
pub struct NessaCloudHooksDeadLetters;
impl Method for NessaCloudHooksDeadLetters {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_DEAD_LETTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = NessaCloudHooksDeadLettersError;
}
pub struct NessaCloudHooksDismissDeadLetter;
impl Method for NessaCloudHooksDismissDeadLetter {
    const NAME: &'static str = names::NESSA_CLOUD_HOOKS_DISMISS_DEAD_LETTER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::NessaCloudDismissDeadLetterParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = NessaCloudHooksDismissDeadLetterError;
}
pub struct DocJoin;
impl Method for DocJoin {
    const NAME: &'static str = names::DOC_JOIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocJoinParams;
    type Answer = shapes::DocJoinResult;
    type Error = DocJoinError;
}
pub struct DocKeep;
impl Method for DocKeep {
    const NAME: &'static str = names::DOC_KEEP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocKeepParams;
    type Answer = shapes::DocKeepResult;
    type Error = DocKeepError;
}
pub struct DocPersonKey;
impl Method for DocPersonKey {
    const NAME: &'static str = names::DOC_PERSON_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::DocPersonKeyResult;
    type Error = DocPersonKeyError;
}
pub struct DocPart;
impl Method for DocPart {
    const NAME: &'static str = names::DOC_PART;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocPartParams;
    type Answer = shapes::DocPartResult;
    type Error = DocPartError;
}
pub struct DocChange;
impl Method for DocChange {
    const NAME: &'static str = names::DOC_CHANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocChangeParams;
    type Answer = shapes::DocChangeResult;
    type Error = DocChangeError;
}
pub struct DocPresence;
impl Method for DocPresence {
    const NAME: &'static str = names::DOC_PRESENCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocPresenceParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = DocPresenceError;
}
pub struct DocDone;
impl Method for DocDone {
    const NAME: &'static str = names::DOC_DONE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocDoneParams;
    type Answer = shapes::DocDoneResult;
    type Error = DocDoneError;
}
pub struct DocLeave;
impl Method for DocLeave {
    const NAME: &'static str = names::DOC_LEAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocLeaveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = DocLeaveError;
}
pub struct PageList;
impl Method for PageList {
    const NAME: &'static str = names::PAGE_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageListParams;
    type Answer = shapes::PageListResult;
    type Error = PageListError;
}
pub struct PageFind;
impl Method for PageFind {
    const NAME: &'static str = names::PAGE_FIND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageFindParams;
    type Answer = shapes::PageFindResult;
    type Error = PageFindError;
}
pub struct PageRead;
impl Method for PageRead {
    const NAME: &'static str = names::PAGE_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReadParams;
    type Answer = shapes::PageResult;
    type Error = PageReadError;
}
pub struct PageReleases;
impl Method for PageReleases {
    const NAME: &'static str = names::PAGE_RELEASES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReleasesParams;
    type Answer = shapes::PageReleasesResult;
    type Error = PageReleasesError;
}
pub struct PageSaves;
impl Method for PageSaves {
    const NAME: &'static str = names::PAGE_SAVES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSavesParams;
    type Answer = shapes::PageSavesResult;
    type Error = PageSavesError;
}
pub struct PageVisits;
impl Method for PageVisits {
    const NAME: &'static str = names::PAGE_VISITS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageVisitsParams;
    type Answer = shapes::PageVisitsResult;
    type Error = PageVisitsError;
}
pub struct PagePublish;
impl Method for PagePublish {
    const NAME: &'static str = names::PAGE_PUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagePublishParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagePublishError;
}
pub struct PageRestore;
impl Method for PageRestore {
    const NAME: &'static str = names::PAGE_RESTORE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRestoreParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageRestoreError;
}
pub struct PageRestoreSave;
impl Method for PageRestoreSave {
    const NAME: &'static str = names::PAGE_RESTORE_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRestoreSaveParams;
    type Answer = shapes::PageRestoreSaveResult;
    type Error = PageRestoreSaveError;
}
pub struct PageSetAccess;
impl Method for PageSetAccess {
    const NAME: &'static str = names::PAGE_SET_ACCESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageSetAccessParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageSetAccessError;
}
pub struct PageReplaceLink;
impl Method for PageReplaceLink {
    const NAME: &'static str = names::PAGE_REPLACE_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageReplaceLinkParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageReplaceLinkError;
}
pub struct PageSetOptions;
impl Method for PageSetOptions {
    const NAME: &'static str = names::PAGE_SET_OPTIONS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetOptionsParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageSetOptionsError;
}
pub struct PageSetLive;
impl Method for PageSetLive {
    const NAME: &'static str = names::PAGE_SET_LIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetLiveParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageSetLiveError;
}
pub struct PageSetServerUnlock;
impl Method for PageSetServerUnlock {
    const NAME: &'static str = names::PAGE_SET_SERVER_UNLOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetServerUnlockParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageSetServerUnlockError;
}
pub struct PageTakeDown;
impl Method for PageTakeDown {
    const NAME: &'static str = names::PAGE_TAKE_DOWN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageTakeDownParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageTakeDownError;
}
pub struct PageDelete;
impl Method for PageDelete {
    const NAME: &'static str = names::PAGE_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageDeleteParams;
    type Answer = shapes::PageDeleteResult;
    type Error = PageDeleteError;
}
pub struct PageInvite;
impl Method for PageInvite {
    const NAME: &'static str = names::PAGE_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageInviteParams;
    type Answer = shapes::PagePersonResult;
    type Error = PageInviteError;
}
pub struct PageSetRole;
impl Method for PageSetRole {
    const NAME: &'static str = names::PAGE_SET_ROLE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageSetRoleParams;
    type Answer = shapes::PagePersonResult;
    type Error = PageSetRoleError;
}
pub struct PageRemovePerson;
impl Method for PageRemovePerson {
    const NAME: &'static str = names::PAGE_REMOVE_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageRemovePersonParams;
    type Answer = shapes::PageRemovePersonResult;
    type Error = PageRemovePersonError;
}
pub struct PagePublishDraft;
impl Method for PagePublishDraft {
    const NAME: &'static str = names::PAGE_PUBLISH_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagePublishDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagePublishDraftError;
}
pub struct PageCloseDraft;
impl Method for PageCloseDraft {
    const NAME: &'static str = names::PAGE_CLOSE_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageCloseDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = PageCloseDraftError;
}
pub struct PagePeople;
impl Method for PagePeople {
    const NAME: &'static str = names::PAGE_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagePeopleParams;
    type Answer = shapes::PagePeopleResult;
    type Error = PagePeopleError;
}
pub struct PageCopy;
impl Method for PageCopy {
    const NAME: &'static str = names::PAGE_COPY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageCopyParams;
    type Answer = shapes::PageArtifactResult;
    type Error = PageCopyError;
}
pub struct PageCheckOut;
impl Method for PageCheckOut {
    const NAME: &'static str = names::PAGE_CHECK_OUT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PageCheckOutParams;
    type Answer = shapes::PageArtifactResult;
    type Error = PageCheckOutError;
}
pub struct PageStanding;
impl Method for PageStanding {
    const NAME: &'static str = names::PAGE_STANDING;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PageStandingParams;
    type Answer = shapes::PageStandingResult;
    type Error = PageStandingError;
}
pub struct CopiesStatus;
impl Method for CopiesStatus {
    const NAME: &'static str = names::COPIES_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CopiesStatus;
    type Error = CopiesStatusError;
}
pub struct CopiesSet;
impl Method for CopiesSet {
    const NAME: &'static str = names::COPIES_SET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesSetParams;
    type Answer = shapes::CopiesChangeResult;
    type Error = CopiesSetError;
}
pub struct CopiesSetArtifact;
impl Method for CopiesSetArtifact {
    const NAME: &'static str = names::COPIES_SET_ARTIFACT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesSetArtifactParams;
    type Answer = shapes::CopiesChangeResult;
    type Error = CopiesSetArtifactError;
}
pub struct CopiesComputers;
impl Method for CopiesComputers {
    const NAME: &'static str = names::COPIES_COMPUTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesComputersParams;
    type Answer = shapes::CopiesComputersResult;
    type Error = CopiesComputersError;
}
pub struct CopiesList;
impl Method for CopiesList {
    const NAME: &'static str = names::COPIES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesListParams;
    type Answer = shapes::CopiesListResult;
    type Error = CopiesListError;
}
pub struct CopiesFind;
impl Method for CopiesFind {
    const NAME: &'static str = names::COPIES_FIND;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesFindParams;
    type Answer = shapes::CopiesFindResult;
    type Error = CopiesFindError;
}
pub struct CopiesRead;
impl Method for CopiesRead {
    const NAME: &'static str = names::COPIES_READ;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesReadParams;
    type Answer = shapes::CopiesReadResult;
    type Error = CopiesReadError;
}
pub struct AccountKeyStatus;
impl Method for AccountKeyStatus {
    const NAME: &'static str = names::ACCOUNT_KEY_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AccountKeyStatus;
    type Error = AccountKeyStatusError;
}
pub struct AccountKeyCreate;
impl Method for AccountKeyCreate {
    const NAME: &'static str = names::ACCOUNT_KEY_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyCreateError;
}
pub struct AccountKeyRequestApproval;
impl Method for AccountKeyRequestApproval {
    const NAME: &'static str = names::ACCOUNT_KEY_REQUEST_APPROVAL;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyRequestApprovalError;
}
pub struct AccountKeyConfirmRequest;
impl Method for AccountKeyConfirmRequest {
    const NAME: &'static str = names::ACCOUNT_KEY_CONFIRM_REQUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyConfirmParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyConfirmRequestError;
}
pub struct AccountKeyCancelRequest;
impl Method for AccountKeyCancelRequest {
    const NAME: &'static str = names::ACCOUNT_KEY_CANCEL_REQUEST;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyCancelRequestError;
}
pub struct AccountKeyApprovals;
impl Method for AccountKeyApprovals {
    const NAME: &'static str = names::ACCOUNT_KEY_APPROVALS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyApprovalsParams;
    type Answer = shapes::AccountKeyApprovalsResult;
    type Error = AccountKeyApprovalsError;
}
pub struct AccountKeyApprove;
impl Method for AccountKeyApprove {
    const NAME: &'static str = names::ACCOUNT_KEY_APPROVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyApproveParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyApproveError;
}
pub struct AccountKeyDeny;
impl Method for AccountKeyDeny {
    const NAME: &'static str = names::ACCOUNT_KEY_DENY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyDenyParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyDenyError;
}
pub struct AccountKeyRecover;
impl Method for AccountKeyRecover {
    const NAME: &'static str = names::ACCOUNT_KEY_RECOVER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRecoverParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyRecoverError;
}
pub struct AccountKeyDevices;
impl Method for AccountKeyDevices {
    const NAME: &'static str = names::ACCOUNT_KEY_DEVICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyDevicesParams;
    type Answer = shapes::AccountKeyDevicesResult;
    type Error = AccountKeyDevicesError;
}
pub struct AccountKeyRemoveDevice;
impl Method for AccountKeyRemoveDevice {
    const NAME: &'static str = names::ACCOUNT_KEY_REMOVE_DEVICE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRemoveDeviceParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyRemoveDeviceError;
}
pub struct AccountKeySignOutDevice;
impl Method for AccountKeySignOutDevice {
    const NAME: &'static str = names::ACCOUNT_KEY_SIGN_OUT_DEVICE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeySignOutDeviceParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeySignOutDeviceError;
}
pub struct AccountKeyReplaceCode;
impl Method for AccountKeyReplaceCode {
    const NAME: &'static str = names::ACCOUNT_KEY_REPLACE_CODE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyReplaceCodeParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyReplaceCodeError;
}
pub struct AccountKeyAcceptReplaced;
impl Method for AccountKeyAcceptReplaced {
    const NAME: &'static str = names::ACCOUNT_KEY_ACCEPT_REPLACED;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyAcceptReplacedParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyAcceptReplacedError;
}
pub struct AccountKeySetServerAccess;
impl Method for AccountKeySetServerAccess {
    const NAME: &'static str = names::ACCOUNT_KEY_SET_SERVER_ACCESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeySetServerAccessParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeySetServerAccessError;
}
pub struct AccountKeyUnlocks;
impl Method for AccountKeyUnlocks {
    const NAME: &'static str = names::ACCOUNT_KEY_UNLOCKS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyUnlocksParams;
    type Answer = shapes::AccountKeyUnlocksResult;
    type Error = AccountKeyUnlocksError;
}
pub struct NessaCloudUsage;
impl Method for NessaCloudUsage {
    const NAME: &'static str = names::NESSA_CLOUD_USAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudUsage;
    type Error = NessaCloudUsageError;
}
