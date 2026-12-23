#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ArtifactId, ArtifactKind, ArtifactPlace, ArtifactVersion, CloudPageId, ListCursor, PageAccess,
    PageKind,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudTier {
    #[serde(rename = "free")]
    Free,
    #[serde(rename = "pro")]
    Pro,
    #[serde(rename = "max")]
    Max,
    #[serde(rename = "custom")]
    Custom,
}
impl NessaCloudTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Pro => "pro",
            Self::Max => "max",
            Self::Custom => "custom",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
    #[serde(rename = "nessa_cloud_callback_unavailable")]
    NessaCloudCallbackUnavailable,
}
impl NessaCloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
            Self::NessaCloudCallbackUnavailable => "nessa_cloud_callback_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for NessaCloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudAccount {
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudSignInCause {
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "rejected")]
    Rejected,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_unreachable")]
    NessaCloudUnreachable,
    #[serde(rename = "signed_out_by_nessa_cloud")]
    SignedOutByNessaCloud,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
}
impl NessaCloudSignInCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Expired => "expired",
            Self::Rejected => "rejected",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudUnreachable => "nessa_cloud_unreachable",
            Self::SignedOutByNessaCloud => "signed_out_by_nessa_cloud",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudSignInState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<NessaCloudSignInCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<NessaCloudAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<NessaCloudSignInState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<NessaCloudDirectoryState>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDirectoryState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listed_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHookProvider {
    #[serde(rename = "github")]
    Github,
    #[serde(rename = "github_app")]
    GithubApp,
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "stripe")]
    Stripe,
    #[serde(rename = "sentry")]
    Sentry,
    #[serde(rename = "custom")]
    Custom,
}
impl NessaCloudHookProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::GithubApp => "github_app",
            Self::Linear => "linear",
            Self::Stripe => "stripe",
            Self::Sentry => "sentry",
            Self::Custom => "custom",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHooksStreamState {
    #[serde(rename = "idle")]
    Idle,
    #[serde(rename = "connecting")]
    Connecting,
    #[serde(rename = "live")]
    Live,
    #[serde(rename = "reconnecting")]
    Reconnecting,
}
impl NessaCloudHooksStreamState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Live => "live",
            Self::Reconnecting => "reconnecting",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudDeadLetterReason {
    #[serde(rename = "given_up")]
    GivenUp,
    #[serde(rename = "unknown_hook")]
    UnknownHook,
    #[serde(rename = "cannot_be_opened")]
    CannotBeOpened,
    #[serde(rename = "unreadable")]
    Unreadable,
    #[serde(rename = "no_signing_secret")]
    NoSigningSecret,
    #[serde(rename = "missing_signature")]
    MissingSignature,
    #[serde(rename = "duplicate_signature")]
    DuplicateSignature,
    #[serde(rename = "invalid_signature")]
    InvalidSignature,
    #[serde(rename = "stale_timestamp")]
    StaleTimestamp,
    #[serde(rename = "budget_exceeded")]
    BudgetExceeded,
    #[serde(rename = "unauthorized_creator")]
    UnauthorizedCreator,
    #[serde(rename = "conversation_unavailable")]
    ConversationUnavailable,
    #[serde(rename = "turn_refused")]
    TurnRefused,
    #[serde(rename = "turn_unconfirmed")]
    TurnUnconfirmed,
    #[serde(rename = "event_id_reused")]
    EventIdReused,
}
impl NessaCloudDeadLetterReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GivenUp => "given_up",
            Self::UnknownHook => "unknown_hook",
            Self::CannotBeOpened => "cannot_be_opened",
            Self::Unreadable => "unreadable",
            Self::NoSigningSecret => "no_signing_secret",
            Self::MissingSignature => "missing_signature",
            Self::DuplicateSignature => "duplicate_signature",
            Self::InvalidSignature => "invalid_signature",
            Self::StaleTimestamp => "stale_timestamp",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UnauthorizedCreator => "unauthorized_creator",
            Self::ConversationUnavailable => "conversation_unavailable",
            Self::TurnRefused => "turn_refused",
            Self::TurnUnconfirmed => "turn_unconfirmed",
            Self::EventIdReused => "event_id_reused",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NessaCloudHooksErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "hook_limit_reached")]
    HookLimitReached,
    #[serde(rename = "hook_not_found")]
    HookNotFound,
    #[serde(rename = "dead_letter_not_found")]
    DeadLetterNotFound,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "conversation_forbidden")]
    ConversationForbidden,
    #[serde(rename = "webhooks_paused")]
    WebhooksPaused,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "nessa_cloud_storage_unavailable")]
    NessaCloudStorageUnavailable,
    #[serde(rename = "nessa_cloud_audit_unavailable")]
    NessaCloudAuditUnavailable,
}
impl NessaCloudHooksErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::HookLimitReached => "hook_limit_reached",
            Self::HookNotFound => "hook_not_found",
            Self::DeadLetterNotFound => "dead_letter_not_found",
            Self::ConversationNotFound => "conversation_not_found",
            Self::ConversationForbidden => "conversation_forbidden",
            Self::WebhooksPaused => "webhooks_paused",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::NessaCloudStorageUnavailable => "nessa_cloud_storage_unavailable",
            Self::NessaCloudAuditUnavailable => "nessa_cloud_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for NessaCloudHooksErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookSummary {
    pub hook_id: String,
    pub label: String,
    pub provider: NessaCloudHookProvider,
    pub conversation_id: String,
    pub url: String,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_delivered_at: Option<u64>,
    pub delivered_count: u64,
    pub needs_signing_secret: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHooksListResult {
    pub state: String,
    pub stream_state: NessaCloudHooksStreamState,
    pub hooks: Vec<NessaCloudHookSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookCreateParams {
    pub label: String,
    pub provider: NessaCloudHookProvider,
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookCreateResult {
    pub hook: NessaCloudHookSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_secret: Option<String>,
    pub signature_header: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookRevokeParams {
    pub hook_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudHookSetSigningSecretParams {
    pub hook_id: String,
    pub signing_secret: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDeadLetter {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<NessaCloudHookProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub count: u64,
    pub at: u64,
    pub reason: NessaCloudDeadLetterReason,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDeadLettersResult {
    pub items: Vec<NessaCloudDeadLetter>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NessaCloudDismissDeadLetterParams {
    pub id: String,
}
pub type DocLiveId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "not_a_document")]
    NotADocument,
    #[serde(rename = "read_only")]
    ReadOnly,
    #[serde(rename = "missing_changes")]
    MissingChanges,
    #[serde(rename = "invalid_change")]
    InvalidChange,
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "live_full")]
    LiveFull,
    #[serde(rename = "live_ended")]
    LiveEnded,
    #[serde(rename = "version_cap")]
    VersionCap,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl DocErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::NotADocument => "not_a_document",
            Self::ReadOnly => "read_only",
            Self::MissingChanges => "missing_changes",
            Self::InvalidChange => "invalid_change",
            Self::TooLarge => "too_large",
            Self::LiveFull => "live_full",
            Self::LiveEnded => "live_ended",
            Self::VersionCap => "version_cap",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for DocErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocJoinParams {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub have: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocJoinResult {
    pub live_id: DocLiveId,
    pub writer_id: u64,
    pub can_write: bool,
    pub head: u64,
    pub parts: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocKeepParams {
    pub artifact_id: ArtifactId,
    pub numbers: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocKeepResult {
    pub can_write: bool,
    pub writers: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPersonKeyResult {
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPartParams {
    pub live_id: DocLiveId,
    pub part: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPartResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChangeParams {
    pub live_id: DocLiveId,
    pub data: String,
    pub piece: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChangeResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocPersonKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "invited")]
    Invited,
    #[serde(rename = "guest")]
    Guest,
}
impl DocPersonKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Agent => "agent",
            Self::Invited => "invited",
            Self::Guest => "guest",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPerson {
    pub kind: DocPersonKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPresenceParams {
    pub live_id: DocLiveId,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocDoneParams {
    pub live_id: DocLiveId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocDoneResult {
    pub version: ArtifactVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocLeaveParams {
    pub live_id: DocLiveId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocChanged {
    pub live_id: DocLiveId,
    pub seq: u64,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<bool>,
    pub by: DocPerson,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocPresence {
    pub live_id: DocLiveId,
    pub writer_id: u64,
    pub by: DocPerson,
    pub here: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DocEndReason {
    #[serde(rename = "access_ended")]
    AccessEnded,
    #[serde(rename = "removed")]
    Removed,
    #[serde(rename = "behind")]
    Behind,
    #[serde(rename = "reload")]
    Reload,
}
impl DocEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccessEnded => "access_ended",
            Self::Removed => "removed",
            Self::Behind => "behind",
            Self::Reload => "reload",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocEnded {
    pub live_id: DocLiveId,
    pub reason: DocEndReason,
}
pub type CloudReleaseId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "username_needed")]
    UsernameNeeded,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "folder_not_found")]
    FolderNotFound,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "library_limit_reached")]
    LibraryLimitReached,
    #[serde(rename = "version_cap")]
    VersionCap,
    #[serde(rename = "unpublished_versions")]
    UnpublishedVersions,
    #[serde(rename = "page_not_found")]
    PageNotFound,
    #[serde(rename = "release_not_found")]
    ReleaseNotFound,
    #[serde(rename = "save_not_found")]
    SaveNotFound,
    #[serde(rename = "person_not_found")]
    PersonNotFound,
    #[serde(rename = "draft_not_found")]
    DraftNotFound,
    #[serde(rename = "stale_change")]
    StaleChange,
    #[serde(rename = "access_changed")]
    AccessChanged,
    #[serde(rename = "shared_content_stays")]
    SharedContentStays,
    #[serde(rename = "address_taken")]
    AddressTaken,
    #[serde(rename = "not_publishable")]
    NotPublishable,
    #[serde(rename = "copies_off")]
    CopiesOff,
    #[serde(rename = "page_too_large")]
    PageTooLarge,
    #[serde(rename = "page_limit_reached")]
    PageLimitReached,
    #[serde(rename = "publishing_paused")]
    PublishingPaused,
    #[serde(rename = "page_stopped")]
    PageStopped,
    #[serde(rename = "not_live")]
    NotLive,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "already_published")]
    AlreadyPublished,
    #[serde(rename = "already_invited")]
    AlreadyInvited,
    #[serde(rename = "not_confirmed")]
    NotConfirmed,
    #[serde(rename = "publish_unconfirmed")]
    PublishUnconfirmed,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "page_storage_unavailable")]
    PageStorageUnavailable,
    #[serde(rename = "page_audit_unavailable")]
    PageAuditUnavailable,
}
impl PageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::UsernameNeeded => "username_needed",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::FolderNotFound => "folder_not_found",
            Self::ProjectNotFound => "project_not_found",
            Self::LibraryLimitReached => "library_limit_reached",
            Self::VersionCap => "version_cap",
            Self::UnpublishedVersions => "unpublished_versions",
            Self::PageNotFound => "page_not_found",
            Self::ReleaseNotFound => "release_not_found",
            Self::SaveNotFound => "save_not_found",
            Self::PersonNotFound => "person_not_found",
            Self::DraftNotFound => "draft_not_found",
            Self::StaleChange => "stale_change",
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
            Self::NotAllowed => "not_allowed",
            Self::AlreadyPublished => "already_published",
            Self::AlreadyInvited => "already_invited",
            Self::NotConfirmed => "not_confirmed",
            Self::PublishUnconfirmed => "publish_unconfirmed",
            Self::RequestConflict => "request_conflict",
            Self::PageStorageUnavailable => "page_storage_unavailable",
            Self::PageAuditUnavailable => "page_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for PageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageRole {
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "build")]
    Build,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageState {
    #[serde(rename = "unpublished")]
    Unpublished,
    #[serde(rename = "live")]
    Live,
    #[serde(rename = "down")]
    Down,
    #[serde(rename = "stopped")]
    Stopped,
}
impl PageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpublished => "unpublished",
            Self::Live => "live",
            Self::Down => "down",
            Self::Stopped => "stopped",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSummary {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    pub kind: PageKind,
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub state: PageState,
    pub access: PageAccess,
    pub role: PageRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<CloudReleaseId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<u64>,
    pub change: u64,
    pub seen: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageOptions {
    pub copies: bool,
    pub searchable: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAnyoneRole {
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageAnyoneRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAccessFixed {
    #[serde(rename = "shared_content")]
    SharedContent,
}
impl PageAccessFixed {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SharedContent => "shared_content",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageLive {
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    pub summary: PageSummary,
    pub options: PageOptions,
    pub live: PageLive,
    pub badge: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_unlock: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_fixed: Option<PageAccessFixed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<PageDraft>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDraft {
    pub release: CloudReleaseId,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub at: u64,
    pub has_live: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageListResult {
    pub pages: Vec<PageSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFindParams {
    pub artifact_id: ArtifactId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFindResult {
    pub artifact_id: ArtifactId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReadParams {
    pub page_id: CloudPageId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageResult {
    pub page: Page,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChangeResult {
    pub request_id: String,
    pub page: Page,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudLimitName {
    #[serde(rename = "stored_bytes")]
    StoredBytes,
    #[serde(rename = "pages")]
    Pages,
    #[serde(rename = "live_bytes")]
    LiveBytes,
    #[serde(rename = "people_at_once")]
    PeopleAtOnce,
    #[serde(rename = "publishes_per_day")]
    PublishesPerDay,
    #[serde(rename = "page_opens_per_day")]
    PageOpensPerDay,
    #[serde(rename = "live_seconds_per_month")]
    LiveSecondsPerMonth,
    #[serde(rename = "devices")]
    Devices,
    #[serde(rename = "webhook_addresses")]
    WebhookAddresses,
}
impl CloudLimitName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StoredBytes => "stored_bytes",
            Self::Pages => "pages",
            Self::LiveBytes => "live_bytes",
            Self::PeopleAtOnce => "people_at_once",
            Self::PublishesPerDay => "publishes_per_day",
            Self::PageOpensPerDay => "page_opens_per_day",
            Self::LiveSecondsPerMonth => "live_seconds_per_month",
            Self::Devices => "devices",
            Self::WebhookAddresses => "webhook_addresses",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudLimitDetails {
    pub limit: CloudLimitName,
    pub allowed: u64,
    pub used: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_helps: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub while_new: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublishingPausedDetails {
    pub for_everyone: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageChangedDetails {
    pub seen: u64,
    pub change: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<CloudReleaseId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<PagePersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageFirst {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub access: PageAccess,
    pub options: PageOptions,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePublishParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<PageFirst>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<CloudPageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_change: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReleasesParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRelease {
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_version: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_live_at: Option<u64>,
    pub live: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReleasesResult {
    pub releases: Vec<PageRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_draft: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetAccessParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageReplaceLinkParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetOptionsParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
    pub options: PageOptions,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetLiveParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_live_change: u64,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<PageAnyoneRole>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetServerUnlockParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub on: bool,
    pub confirmed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageTakeDownParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDeleteParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub expected_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageDeleteResult {
    pub request_id: String,
    pub page_id: CloudPageId,
}
pub type PagePersonId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PagePersonState {
    #[serde(rename = "joined")]
    Joined,
    #[serde(rename = "invited")]
    Invited,
    #[serde(rename = "waiting_for_key")]
    WaitingForKey,
}
impl PagePersonState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Invited => "invited",
            Self::WaitingForKey => "waiting_for_key",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePerson {
    pub person_id: PagePersonId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    pub role: PageRole,
    pub state: PagePersonState,
    pub here: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_code: Option<String>,
    pub change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePeopleParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePeopleResult {
    pub people: Vec<PagePerson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageInviteRole {
    #[serde(rename = "build")]
    Build,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "view")]
    View,
}
impl PageInviteRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Edit => "edit",
            Self::Comment => "comment",
            Self::View => "view",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageInviteParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub email: String,
    pub role: PageInviteRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSetRoleParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub person_id: PagePersonId,
    pub expected_person_change: u64,
    pub role: PageInviteRole,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRemovePersonParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub person_id: PagePersonId,
    pub expected_person_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePersonResult {
    pub request_id: String,
    pub person: PagePerson,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRemovePersonResult {
    pub request_id: String,
    pub person_id: PagePersonId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCopyParams {
    pub request_id: String,
    pub url: String,
    pub place: ArtifactPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCheckOutParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<ArtifactVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageArtifactResult {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub release: CloudReleaseId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStandingParams {
    pub page_id: CloudPageId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageLiveRelease {
    pub release: CloudReleaseId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<PagePersonId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStandingResult {
    pub page_id: CloudPageId,
    pub seen: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<ArtifactId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newest: Option<ArtifactVersion>,
    pub has_live: bool,
    pub published: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merging: Option<ArtifactVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<PageLiveRelease>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<PagePersonId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PagePublishDraftParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<CloudReleaseId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageCloseDraftParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub release: CloudReleaseId,
}
pub type PageSaveId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSavesParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSave {
    pub save_id: PageSaveId,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageSavesResult {
    pub saves: Vec<PageSave>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreSaveParams {
    pub request_id: String,
    pub page_id: CloudPageId,
    pub save_id: PageSaveId,
    pub expected_live_change: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageRestoreSaveResult {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced: Option<PageSave>,
    pub page: Page,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitsParams {
    pub page_id: CloudPageId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitDay {
    pub day: String,
    pub visits: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageVisitsResult {
    pub days: Vec<PageVisitDay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CopiesErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "computer_not_found")]
    ComputerNotFound,
    #[serde(rename = "copy_not_found")]
    CopyNotFound,
    #[serde(rename = "not_copyable")]
    NotCopyable,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "copy_unreadable")]
    CopyUnreadable,
    #[serde(rename = "copies_storage_unavailable")]
    CopiesStorageUnavailable,
    #[serde(rename = "copies_audit_unavailable")]
    CopiesAuditUnavailable,
}
impl CopiesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyMissing => "account_key_missing",
            Self::ArtifactNotFound => "artifact_not_found",
            Self::ComputerNotFound => "computer_not_found",
            Self::CopyNotFound => "copy_not_found",
            Self::NotCopyable => "not_copyable",
            Self::RequestConflict => "request_conflict",
            Self::CopyUnreadable => "copy_unreadable",
            Self::CopiesStorageUnavailable => "copies_storage_unavailable",
            Self::CopiesAuditUnavailable => "copies_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for CopiesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CopiesState {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "copying")]
    Copying,
    #[serde(rename = "up_to_date")]
    UpToDate,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "full")]
    Full,
    #[serde(rename = "stopping")]
    Stopping,
}
impl CopiesState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Copying => "copying",
            Self::UpToDate => "up_to_date",
            Self::Waiting => "waiting",
            Self::Full => "full",
            Self::Stopping => "stopping",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesStatus {
    pub state: CopiesState,
    pub waiting: u64,
    pub copied: u64,
    pub only_here: u64,
    pub failed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_copied_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesSetParams {
    pub request_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesSetArtifactParams {
    pub request_id: String,
    pub artifact_id: ArtifactId,
    pub copy: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesChangeResult {
    pub request_id: String,
    pub status: CopiesStatus,
}
pub type CloudDeviceId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyComputer {
    pub computer_id: CloudDeviceId,
    pub name: String,
    pub copies: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_copied_at: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesComputersParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesComputersResult {
    pub computers: Vec<CopyComputer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopyRow {
    pub artifact_id: ArtifactId,
    pub name: String,
    pub mime_type: String,
    pub kind: ArtifactKind,
    pub size: u64,
    pub version: ArtifactVersion,
    pub recorded_at: u64,
    pub copied_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesListParams {
    pub computer_id: CloudDeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesListResult {
    pub copies: Vec<CopyRow>,
    pub unreadable: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactCopyState {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "only_here")]
    OnlyHere,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "copied")]
    Copied,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "not_copyable")]
    NotCopyable,
}
impl ArtifactCopyState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OnlyHere => "only_here",
            Self::Waiting => "waiting",
            Self::Copied => "copied",
            Self::Failed => "failed",
            Self::NotCopyable => "not_copyable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCopy {
    pub artifact_id: ArtifactId,
    pub state: ArtifactCopyState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesFindParams {
    pub artifact_ids: Vec<ArtifactId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesFindResult {
    pub copies: Vec<ArtifactCopy>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesReadResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CopiesReadParams {
    pub computer_id: CloudDeviceId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub offset: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountKeyErrorCode {
    #[serde(rename = "not_available_yet")]
    NotAvailableYet,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
    #[serde(rename = "account_key_exists")]
    AccountKeyExists,
    #[serde(rename = "account_key_missing")]
    AccountKeyMissing,
    #[serde(rename = "account_key_replaced")]
    AccountKeyReplaced,
    #[serde(rename = "approval_not_found")]
    ApprovalNotFound,
    #[serde(rename = "approval_number_wrong")]
    ApprovalNumberWrong,
    #[serde(rename = "recovery_code_missing")]
    RecoveryCodeMissing,
    #[serde(rename = "recovery_code_needed")]
    RecoveryCodeNeeded,
    #[serde(rename = "recovery_code_wrong")]
    RecoveryCodeWrong,
    #[serde(rename = "device_not_found")]
    DeviceNotFound,
    #[serde(rename = "last_device")]
    LastDevice,
    #[serde(rename = "not_confirmed")]
    NotConfirmed,
    #[serde(rename = "request_conflict")]
    RequestConflict,
    #[serde(rename = "account_key_storage_unavailable")]
    AccountKeyStorageUnavailable,
    #[serde(rename = "account_key_audit_unavailable")]
    AccountKeyAuditUnavailable,
}
impl AccountKeyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotAvailableYet => "not_available_yet",
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
            Self::AccountKeyExists => "account_key_exists",
            Self::AccountKeyMissing => "account_key_missing",
            Self::AccountKeyReplaced => "account_key_replaced",
            Self::ApprovalNotFound => "approval_not_found",
            Self::ApprovalNumberWrong => "approval_number_wrong",
            Self::RecoveryCodeMissing => "recovery_code_missing",
            Self::RecoveryCodeNeeded => "recovery_code_needed",
            Self::RecoveryCodeWrong => "recovery_code_wrong",
            Self::DeviceNotFound => "device_not_found",
            Self::LastDevice => "last_device",
            Self::NotConfirmed => "not_confirmed",
            Self::RequestConflict => "request_conflict",
            Self::AccountKeyStorageUnavailable => "account_key_storage_unavailable",
            Self::AccountKeyAuditUnavailable => "account_key_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for AccountKeyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountKeyState {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "changing")]
    Changing,
    #[serde(rename = "replaced")]
    Replaced,
}
impl AccountKeyState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Missing => "missing",
            Self::Waiting => "waiting",
            Self::Ready => "ready",
            Self::Changing => "changing",
            Self::Replaced => "replaced",
        }
    }
}
pub type AccountApprovalId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRequest {
    pub approval_id: AccountApprovalId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    pub confirmed: bool,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyStatus {
    pub state: AccountKeyState,
    pub server_access: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<AccountKeyRequest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_code_waiting: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRequestParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyChangeResult {
    pub request_id: String,
    pub status: AccountKeyStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRecoverParams {
    pub request_id: String,
    pub recovery_code: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AccountDeviceKind {
    #[serde(rename = "computer")]
    Computer,
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "browser")]
    Browser,
}
impl AccountDeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Computer => "computer",
            Self::Phone => "phone",
            Self::Browser => "browser",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountApproval {
    pub approval_id: AccountApprovalId,
    pub device_name: String,
    pub kind: AccountDeviceKind,
    pub number: String,
    pub asked_at: u64,
    pub expires_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApprovalsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApprovalsResult {
    pub approvals: Vec<AccountApproval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_pending: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyApproveParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
    pub number: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyConfirmParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
    pub number: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDenyParams {
    pub request_id: String,
    pub approval_id: AccountApprovalId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDevice {
    pub device_id: CloudDeviceId,
    pub name: String,
    pub kind: AccountDeviceKind,
    pub this_device: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<bool>,
    pub signed_in: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDevicesParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyDevicesResult {
    pub devices: Vec<AccountDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeySignOutDeviceParams {
    pub request_id: String,
    pub device_id: CloudDeviceId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyRemoveDeviceParams {
    pub request_id: String,
    pub device_id: CloudDeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyReplaceCodeParams {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyAcceptReplacedParams {
    pub request_id: String,
    pub version: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeySetServerAccessParams {
    pub request_id: String,
    pub on: bool,
    pub confirmed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlock {
    pub at: u64,
    pub what: String,
    pub task: String,
    pub allowed: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlocksParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ListCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountKeyUnlocksResult {
    pub unlocks: Vec<AccountKeyUnlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ListCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudUsageErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "nessa_cloud_not_configured")]
    NessaCloudNotConfigured,
    #[serde(rename = "nessa_cloud_not_connected")]
    NessaCloudNotConnected,
    #[serde(rename = "nessa_cloud_upstream_unavailable")]
    NessaCloudUpstreamUnavailable,
}
impl CloudUsageErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::NessaCloudNotConfigured => "nessa_cloud_not_configured",
            Self::NessaCloudNotConnected => "nessa_cloud_not_connected",
            Self::NessaCloudUpstreamUnavailable => "nessa_cloud_upstream_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for CloudUsageErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudUsageAmount {
    pub used: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudUsage {
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub needs_username: bool,
    pub tier: NessaCloudTier,
    pub publishing: String,
    pub pages: CloudUsageAmount,
    pub live_seconds: CloudUsageAmount,
    pub stored_bytes: CloudUsageAmount,
    pub publishes_today: CloudUsageAmount,
    pub live_bytes: u64,
    pub page_bytes: u64,
    pub read_at: u64,
}
