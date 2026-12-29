#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const CLOUD_GET_STATUS: &str = "cloud.getStatus";
    pub const CLOUD_SIGN_IN: &str = "cloud.signIn";
    pub const CLOUD_CANCEL_SIGN_IN: &str = "cloud.cancelSignIn";
    pub const CLOUD_DISCONNECT: &str = "cloud.disconnect";
    pub const WEBHOOKS_LIST: &str = "webhooks.list";
    pub const WEBHOOKS_CREATE: &str = "webhooks.create";
    pub const WEBHOOKS_SET_SIGNING_SECRET: &str = "webhooks.setSigningSecret";
    pub const WEBHOOKS_REVOKE: &str = "webhooks.revoke";
    pub const WEBHOOKS_LIST_DEAD_LETTERS: &str = "webhooks.listDeadLetters";
    pub const WEBHOOKS_REMOVE_DEAD_LETTER: &str = "webhooks.removeDeadLetter";
    pub const DOCS_JOIN: &str = "docs.join";
    pub const DOCS_KEEP: &str = "docs.keep";
    pub const DOCS_GET_PERSON_KEY: &str = "docs.getPersonKey";
    pub const DOCS_GET_PART: &str = "docs.getPart";
    pub const DOCS_CHANGE: &str = "docs.change";
    pub const DOCS_SET_PRESENCE: &str = "docs.setPresence";
    pub const DOCS_SAVE_VERSION: &str = "docs.saveVersion";
    pub const DOCS_LEAVE: &str = "docs.leave";
    pub const PAGES_LIST: &str = "pages.list";
    pub const PAGES_FIND_BY_ARTIFACT: &str = "pages.findByArtifact";
    pub const PAGES_GET: &str = "pages.get";
    pub const PAGES_LIST_RELEASES: &str = "pages.listReleases";
    pub const PAGES_LIST_SAVES: &str = "pages.listSaves";
    pub const PAGES_LIST_VISITS: &str = "pages.listVisits";
    pub const PAGES_PUBLISH: &str = "pages.publish";
    pub const PAGES_RESTORE_RELEASE: &str = "pages.restoreRelease";
    pub const PAGES_RESTORE_SAVE: &str = "pages.restoreSave";
    pub const PAGES_SET_ACCESS: &str = "pages.setAccess";
    pub const PAGES_REPLACE_LINK: &str = "pages.replaceLink";
    pub const PAGES_SET_OPTIONS: &str = "pages.setOptions";
    pub const PAGES_SET_LIVE: &str = "pages.setLive";
    pub const PAGES_SET_SERVER_UNLOCK: &str = "pages.setServerUnlock";
    pub const PAGES_UNPUBLISH: &str = "pages.unpublish";
    pub const PAGES_DELETE: &str = "pages.delete";
    pub const PAGES_INVITE: &str = "pages.invite";
    pub const PAGES_SET_ROLE: &str = "pages.setRole";
    pub const PAGES_REMOVE_PERSON: &str = "pages.removePerson";
    pub const PAGES_PUBLISH_DRAFT: &str = "pages.publishDraft";
    pub const PAGES_CLOSE_DRAFT: &str = "pages.closeDraft";
    pub const PAGES_LIST_PEOPLE: &str = "pages.listPeople";
    pub const PAGES_COPY: &str = "pages.copy";
    pub const PAGES_CREATE_ARTIFACT: &str = "pages.createArtifact";
    pub const PAGES_GET_STANDING: &str = "pages.getStanding";
    pub const COPIES_GET_STATUS: &str = "copies.getStatus";
    pub const COPIES_SET: &str = "copies.set";
    pub const COPIES_SET_ARTIFACT: &str = "copies.setArtifact";
    pub const COPIES_LIST_COMPUTERS: &str = "copies.listComputers";
    pub const COPIES_LIST: &str = "copies.list";
    pub const COPIES_FIND: &str = "copies.find";
    pub const COPIES_READ: &str = "copies.read";
    pub const ACCOUNT_KEY_GET_STATUS: &str = "accountKey.getStatus";
    pub const ACCOUNT_KEY_CREATE: &str = "accountKey.create";
    pub const ACCOUNT_KEY_REQUEST_APPROVAL: &str = "accountKey.requestApproval";
    pub const ACCOUNT_KEY_CONFIRM_REQUEST: &str = "accountKey.confirmRequest";
    pub const ACCOUNT_KEY_CANCEL_REQUEST: &str = "accountKey.cancelRequest";
    pub const ACCOUNT_KEY_LIST_APPROVALS: &str = "accountKey.listApprovals";
    pub const ACCOUNT_KEY_APPROVE: &str = "accountKey.approve";
    pub const ACCOUNT_KEY_DENY: &str = "accountKey.deny";
    pub const ACCOUNT_KEY_RECOVER: &str = "accountKey.recover";
    pub const ACCOUNT_KEY_RECOVER_WITH_NESSA: &str = "accountKey.recoverWithNessa";
    pub const ACCOUNT_KEY_LIST_DEVICES: &str = "accountKey.listDevices";
    pub const ACCOUNT_KEY_REMOVE_DEVICE: &str = "accountKey.removeDevice";
    pub const ACCOUNT_KEY_SIGN_OUT_DEVICE: &str = "accountKey.signOutDevice";
    pub const ACCOUNT_KEY_REPLACE_CODE: &str = "accountKey.replaceCode";
    pub const ACCOUNT_KEY_ACCEPT_REPLACED: &str = "accountKey.acceptReplaced";
    pub const ACCOUNT_KEY_START_OVER: &str = "accountKey.startOver";
    pub const ACCOUNT_KEY_SET_SERVER_ACCESS: &str = "accountKey.setServerAccess";
    pub const ACCOUNT_KEY_SET_NESSA_HELP: &str = "accountKey.setNessaHelp";
    pub const ACCOUNT_KEY_LIST_UNLOCKS: &str = "accountKey.listUnlocks";
    pub const CLOUD_GET_USAGE: &str = "cloud.getUsage";
    pub const ALL: &[&str] = &[
        CLOUD_GET_STATUS,
        CLOUD_SIGN_IN,
        CLOUD_CANCEL_SIGN_IN,
        CLOUD_DISCONNECT,
        WEBHOOKS_LIST,
        WEBHOOKS_CREATE,
        WEBHOOKS_SET_SIGNING_SECRET,
        WEBHOOKS_REVOKE,
        WEBHOOKS_LIST_DEAD_LETTERS,
        WEBHOOKS_REMOVE_DEAD_LETTER,
        DOCS_JOIN,
        DOCS_KEEP,
        DOCS_GET_PERSON_KEY,
        DOCS_GET_PART,
        DOCS_CHANGE,
        DOCS_SET_PRESENCE,
        DOCS_SAVE_VERSION,
        DOCS_LEAVE,
        PAGES_LIST,
        PAGES_FIND_BY_ARTIFACT,
        PAGES_GET,
        PAGES_LIST_RELEASES,
        PAGES_LIST_SAVES,
        PAGES_LIST_VISITS,
        PAGES_PUBLISH,
        PAGES_RESTORE_RELEASE,
        PAGES_RESTORE_SAVE,
        PAGES_SET_ACCESS,
        PAGES_REPLACE_LINK,
        PAGES_SET_OPTIONS,
        PAGES_SET_LIVE,
        PAGES_SET_SERVER_UNLOCK,
        PAGES_UNPUBLISH,
        PAGES_DELETE,
        PAGES_INVITE,
        PAGES_SET_ROLE,
        PAGES_REMOVE_PERSON,
        PAGES_PUBLISH_DRAFT,
        PAGES_CLOSE_DRAFT,
        PAGES_LIST_PEOPLE,
        PAGES_COPY,
        PAGES_CREATE_ARTIFACT,
        PAGES_GET_STANDING,
        COPIES_GET_STATUS,
        COPIES_SET,
        COPIES_SET_ARTIFACT,
        COPIES_LIST_COMPUTERS,
        COPIES_LIST,
        COPIES_FIND,
        COPIES_READ,
        ACCOUNT_KEY_GET_STATUS,
        ACCOUNT_KEY_CREATE,
        ACCOUNT_KEY_REQUEST_APPROVAL,
        ACCOUNT_KEY_CONFIRM_REQUEST,
        ACCOUNT_KEY_CANCEL_REQUEST,
        ACCOUNT_KEY_LIST_APPROVALS,
        ACCOUNT_KEY_APPROVE,
        ACCOUNT_KEY_DENY,
        ACCOUNT_KEY_RECOVER,
        ACCOUNT_KEY_RECOVER_WITH_NESSA,
        ACCOUNT_KEY_LIST_DEVICES,
        ACCOUNT_KEY_REMOVE_DEVICE,
        ACCOUNT_KEY_SIGN_OUT_DEVICE,
        ACCOUNT_KEY_REPLACE_CODE,
        ACCOUNT_KEY_ACCEPT_REPLACED,
        ACCOUNT_KEY_START_OVER,
        ACCOUNT_KEY_SET_SERVER_ACCESS,
        ACCOUNT_KEY_SET_NESSA_HELP,
        ACCOUNT_KEY_LIST_UNLOCKS,
        CLOUD_GET_USAGE,
    ];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudGetStatusError {
    VaultLocked,
    CloudNotSetUp,
}
impl ErrorCode for CloudGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
        }
    }
}
impl ReadBack for CloudGetStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudSignInError {
    VaultLocked,
    CloudNotSetUp,
    AuditUnavailable,
    CloudSignInUnavailable,
}
impl ErrorCode for CloudSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::AuditUnavailable => "audit_unavailable",
            Self::CloudSignInUnavailable => "cloud_sign_in_unavailable",
        }
    }
}
impl ReadBack for CloudSignInError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "cloud_sign_in_unavailable" => Some(Self::CloudSignInUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudCancelSignInError {
    VaultLocked,
    CloudNotSetUp,
    AuditUnavailable,
}
impl ErrorCode for CloudCancelSignInError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for CloudCancelSignInError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudDisconnectError {
    VaultLocked,
    CloudNotSetUp,
    AuditUnavailable,
}
impl ErrorCode for CloudDisconnectError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for CloudDisconnectError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksListError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
}
impl ErrorCode for WebhooksListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ReadBack for WebhooksListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksCreateError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
    HookLimitReached,
    SessionNotFound,
    WebhooksPaused,
}
impl ErrorCode for WebhooksCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::SessionNotFound => "session_not_found",
            Self::WebhooksPaused => "webhooks_paused",
        }
    }
}
impl ReadBack for WebhooksCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "session_not_found" => Some(Self::SessionNotFound),
            "webhooks_paused" => Some(Self::WebhooksPaused),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksSetSigningSecretError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
    HookLimitReached,
    HookNotFound,
}
impl ErrorCode for WebhooksSetSigningSecretError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
        }
    }
}
impl ReadBack for WebhooksSetSigningSecretError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "hook_not_found" => Some(Self::HookNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksRevokeError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
    HookLimitReached,
    HookNotFound,
    WebhooksPaused,
}
impl ErrorCode for WebhooksRevokeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
            Self::WebhooksPaused => "webhooks_paused",
        }
    }
}
impl ReadBack for WebhooksRevokeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "hook_limit_reached" => Some(Self::HookLimitReached),
            "hook_not_found" => Some(Self::HookNotFound),
            "webhooks_paused" => Some(Self::WebhooksPaused),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksListDeadLettersError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
}
impl ErrorCode for WebhooksListDeadLettersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ReadBack for WebhooksListDeadLettersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhooksRemoveDeadLetterError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
    DeadLetterNotFound,
}
impl ErrorCode for WebhooksRemoveDeadLetterError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
            Self::DeadLetterNotFound => "dead_letter_not_found",
        }
    }
}
impl ReadBack for WebhooksRemoveDeadLetterError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "dead_letter_not_found" => Some(Self::DeadLetterNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsJoinError {
    ArtifactNotFound,
    NotADocument,
    MissingChanges,
    InvalidChange,
    DocTooLarge,
    LiveLimitReached,
    LiveEnded,
    VersionLimitReached,
}
impl ErrorCode for DocsJoinError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::DocTooLarge => "doc_too_large",
            Self::LiveLimitReached => "live_limit_reached",
            Self::LiveEnded => "live_ended",
            Self::VersionLimitReached => "version_limit_reached",
        }
    }
}
impl ReadBack for DocsJoinError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_a_document" => Some(Self::NotADocument),
            "missing_changes" => Some(Self::MissingChanges),
            "invalid_change" => Some(Self::InvalidChange),
            "doc_too_large" => Some(Self::DocTooLarge),
            "live_limit_reached" => Some(Self::LiveLimitReached),
            "live_ended" => Some(Self::LiveEnded),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsKeepError {
    ArtifactNotFound,
    NotADocument,
    DocTooLarge,
    LiveLimitReached,
    LiveEnded,
    VersionLimitReached,
}
impl ErrorCode for DocsKeepError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::DocTooLarge => "doc_too_large",
            Self::LiveLimitReached => "live_limit_reached",
            Self::LiveEnded => "live_ended",
            Self::VersionLimitReached => "version_limit_reached",
        }
    }
}
impl ReadBack for DocsKeepError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_a_document" => Some(Self::NotADocument),
            "doc_too_large" => Some(Self::DocTooLarge),
            "live_limit_reached" => Some(Self::LiveLimitReached),
            "live_ended" => Some(Self::LiveEnded),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsGetPersonKeyError {}
impl ErrorCode for DocsGetPersonKeyError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for DocsGetPersonKeyError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsGetPartError {
    LiveEnded,
}
impl ErrorCode for DocsGetPartError {
    fn code(&self) -> &'static str {
        match *self {
            Self::LiveEnded => "live_ended",
        }
    }
}
impl ReadBack for DocsGetPartError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "live_ended" => Some(Self::LiveEnded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsChangeError {
    ArtifactNotFound,
    ReadOnly,
    MissingChanges,
    InvalidChange,
    DocTooLarge,
    LiveLimitReached,
    LiveEnded,
    VersionLimitReached,
}
impl ErrorCode for DocsChangeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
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
impl ReadBack for DocsChangeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "missing_changes" => Some(Self::MissingChanges),
            "invalid_change" => Some(Self::InvalidChange),
            "doc_too_large" => Some(Self::DocTooLarge),
            "live_limit_reached" => Some(Self::LiveLimitReached),
            "live_ended" => Some(Self::LiveEnded),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsSetPresenceError {
    ArtifactNotFound,
    ReadOnly,
    DocTooLarge,
    LiveLimitReached,
    LiveEnded,
}
impl ErrorCode for DocsSetPresenceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReadOnly => "read_only",
            Self::DocTooLarge => "doc_too_large",
            Self::LiveLimitReached => "live_limit_reached",
            Self::LiveEnded => "live_ended",
        }
    }
}
impl ReadBack for DocsSetPresenceError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "doc_too_large" => Some(Self::DocTooLarge),
            "live_limit_reached" => Some(Self::LiveLimitReached),
            "live_ended" => Some(Self::LiveEnded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsSaveVersionError {
    ArtifactNotFound,
    ReadOnly,
    DocTooLarge,
    LiveEnded,
    VersionLimitReached,
}
impl ErrorCode for DocsSaveVersionError {
    fn code(&self) -> &'static str {
        match *self {
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReadOnly => "read_only",
            Self::DocTooLarge => "doc_too_large",
            Self::LiveEnded => "live_ended",
            Self::VersionLimitReached => "version_limit_reached",
        }
    }
}
impl ReadBack for DocsSaveVersionError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "read_only" => Some(Self::ReadOnly),
            "doc_too_large" => Some(Self::DocTooLarge),
            "live_ended" => Some(Self::LiveEnded),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsLeaveError {}
impl ErrorCode for DocsLeaveError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for DocsLeaveError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesListError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
}
impl ErrorCode for PagesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
        }
    }
}
impl ReadBack for PagesListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesFindByArtifactError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    ArtifactNotFound,
}
impl ErrorCode for PagesFindByArtifactError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
}
impl ReadBack for PagesFindByArtifactError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesGetError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
}
impl ErrorCode for PagesGetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
        }
    }
}
impl ReadBack for PagesGetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesListReleasesError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
}
impl ErrorCode for PagesListReleasesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
        }
    }
}
impl ReadBack for PagesListReleasesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesListSavesError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    SaveNotFound,
}
impl ErrorCode for PagesListSavesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::SaveNotFound => "save_not_found",
        }
    }
}
impl ReadBack for PagesListSavesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "save_not_found" => Some(Self::SaveNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesListVisitsError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
}
impl ErrorCode for PagesListVisitsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
        }
    }
}
impl ReadBack for PagesListVisitsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesPublishError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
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
impl ErrorCode for PagesPublishError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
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
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            Self::AlreadyPublished(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesPublishError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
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
pub enum PagesRestoreReleaseError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    ReleaseNotFound,
    SharedContentStays,
    NotLive,
}
impl ErrorCode for PagesRestoreReleaseError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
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
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesRestoreReleaseError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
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
pub enum PagesRestoreSaveError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    SaveNotFound,
}
impl ErrorCode for PagesRestoreSaveError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::SaveNotFound => "save_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesRestoreSaveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "save_not_found" => Some(Self::SaveNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesSetAccessError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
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
impl ErrorCode for PagesSetAccessError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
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
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesSetAccessError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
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
pub enum PagesReplaceLinkError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    NotLive,
}
impl ErrorCode for PagesReplaceLinkError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesReplaceLinkError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesSetOptionsError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    SharedContentStays,
}
impl ErrorCode for PagesSetOptionsError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::SharedContentStays => "shared_content_stays",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesSetOptionsError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "shared_content_stays" => Some(Self::SharedContentStays),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesSetLiveError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    ArtifactNotFound,
}
impl ErrorCode for PagesSetLiveError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ArtifactNotFound => "artifact_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesSetLiveError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesSetServerUnlockError {}
impl ErrorCode for PagesSetServerUnlockError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for PagesSetServerUnlockError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesUnpublishError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    NotLive,
}
impl ErrorCode for PagesUnpublishError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::NotLive => "not_live",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesUnpublishError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "not_live" => Some(Self::NotLive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesDeleteError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
}
impl ErrorCode for PagesDeleteError {
    fn code(&self) -> &'static str {
        match self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesDeleteError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesInviteError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    PersonNotFound,
    AlreadyInvited,
}
impl ErrorCode for PagesInviteError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::AlreadyInvited => "already_invited",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesInviteError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "person_not_found" => Some(Self::PersonNotFound),
            "already_invited" => Some(Self::AlreadyInvited),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesSetRoleError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    PersonNotFound,
}
impl ErrorCode for PagesSetRoleError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::PersonNotFound => "person_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesSetRoleError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "person_not_found" => Some(Self::PersonNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesRemovePersonError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    PersonNotFound,
}
impl ErrorCode for PagesRemovePersonError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::PersonNotFound => "person_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesRemovePersonError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "person_not_found" => Some(Self::PersonNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesPublishDraftError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    DraftNotFound,
    ReleaseNotFound,
    PersonNotFound,
}
impl ErrorCode for PagesPublishDraftError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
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
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesPublishDraftError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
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
pub enum PagesCloseDraftError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    DraftNotFound,
    ReleaseNotFound,
}
impl ErrorCode for PagesCloseDraftError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::DraftNotFound => "draft_not_found",
            Self::ReleaseNotFound => "release_not_found",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesCloseDraftError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "draft_not_found" => Some(Self::DraftNotFound),
            "release_not_found" => Some(Self::ReleaseNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagesListPeopleError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
}
impl ErrorCode for PagesListPeopleError {
    fn code(&self) -> &'static str {
        match *self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
        }
    }
}
impl ReadBack for PagesListPeopleError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesCopyError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    FolderNotFound,
    ProjectNotFound,
    LibraryLimitReached,
    VersionLimitReached,
    ReleaseNotFound,
    CopiesOff,
}
impl ErrorCode for PagesCopyError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionLimitReached => "version_limit_reached",
            Self::ReleaseNotFound => "release_not_found",
            Self::CopiesOff => "copies_off",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesCopyError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "folder_not_found" => Some(Self::FolderNotFound),
            "project_not_found" => Some(Self::ProjectNotFound),
            "library_limit_reached" => Some(Self::LibraryLimitReached),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "copies_off" => Some(Self::CopiesOff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesCreateArtifactError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    PageChanged(Option<shapes::PageChangedDetails>),
    AccessChanged,
    PageLimitReached(Option<shapes::CloudLimitDetails>),
    PublishingPaused(Option<shapes::PublishingPausedDetails>),
    PageStopped,
    PublishUnconfirmed,
    AuditUnavailable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotPublishable,
    PageTooLarge,
    FolderNotFound,
    ProjectNotFound,
    LibraryLimitReached,
    VersionLimitReached,
    UnpublishedVersions,
    ReleaseNotFound,
    CopiesOff,
}
impl ErrorCode for PagesCreateArtifactError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::PageChanged(_) => "page_changed",
            Self::AccessChanged => "access_changed",
            Self::PageLimitReached(_) => "page_limit_reached",
            Self::PublishingPaused(_) => "publishing_paused",
            Self::PageStopped => "page_stopped",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotPublishable => "not_publishable",
            Self::PageTooLarge => "page_too_large",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionLimitReached => "version_limit_reached",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::ReleaseNotFound => "release_not_found",
            Self::CopiesOff => "copies_off",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            Self::PageLimitReached(details) => details.as_ref().map(|details| json!(details)),
            Self::PublishingPaused(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesCreateArtifactError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "page_changed" => Some(Self::PageChanged(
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
            "publish_unconfirmed" => Some(Self::PublishUnconfirmed),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_publishable" => Some(Self::NotPublishable),
            "page_too_large" => Some(Self::PageTooLarge),
            "folder_not_found" => Some(Self::FolderNotFound),
            "project_not_found" => Some(Self::ProjectNotFound),
            "library_limit_reached" => Some(Self::LibraryLimitReached),
            "version_limit_reached" => Some(Self::VersionLimitReached),
            "unpublished_versions" => Some(Self::UnpublishedVersions),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "copies_off" => Some(Self::CopiesOff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesGetStandingError {
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    PageNotFound,
    PageRoleTooLow,
    ArtifactNotFound,
    ReleaseNotFound,
    PageChanged(Option<shapes::PageChangedDetails>),
}
impl ErrorCode for PagesGetStandingError {
    fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::PageNotFound => "page_not_found",
            Self::PageRoleTooLow => "page_role_too_low",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::PageChanged(_) => "page_changed",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::PageChanged(details) => details.as_ref().map(|details| json!(details)),
            _ => None,
        }
    }
}
impl ReadBack for PagesGetStandingError {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "page_not_found" => Some(Self::PageNotFound),
            "page_role_too_low" => Some(Self::PageRoleTooLow),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "release_not_found" => Some(Self::ReleaseNotFound),
            "page_changed" => Some(Self::PageChanged(
                details.and_then(|details| serde_json::from_value(details).ok()),
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesGetStatusError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
}
impl ErrorCode for CopiesGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ReadBack for CopiesGetStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesSetError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
}
impl ErrorCode for CopiesSetError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
        }
    }
}
impl ReadBack for CopiesSetError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesSetArtifactError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    ArtifactNotFound,
    NotCopyable,
}
impl ErrorCode for CopiesSetArtifactError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotCopyable => "not_copyable",
        }
    }
}
impl ReadBack for CopiesSetArtifactError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "artifact_not_found" => Some(Self::ArtifactNotFound),
            "not_copyable" => Some(Self::NotCopyable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesListComputersError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
}
impl ErrorCode for CopiesListComputersError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
        }
    }
}
impl ReadBack for CopiesListComputersError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesListError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    ComputerNotFound,
}
impl ErrorCode for CopiesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ComputerNotFound => "computer_not_found",
        }
    }
}
impl ReadBack for CopiesListError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "computer_not_found" => Some(Self::ComputerNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesFindError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
}
impl ErrorCode for CopiesFindError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ReadBack for CopiesFindError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiesReadError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    ComputerNotFound,
    CopyNotFound,
    CopyUnreadable,
}
impl ErrorCode for CopiesReadError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopyNotFound => "copy_not_found",
            Self::CopyUnreadable => "copy_unreadable",
        }
    }
}
impl ReadBack for CopiesReadError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "computer_not_found" => Some(Self::ComputerNotFound),
            "copy_not_found" => Some(Self::CopyNotFound),
            "copy_unreadable" => Some(Self::CopyUnreadable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyGetStatusError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
}
impl ErrorCode for AccountKeyGetStatusError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyGetStatusError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyCreateError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
    RecoveryCodeMissing,
    NessaCannotHelp,
}
impl ErrorCode for AccountKeyCreateError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::NessaCannotHelp => "nessa_cannot_help",
        }
    }
}
impl ReadBack for AccountKeyCreateError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "nessa_cannot_help" => Some(Self::NessaCannotHelp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRequestApprovalError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
    ApprovalNotFound,
}
impl ErrorCode for AccountKeyRequestApprovalError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::ApprovalNotFound => "approval_not_found",
        }
    }
}
impl ReadBack for AccountKeyRequestApprovalError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyConfirmRequestError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    ApprovalNotFound,
    ApprovalNumberWrong,
}
impl ErrorCode for AccountKeyConfirmRequestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
        }
    }
}
impl ReadBack for AccountKeyConfirmRequestError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "approval_number_wrong" => Some(Self::ApprovalNumberWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyCancelRequestError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    ApprovalNotFound,
}
impl ErrorCode for AccountKeyCancelRequestError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
        }
    }
}
impl ReadBack for AccountKeyCancelRequestError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyListApprovalsError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
}
impl ErrorCode for AccountKeyListApprovalsError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyListApprovalsError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyApproveError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    ApprovalNotFound,
    ApprovalNumberWrong,
    RecoveryCodeNeeded,
}
impl ErrorCode for AccountKeyApproveError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
        }
    }
}
impl ReadBack for AccountKeyApproveError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "approval_number_wrong" => Some(Self::ApprovalNumberWrong),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyDenyError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    ApprovalNotFound,
    RecoveryCodeNeeded,
}
impl ErrorCode for AccountKeyDenyError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::ApprovalNotFound => "approval_not_found",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
        }
    }
}
impl ReadBack for AccountKeyDenyError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "approval_not_found" => Some(Self::ApprovalNotFound),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRecoverError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
    RecoveryCodeMissing,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyRecoverError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
        }
    }
}
impl ReadBack for AccountKeyRecoverError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "recovery_code_wrong" => Some(Self::RecoveryCodeWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRecoverWithNessaError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
    NessaCannotHelp,
}
impl ErrorCode for AccountKeyRecoverWithNessaError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::NessaCannotHelp => "nessa_cannot_help",
        }
    }
}
impl ReadBack for AccountKeyRecoverWithNessaError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "nessa_cannot_help" => Some(Self::NessaCannotHelp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyListDevicesError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
}
impl ErrorCode for AccountKeyListDevicesError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeyListDevicesError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyRemoveDeviceError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    DeviceNotFound,
    LastDevice,
    RecoveryCodeMissing,
    RecoveryCodeNeeded,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyRemoveDeviceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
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
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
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
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AuditUnavailable,
}
impl ErrorCode for AccountKeySignOutDeviceError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl ReadBack for AccountKeySignOutDeviceError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyReplaceCodeError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    RecoveryCodeMissing,
    RecoveryCodeNeeded,
    RecoveryCodeWrong,
}
impl ErrorCode for AccountKeyReplaceCodeError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
        }
    }
}
impl ReadBack for AccountKeyReplaceCodeError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            "recovery_code_needed" => Some(Self::RecoveryCodeNeeded),
            "recovery_code_wrong" => Some(Self::RecoveryCodeWrong),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyAcceptReplacedError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
}
impl ErrorCode for AccountKeyAcceptReplacedError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
        }
    }
}
impl ReadBack for AccountKeyAcceptReplacedError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyStartOverError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    AccountKeyExists,
    NotConfirmed,
    RecoveryCodeMissing,
}
impl ErrorCode for AccountKeyStartOverError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::NotConfirmed => "not_confirmed",
            Self::RecoveryCodeMissing => "recovery_code_missing",
        }
    }
}
impl ReadBack for AccountKeyStartOverError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "account_key_exists" => Some(Self::AccountKeyExists),
            "not_confirmed" => Some(Self::NotConfirmed),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeySetServerAccessError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    NotConfirmed,
    RecoveryCodeMissing,
}
impl ErrorCode for AccountKeySetServerAccessError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::NotConfirmed => "not_confirmed",
            Self::RecoveryCodeMissing => "recovery_code_missing",
        }
    }
}
impl ReadBack for AccountKeySetServerAccessError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "not_confirmed" => Some(Self::NotConfirmed),
            "recovery_code_missing" => Some(Self::RecoveryCodeMissing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeySetNessaHelpError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
    AccountKeyMissing,
    AccountKeyReplaced,
    AuditUnavailable,
    NotConfirmed,
    NessaCannotHelp,
}
impl ErrorCode for AccountKeySetNessaHelpError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::AuditUnavailable => "audit_unavailable",
            Self::NotConfirmed => "not_confirmed",
            Self::NessaCannotHelp => "nessa_cannot_help",
        }
    }
}
impl ReadBack for AccountKeySetNessaHelpError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            "account_key_missing" => Some(Self::AccountKeyMissing),
            "account_key_replaced" => Some(Self::AccountKeyReplaced),
            "audit_unavailable" => Some(Self::AuditUnavailable),
            "not_confirmed" => Some(Self::NotConfirmed),
            "nessa_cannot_help" => Some(Self::NessaCannotHelp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKeyListUnlocksError {}
impl ErrorCode for AccountKeyListUnlocksError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}
impl ReadBack for AccountKeyListUnlocksError {
    fn from_wire(_code: &str, _details: Option<Value>) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudGetUsageError {
    CloudNotSetUp,
    VaultLocked,
    CloudNotConnected,
    CloudUnreachable,
}
impl ErrorCode for CloudGetUsageError {
    fn code(&self) -> &'static str {
        match *self {
            Self::CloudNotSetUp => "cloud_not_set_up",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConnected => "cloud_not_connected",
            Self::CloudUnreachable => "cloud_unreachable",
        }
    }
}
impl ReadBack for CloudGetUsageError {
    fn from_wire(code: &str, _details: Option<Value>) -> Option<Self> {
        match code {
            "cloud_not_set_up" => Some(Self::CloudNotSetUp),
            "vault_locked" => Some(Self::VaultLocked),
            "cloud_not_connected" => Some(Self::CloudNotConnected),
            "cloud_unreachable" => Some(Self::CloudUnreachable),
            _ => None,
        }
    }
}
pub struct CloudGetStatus;
impl Method for CloudGetStatus {
    const NAME: &'static str = names::CLOUD_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = CloudGetStatusError;
}
pub struct CloudSignIn;
impl Method for CloudSignIn {
    const NAME: &'static str = names::CLOUD_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = CloudSignInError;
}
pub struct CloudCancelSignIn;
impl Method for CloudCancelSignIn {
    const NAME: &'static str = names::CLOUD_CANCEL_SIGN_IN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = CloudCancelSignInError;
}
pub struct CloudDisconnect;
impl Method for CloudDisconnect {
    const NAME: &'static str = names::CLOUD_DISCONNECT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudStatus;
    type Error = CloudDisconnectError;
}
pub struct WebhooksList;
impl Method for WebhooksList {
    const NAME: &'static str = names::WEBHOOKS_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = WebhooksListError;
}
pub struct WebhooksCreate;
impl Method for WebhooksCreate {
    const NAME: &'static str = names::WEBHOOKS_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WebhooksCreateParams;
    type Answer = shapes::WebhooksCreateResult;
    type Error = WebhooksCreateError;
}
pub struct WebhooksSetSigningSecret;
impl Method for WebhooksSetSigningSecret {
    const NAME: &'static str = names::WEBHOOKS_SET_SIGNING_SECRET;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WebhooksSetSigningSecretParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = WebhooksSetSigningSecretError;
}
pub struct WebhooksRevoke;
impl Method for WebhooksRevoke {
    const NAME: &'static str = names::WEBHOOKS_REVOKE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WebhooksRevokeParams;
    type Answer = shapes::NessaCloudHooksListResult;
    type Error = WebhooksRevokeError;
}
pub struct WebhooksListDeadLetters;
impl Method for WebhooksListDeadLetters {
    const NAME: &'static str = names::WEBHOOKS_LIST_DEAD_LETTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = WebhooksListDeadLettersError;
}
pub struct WebhooksRemoveDeadLetter;
impl Method for WebhooksRemoveDeadLetter {
    const NAME: &'static str = names::WEBHOOKS_REMOVE_DEAD_LETTER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::WebhooksRemoveDeadLetterParams;
    type Answer = shapes::NessaCloudDeadLettersResult;
    type Error = WebhooksRemoveDeadLetterError;
}
pub struct DocsJoin;
impl Method for DocsJoin {
    const NAME: &'static str = names::DOCS_JOIN;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsJoinParams;
    type Answer = shapes::DocsJoinResult;
    type Error = DocsJoinError;
}
pub struct DocsKeep;
impl Method for DocsKeep {
    const NAME: &'static str = names::DOCS_KEEP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsKeepParams;
    type Answer = shapes::DocsKeepResult;
    type Error = DocsKeepError;
}
pub struct DocsGetPersonKey;
impl Method for DocsGetPersonKey {
    const NAME: &'static str = names::DOCS_GET_PERSON_KEY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::DocsGetPersonKeyResult;
    type Error = DocsGetPersonKeyError;
}
pub struct DocsGetPart;
impl Method for DocsGetPart {
    const NAME: &'static str = names::DOCS_GET_PART;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::ArtifactReads;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsGetPartParams;
    type Answer = shapes::DocsGetPartResult;
    type Error = DocsGetPartError;
}
pub struct DocsChange;
impl Method for DocsChange {
    const NAME: &'static str = names::DOCS_CHANGE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsChangeParams;
    type Answer = shapes::DocsChangeResult;
    type Error = DocsChangeError;
}
pub struct DocsSetPresence;
impl Method for DocsSetPresence {
    const NAME: &'static str = names::DOCS_SET_PRESENCE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsSetPresenceParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = DocsSetPresenceError;
}
pub struct DocsSaveVersion;
impl Method for DocsSaveVersion {
    const NAME: &'static str = names::DOCS_SAVE_VERSION;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsSaveVersionParams;
    type Answer = shapes::DocsSaveVersionResult;
    type Error = DocsSaveVersionError;
}
pub struct DocsLeave;
impl Method for DocsLeave {
    const NAME: &'static str = names::DOCS_LEAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("docs.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::DocsLeaveParams;
    type Answer = nessa_product_values::shapes::EmptyResult;
    type Error = DocsLeaveError;
}
pub struct PagesList;
impl Method for PagesList {
    const NAME: &'static str = names::PAGES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesListParams;
    type Answer = shapes::PagesListResult;
    type Error = PagesListError;
}
pub struct PagesFindByArtifact;
impl Method for PagesFindByArtifact {
    const NAME: &'static str = names::PAGES_FIND_BY_ARTIFACT;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesFindByArtifactParams;
    type Answer = shapes::PagesFindByArtifactResult;
    type Error = PagesFindByArtifactError;
}
pub struct PagesGet;
impl Method for PagesGet {
    const NAME: &'static str = names::PAGES_GET;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesGetParams;
    type Answer = shapes::PagesGetResult;
    type Error = PagesGetError;
}
pub struct PagesListReleases;
impl Method for PagesListReleases {
    const NAME: &'static str = names::PAGES_LIST_RELEASES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesListReleasesParams;
    type Answer = shapes::PagesListReleasesResult;
    type Error = PagesListReleasesError;
}
pub struct PagesListSaves;
impl Method for PagesListSaves {
    const NAME: &'static str = names::PAGES_LIST_SAVES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesListSavesParams;
    type Answer = shapes::PagesListSavesResult;
    type Error = PagesListSavesError;
}
pub struct PagesListVisits;
impl Method for PagesListVisits {
    const NAME: &'static str = names::PAGES_LIST_VISITS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesListVisitsParams;
    type Answer = shapes::PagesListVisitsResult;
    type Error = PagesListVisitsError;
}
pub struct PagesPublish;
impl Method for PagesPublish {
    const NAME: &'static str = names::PAGES_PUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagesPublishParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesPublishError;
}
pub struct PagesRestoreRelease;
impl Method for PagesRestoreRelease {
    const NAME: &'static str = names::PAGES_RESTORE_RELEASE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesRestoreReleaseParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesRestoreReleaseError;
}
pub struct PagesRestoreSave;
impl Method for PagesRestoreSave {
    const NAME: &'static str = names::PAGES_RESTORE_SAVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesRestoreSaveParams;
    type Answer = shapes::PagesRestoreSaveResult;
    type Error = PagesRestoreSaveError;
}
pub struct PagesSetAccess;
impl Method for PagesSetAccess {
    const NAME: &'static str = names::PAGES_SET_ACCESS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagesSetAccessParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesSetAccessError;
}
pub struct PagesReplaceLink;
impl Method for PagesReplaceLink {
    const NAME: &'static str = names::PAGES_REPLACE_LINK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesReplaceLinkParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesReplaceLinkError;
}
pub struct PagesSetOptions;
impl Method for PagesSetOptions {
    const NAME: &'static str = names::PAGES_SET_OPTIONS;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesSetOptionsParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesSetOptionsError;
}
pub struct PagesSetLive;
impl Method for PagesSetLive {
    const NAME: &'static str = names::PAGES_SET_LIVE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesSetLiveParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesSetLiveError;
}
pub struct PagesSetServerUnlock;
impl Method for PagesSetServerUnlock {
    const NAME: &'static str = names::PAGES_SET_SERVER_UNLOCK;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesSetServerUnlockParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesSetServerUnlockError;
}
pub struct PagesUnpublish;
impl Method for PagesUnpublish {
    const NAME: &'static str = names::PAGES_UNPUBLISH;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesUnpublishParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesUnpublishError;
}
pub struct PagesDelete;
impl Method for PagesDelete {
    const NAME: &'static str = names::PAGES_DELETE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesDeleteParams;
    type Answer = shapes::PagesDeleteResult;
    type Error = PagesDeleteError;
}
pub struct PagesInvite;
impl Method for PagesInvite {
    const NAME: &'static str = names::PAGES_INVITE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesInviteParams;
    type Answer = shapes::PagePersonResult;
    type Error = PagesInviteError;
}
pub struct PagesSetRole;
impl Method for PagesSetRole {
    const NAME: &'static str = names::PAGES_SET_ROLE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesSetRoleParams;
    type Answer = shapes::PagePersonResult;
    type Error = PagesSetRoleError;
}
pub struct PagesRemovePerson;
impl Method for PagesRemovePerson {
    const NAME: &'static str = names::PAGES_REMOVE_PERSON;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.share");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesRemovePersonParams;
    type Answer = shapes::PagesRemovePersonResult;
    type Error = PagesRemovePersonError;
}
pub struct PagesPublishDraft;
impl Method for PagesPublishDraft {
    const NAME: &'static str = names::PAGES_PUBLISH_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagesPublishDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesPublishDraftError;
}
pub struct PagesCloseDraft;
impl Method for PagesCloseDraft {
    const NAME: &'static str = names::PAGES_CLOSE_DRAFT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesCloseDraftParams;
    type Answer = shapes::PageChangeResult;
    type Error = PagesCloseDraftError;
}
pub struct PagesListPeople;
impl Method for PagesListPeople {
    const NAME: &'static str = names::PAGES_LIST_PEOPLE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesListPeopleParams;
    type Answer = shapes::PagesListPeopleResult;
    type Error = PagesListPeopleError;
}
pub struct PagesCopy;
impl Method for PagesCopy {
    const NAME: &'static str = names::PAGES_COPY;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagesCopyParams;
    type Answer = shapes::PageArtifactResult;
    type Error = PagesCopyError;
}
pub struct PagesCreateArtifact;
impl Method for PagesCreateArtifact {
    const NAME: &'static str = names::PAGES_CREATE_ARTIFACT;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.publish");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(120000));
    type Params = shapes::PagesCreateArtifactParams;
    type Answer = shapes::PageArtifactResult;
    type Error = PagesCreateArtifactError;
}
pub struct PagesGetStanding;
impl Method for PagesGetStanding {
    const NAME: &'static str = names::PAGES_GET_STANDING;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("pages.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::PagesGetStandingParams;
    type Answer = shapes::PagesGetStandingResult;
    type Error = PagesGetStandingError;
}
pub struct CopiesGetStatus;
impl Method for CopiesGetStatus {
    const NAME: &'static str = names::COPIES_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CopiesStatus;
    type Error = CopiesGetStatusError;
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
pub struct CopiesListComputers;
impl Method for CopiesListComputers {
    const NAME: &'static str = names::COPIES_LIST_COMPUTERS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("copies.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::CopiesListComputersParams;
    type Answer = shapes::CopiesListComputersResult;
    type Error = CopiesListComputersError;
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
pub struct AccountKeyGetStatus;
impl Method for AccountKeyGetStatus {
    const NAME: &'static str = names::ACCOUNT_KEY_GET_STATUS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::AccountKeyStatus;
    type Error = AccountKeyGetStatusError;
}
pub struct AccountKeyCreate;
impl Method for AccountKeyCreate {
    const NAME: &'static str = names::ACCOUNT_KEY_CREATE;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyCreateParams;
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
    type Params = shapes::AccountKeyConfirmRequestParams;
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
pub struct AccountKeyListApprovals;
impl Method for AccountKeyListApprovals {
    const NAME: &'static str = names::ACCOUNT_KEY_LIST_APPROVALS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyListApprovalsParams;
    type Answer = shapes::AccountKeyListApprovalsResult;
    type Error = AccountKeyListApprovalsError;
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
pub struct AccountKeyRecoverWithNessa;
impl Method for AccountKeyRecoverWithNessa {
    const NAME: &'static str = names::ACCOUNT_KEY_RECOVER_WITH_NESSA;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyRequestParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyRecoverWithNessaError;
}
pub struct AccountKeyListDevices;
impl Method for AccountKeyListDevices {
    const NAME: &'static str = names::ACCOUNT_KEY_LIST_DEVICES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyListDevicesParams;
    type Answer = shapes::AccountKeyListDevicesResult;
    type Error = AccountKeyListDevicesError;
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
pub struct AccountKeyStartOver;
impl Method for AccountKeyStartOver {
    const NAME: &'static str = names::ACCOUNT_KEY_START_OVER;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyStartOverParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeyStartOverError;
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
pub struct AccountKeySetNessaHelp;
impl Method for AccountKeySetNessaHelp {
    const NAME: &'static str = names::ACCOUNT_KEY_SET_NESSA_HELP;
    const CHANGES: bool = true;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.change");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeySetNessaHelpParams;
    type Answer = shapes::AccountKeyChangeResult;
    type Error = AccountKeySetNessaHelpError;
}
pub struct AccountKeyListUnlocks;
impl Method for AccountKeyListUnlocks {
    const NAME: &'static str = names::ACCOUNT_KEY_LIST_UNLOCKS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("accountKey.read");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = shapes::AccountKeyListUnlocksParams;
    type Answer = shapes::AccountKeyListUnlocksResult;
    type Error = AccountKeyListUnlocksError;
}
pub struct CloudGetUsage;
impl Method for CloudGetUsage {
    const NAME: &'static str = names::CLOUD_GET_USAGE;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("cloud.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Ordinary;
    type Params = NoParams;
    type Answer = shapes::CloudUsage;
    type Error = CloudGetUsageError;
}
