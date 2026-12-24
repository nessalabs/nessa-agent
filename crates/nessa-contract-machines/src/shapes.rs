#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalModeChoice, BudgetPeriod, FollowId, NativeHooksChoice, ProductGrant,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHooksAgent {
    #[serde(rename = "claude")]
    Claude,
    #[serde(rename = "codex")]
    Codex,
}
impl NativeHooksAgent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentModelOption {
    pub model_id: String,
    pub display_name: String,
    pub max_context_window_tokens: u64,
    pub reasoning: bool,
    pub image_input: bool,
    pub approval_modes: Vec<ApprovalModeChoice>,
    pub effort_levels: Vec<String>,
    pub fast_mode: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentOption {
    pub agent: String,
    pub default_model: String,
    pub models: Vec<AgentModelOption>,
    pub launch_source: AgentStartedSource,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentLaunchSource {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "mock")]
    Mock,
}
impl AgentLaunchSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentStartedSource {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "mock")]
    Mock,
    #[serde(rename = "mockMissing")]
    MockMissing,
}
impl AgentStartedSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mock => "mock",
            Self::MockMissing => "mockMissing",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunchSourceChoice {
    pub agent: String,
    pub source: AgentLaunchSource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetLaunchSourceParams {
    pub request_id: String,
    pub agent: String,
    pub source: AgentLaunchSource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetLaunchSourceResult {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsApplyLaunchSourcesParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsApplyLaunchSourcesResult {
    pub restarting: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetNativeHooksParams {
    pub request_id: String,
    pub agent: NativeHooksAgent,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetNativeHooksResult {
    pub request_id: String,
    pub agent: NativeHooksAgent,
    pub enabled: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsListResult {
    pub agents: Vec<AgentOption>,
    pub default_agent: String,
    pub native_hooks: AgentsNativeHooks,
    pub launch_sources: Vec<AgentLaunchSourceChoice>,
    pub runtimes: Vec<AgentRuntimeStatus>,
    pub catalog: AgentCatalogStatus,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
pub type GatewayEpoch = String;
pub type CatalogSnapshotId = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentCatalogStatus {
    pub revision: u64,
    pub source: String,
    pub override_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_problem: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeState {
    #[serde(rename = "resolving")]
    Resolving,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "missing")]
    Missing,
    #[serde(rename = "unresolved")]
    Unresolved,
    #[serde(rename = "outdated")]
    Outdated,
    #[serde(rename = "blocked")]
    Blocked,
    #[serde(rename = "shadowed")]
    Shadowed,
    #[serde(rename = "invalid")]
    Invalid,
    #[serde(rename = "managed")]
    Managed,
}
impl AgentRuntimeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Resolving => "resolving",
            Self::Ready => "ready",
            Self::Missing => "missing",
            Self::Unresolved => "unresolved",
            Self::Outdated => "outdated",
            Self::Blocked => "blocked",
            Self::Shadowed => "shadowed",
            Self::Invalid => "invalid",
            Self::Managed => "managed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeInvalidReason {
    #[serde(rename = "pinned_missing")]
    PinnedMissing,
    #[serde(rename = "not_regular_file")]
    NotRegularFile,
    #[serde(rename = "not_executable")]
    NotExecutable,
    #[serde(rename = "unsafe_folder")]
    UnsafeFolder,
    #[serde(rename = "temporary_folder")]
    TemporaryFolder,
    #[serde(rename = "unsupported_shim")]
    UnsupportedShim,
    #[serde(rename = "version_unreadable")]
    VersionUnreadable,
}
impl AgentRuntimeInvalidReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PinnedMissing => "pinned_missing",
            Self::NotRegularFile => "not_regular_file",
            Self::NotExecutable => "not_executable",
            Self::UnsafeFolder => "unsafe_folder",
            Self::TemporaryFolder => "temporary_folder",
            Self::UnsupportedShim => "unsupported_shim",
            Self::VersionUnreadable => "version_unreadable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeNote {
    pub kind: AgentRuntimeNoteKind,
    pub names: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeNoteKind {
    #[serde(rename = "anthropic_model_in_settings")]
    AnthropicModelInSettings,
    #[serde(rename = "provider_credentials_in_shell")]
    ProviderCredentialsInShell,
}
impl AgentRuntimeNoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnthropicModelInSettings => "anthropic_model_in_settings",
            Self::ProviderCredentialsInShell => "provider_credentials_in_shell",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeStatus {
    pub agent: String,
    pub state: AgentRuntimeState,
    pub provisional: bool,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newer_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<AgentRuntimeInvalidReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<AgentRuntimeNote>>,
    pub generation: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRuntimeStatusResult {
    pub agents: Vec<AgentRuntimeStatus>,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRecheckRuntimesParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub agent: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeGeneration {
    pub agent: String,
    pub generation: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsRecheckRuntimesResult {
    pub generations: Vec<AgentRuntimeGeneration>,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetExecutablePathParams {
    pub agent: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub path: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetExecutablePathResult {
    pub status: AgentRuntimeStatus,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetEnabledParams {
    pub agent: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_digest: Option<String>,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsSetEnabledResult {
    pub agent: String,
    pub enabled: bool,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeCommandErrorCode {
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "agent_executable_invalid")]
    AgentExecutableInvalid,
    #[serde(rename = "rate_limited")]
    RateLimited,
    #[serde(rename = "agent_runtime_managed")]
    AgentRuntimeManaged,
    #[serde(rename = "agent_runtime_storage_failed")]
    AgentRuntimeStorageFailed,
    #[serde(rename = "agent_runtime_audit_failed")]
    AgentRuntimeAuditFailed,
    #[serde(rename = "conversations_not_configured")]
    ConversationsNotConfigured,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "not_a_catalog_agent")]
    NotACatalogAgent,
    #[serde(rename = "launch_changed")]
    LaunchChanged,
    #[serde(rename = "gateway_cannot_restart")]
    GatewayCannotRestart,
}
impl AgentRuntimeCommandErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RequestReused => "request_reused",
            Self::AgentExecutableInvalid => "agent_executable_invalid",
            Self::RateLimited => "rate_limited",
            Self::AgentRuntimeManaged => "agent_runtime_managed",
            Self::AgentRuntimeStorageFailed => "agent_runtime_storage_failed",
            Self::AgentRuntimeAuditFailed => "agent_runtime_audit_failed",
            Self::ConversationsNotConfigured => "conversations_not_configured",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::NotACatalogAgent => "not_a_catalog_agent",
            Self::LaunchChanged => "launch_changed",
            Self::GatewayCannotRestart => "gateway_cannot_restart",
        }
    }
}
impl nessa_product_values::ErrorCode for AgentRuntimeCommandErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentExecutableInvalidDetails {
    pub reason: AgentRuntimeInvalidReason,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeRateLimitedDetails {
    pub retry_after_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsNativeHooks {
    pub claude: NativeHooksChoice,
    pub codex: NativeHooksChoice,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsDescribeResult {
    pub agents: Vec<AgentDescription>,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentLaunch {
    pub program: String,
    pub arguments: Vec<String>,
    pub launch_digest: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentDescription {
    pub name: String,
    pub kind: String,
    pub display_name: String,
    pub needs_sign_in: bool,
    pub account_kinds: Vec<AgentAccountKind>,
    pub credential: String,
    pub native_hooks: bool,
    pub has_mock: bool,
    pub own_sign_in: bool,
    pub terminal_sign_in: String,
    pub usage_limits: bool,
    pub offered_at_setup: bool,
    pub catalog_provider: String,
    pub model_maker: String,
    pub runs_team_profiles: bool,
    pub mark: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
    pub sign_in_art: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_hint: Option<String>,
    pub terminal_apps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundled_entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundled_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer_default_model: Option<String>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<AgentLaunch>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountKind {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "folder")]
    Folder,
    #[serde(rename = "apiKey")]
    ApiKey,
}
impl AgentAccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Folder => "folder",
            Self::ApiKey => "apiKey",
        }
    }
}
pub type AgentAccountId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountState {
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "removing")]
    Removing,
}
impl AgentAccountState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Removing => "removing",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountSignIn {
    #[serde(rename = "signedIn")]
    SignedIn,
    #[serde(rename = "signedOut")]
    SignedOut,
    #[serde(rename = "unknown")]
    Unknown,
}
impl AgentAccountSignIn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedIn => "signedIn",
            Self::SignedOut => "signedOut",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccount {
    pub id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
    pub state: AgentAccountState,
    pub sign_in: AgentAccountSignIn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_expires_at: Option<u64>,
    pub is_default: bool,
    pub revision: u64,
    pub key_set: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountErrorCode {
    #[serde(rename = "account_store_unavailable")]
    AccountStoreUnavailable,
    #[serde(rename = "account_not_found")]
    AccountNotFound,
    #[serde(rename = "account_not_active")]
    AccountNotActive,
    #[serde(rename = "account_limit_reached")]
    AccountLimitReached,
    #[serde(rename = "label_taken")]
    LabelTaken,
    #[serde(rename = "agent_not_installed")]
    AgentNotInstalled,
    #[serde(rename = "agent_unavailable")]
    AgentUnavailable,
    #[serde(rename = "agent_signs_in_with_its_provider")]
    AgentSignsInWithItsProvider,
}
impl AgentAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccountStoreUnavailable => "account_store_unavailable",
            Self::AccountNotFound => "account_not_found",
            Self::AccountNotActive => "account_not_active",
            Self::AccountLimitReached => "account_limit_reached",
            Self::LabelTaken => "label_taken",
            Self::AgentNotInstalled => "agent_not_installed",
            Self::AgentUnavailable => "agent_unavailable",
            Self::AgentSignsInWithItsProvider => "agent_signs_in_with_its_provider",
        }
    }
}
impl nessa_product_values::ErrorCode for AgentAccountErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKey {
    pub agent: String,
    pub saved: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeys {
    pub keys: Vec<AwayKey>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeySaveParams {
    pub request_id: String,
    pub agent: String,
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeyForgetParams {
    pub request_id: String,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeyLendParams {
    pub request_id: String,
    pub agent: String,
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwayKeyErrorCode {
    #[serde(rename = "away_key_not_taken")]
    AwayKeyNotTaken,
    #[serde(rename = "away_key_storage_unavailable")]
    AwayKeyStorageUnavailable,
    #[serde(rename = "away_key_audit_unavailable")]
    AwayKeyAuditUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
}
impl AwayKeyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::AwayKeyStorageUnavailable => "away_key_storage_unavailable",
            Self::AwayKeyAuditUnavailable => "away_key_audit_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}
impl nessa_product_values::ErrorCode for AwayKeyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountListResult {
    pub accounts: Vec<AgentAccount>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountAddParams {
    pub request_id: String,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountRenameParams {
    pub id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountRemoveParams {
    pub id: AgentAccountId,
    pub agent: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSignInCommandParams {
    pub id: AgentAccountId,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSignInCommandResult {
    pub program: String,
    pub args: Vec<String>,
    pub environment: Vec<AgentAccountVariable>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountVariable {
    pub name: String,
    pub value: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSetKeyParams {
    pub request_id: String,
    pub id: AgentAccountId,
    pub agent: String,
    pub key: String,
    pub expected_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountSetDefaultParams {
    pub id: AgentAccountId,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneEndpointParams {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneOwnerSource {
    pub owner_id: String,
    pub organization_id: String,
    pub membership_id: String,
    pub audience: String,
    pub credential_id: String,
    pub resource_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneConsent {
    pub class: String,
    pub grants: Vec<ProductGrant>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneDiscovery {
    pub source: PhoneOwnerSource,
    pub native_endpoint: String,
    pub gateway_key: Vec<u64>,
    pub consent: PhoneConsent,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneOriginal {
    pub request_id: Vec<u64>,
    pub discovery: PhoneDiscovery,
    pub device_key: [u8; 32],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAuthorizeParams {
    pub original: PhoneOriginal,
    pub signature: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneStatusParams {
    pub request_id: Vec<u64>,
    pub original_digest: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAuthorizationStatus {
    pub original: PhoneOriginal,
    pub original_digest: Vec<u64>,
    pub invitation_id: [u8; 16],
    pub consent_id: [u8; 16],
    pub generation: u64,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub phase: PairingOwnerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<PairingReceiver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<PairingTerminal>,
    pub cleanup_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_stopped: Option<PairingActivationStop>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingEnrollee {
    #[serde(rename = "device")]
    Device,
    #[serde(rename = "ownerPhone")]
    OwnerPhone,
    #[serde(rename = "gateway")]
    Gateway,
}
impl PairingEnrollee {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::OwnerPhone => "ownerPhone",
            Self::Gateway => "gateway",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingCreateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_person: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enrollee: Option<PairingEnrollee>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingInvitationParams {
    pub invitation_id: [u8; 16],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingApproveParams {
    pub invitation_id: [u8; 16],
    pub device_key: [u8; 32],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingOwnerPhase {
    #[serde(rename = "available")]
    Available,
    #[serde(rename = "claimed")]
    Claimed,
    #[serde(rename = "approved")]
    Approved,
    #[serde(rename = "staging")]
    Staging,
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "terminal")]
    Terminal,
}
impl PairingOwnerPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Claimed => "claimed",
            Self::Approved => "approved",
            Self::Staging => "staging",
            Self::Active => "active",
            Self::Terminal => "terminal",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTerminalCause {
    #[serde(rename = "credential_revoked")]
    CredentialRevoked,
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "restarted")]
    Restarted,
}
impl PairingTerminalCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CredentialRevoked => "credential_revoked",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Restarted => "restarted",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingInitiatorKind {
    #[serde(rename = "local_operator")]
    LocalOperator,
    #[serde(rename = "principal")]
    Principal,
    #[serde(rename = "device")]
    Device,
    #[serde(rename = "system")]
    System,
}
impl PairingInitiatorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalOperator => "local_operator",
            Self::Principal => "principal",
            Self::Device => "device",
            Self::System => "system",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingInitiator {
    pub kind: PairingInitiatorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_key: Option<[u8; 32]>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingTerminal {
    pub cause: PairingTerminalCause,
    pub initiator: PairingInitiator,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingReceiver {
    pub receiver_id: String,
    pub access_epoch: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingOwnerStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_person: Option<bool>,
    pub invitation_id: [u8; 16],
    pub consent_id: [u8; 16],
    pub generation: u64,
    pub class: String,
    pub grant: ProductGrant,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub phase: PairingOwnerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_device_key: Option<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver: Option<PairingReceiver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<PairingTerminal>,
    pub cleanup_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introduction: Option<PairingIntroduction>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingIntroduction {
    pub source: String,
    pub device_name: String,
    pub platform: String,
    pub phone_key: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingWaiting {
    pub items: Vec<PairingOwnerStatus>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingActivationStop {
    #[serde(rename = "retryable")]
    Retryable,
    #[serde(rename = "permanent")]
    Permanent,
}
impl PairingActivationStop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retryable => "retryable",
            Self::Permanent => "permanent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingApproveResult {
    pub status: PairingOwnerStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_stopped: Option<PairingActivationStop>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingCreateResult {
    pub code: String,
    pub status: PairingOwnerStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingPendingResult {
    pub complete: bool,
    pub items: Vec<PairingOwnerStatus>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetLinkingParams {
    pub enabled: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingLinkingApply {
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "restarting")]
    Restarting,
}
impl PairingLinkingApply {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Restarting => "restarting",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetLinkingResult {
    pub enabled: bool,
    pub applies: PairingLinkingApply,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTunnelMode {
    #[serde(rename = "quick")]
    Quick,
    #[serde(rename = "named")]
    Named,
}
impl PairingTunnelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Named => "named",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetTunnelParams {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<PairingTunnelMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingSetTunnelResult {
    pub enabled: bool,
    pub mode: PairingTunnelMode,
    pub applies: PairingLinkingApply,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingTunnelStatus {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "failed")]
    Failed,
}
impl PairingTunnelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingTunnelResult {
    pub enabled: bool,
    pub mode: PairingTunnelMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    pub has_token: bool,
    pub ingress: String,
    pub status: PairingTunnelStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceMachine {
    pub hostname: String,
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub cpus: u64,
    pub cpu_permille: u64,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_used_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disks: Option<Vec<DeviceDisk>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceDisk {
    pub mount: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DevicesListResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<DeviceMachine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingErrorCode {
    #[serde(rename = "pairing_not_configured")]
    PairingNotConfigured,
    #[serde(rename = "pairing_not_found")]
    PairingNotFound,
    #[serde(rename = "pairing_slot_occupied")]
    PairingSlotOccupied,
    #[serde(rename = "pairing_capacity")]
    PairingCapacity,
    #[serde(rename = "pairing_conflict")]
    PairingConflict,
    #[serde(rename = "pairing_ineligible")]
    PairingIneligible,
    #[serde(rename = "pairing_busy")]
    PairingBusy,
    #[serde(rename = "pairing_unavailable")]
    PairingUnavailable,
    #[serde(rename = "pairing_address_in_use")]
    PairingAddressInUse,
    #[serde(rename = "pairing_audit_unavailable")]
    PairingAuditUnavailable,
    #[serde(rename = "pairing_linking_off")]
    PairingLinkingOff,
    #[serde(rename = "pairing_tunnel_incomplete")]
    PairingTunnelIncomplete,
}
impl PairingErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PairingNotConfigured => "pairing_not_configured",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
            Self::PairingCapacity => "pairing_capacity",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::PairingBusy => "pairing_busy",
            Self::PairingUnavailable => "pairing_unavailable",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::PairingAuditUnavailable => "pairing_audit_unavailable",
            Self::PairingLinkingOff => "pairing_linking_off",
            Self::PairingTunnelIncomplete => "pairing_tunnel_incomplete",
        }
    }
}
impl nessa_product_values::ErrorCode for PairingErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerEnrollParams {
    pub address: String,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerForgetParams {
    pub peer_key: [u8; 32],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerRelayParams {
    pub peer_key: [u8; 32],
    #[serde(deserialize_with = "Option::deserialize")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerFollowParams {
    pub peer_key: [u8; 32],
    pub conversations: Vec<String>,
    pub keep_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerFollowResult {
    pub peer_key: [u8; 32],
    pub conversations: Vec<String>,
    pub keep_bytes: u64,
    pub replica_reset: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerPhase {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "active")]
    Active,
    #[serde(rename = "revoked")]
    Revoked,
    #[serde(rename = "unreadable")]
    Unreadable,
}
impl PeerPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Revoked => "revoked",
            Self::Unreadable => "unreadable",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGateway {
    pub peer_key: [u8; 32],
    pub phase: PeerPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiver_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync: Option<PeerSync>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerSyncState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "synced")]
    Synced,
    #[serde(rename = "syncing")]
    Syncing,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "away")]
    Away,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "quota")]
    Quota,
}
impl PeerSyncState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Synced => "synced",
            Self::Syncing => "syncing",
            Self::Unreachable => "unreachable",
            Self::Away => "away",
            Self::Failed => "failed",
            Self::Quota => "quota",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerSync {
    pub state: PeerSyncState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversations: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerListResult {
    pub items: Vec<PeerGateway>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerErrorCode {
    #[serde(rename = "peer_not_configured")]
    PeerNotConfigured,
    #[serde(rename = "peer_not_found")]
    PeerNotFound,
    #[serde(rename = "peer_exists")]
    PeerExists,
    #[serde(rename = "peer_capacity")]
    PeerCapacity,
    #[serde(rename = "peer_busy")]
    PeerBusy,
    #[serde(rename = "peer_unreachable")]
    PeerUnreachable,
    #[serde(rename = "peer_invitation_refused")]
    PeerInvitationRefused,
    #[serde(rename = "peer_wrong_invitation")]
    PeerWrongInvitation,
    #[serde(rename = "peer_own_gateway")]
    PeerOwnGateway,
    #[serde(rename = "peer_unavailable")]
    PeerUnavailable,
    #[serde(rename = "peer_audit_unavailable")]
    PeerAuditUnavailable,
}
impl PeerErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PeerNotConfigured => "peer_not_configured",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerExists => "peer_exists",
            Self::PeerCapacity => "peer_capacity",
            Self::PeerBusy => "peer_busy",
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::PeerUnavailable => "peer_unavailable",
            Self::PeerAuditUnavailable => "peer_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for PeerErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultState {
    #[serde(rename = "unconfigured")]
    Unconfigured,
    #[serde(rename = "locked")]
    Locked,
    #[serde(rename = "unlocked")]
    Unlocked,
}
impl VaultState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unconfigured => "unconfigured",
            Self::Locked => "locked",
            Self::Unlocked => "unlocked",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultStatus {
    pub state: VaultState,
    pub short_password: bool,
    pub retry_after_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_code_set_at: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultPassphraseChangeState {
    #[serde(rename = "locked")]
    Locked,
}
impl VaultPassphraseChangeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPassphraseChangeStatus {
    pub state: VaultPassphraseChangeState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPassphraseParams {
    pub passphrase: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRecoveryCode {
    pub code: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultRecoveryCodeParams {
    pub code: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultErrorCode {
    #[serde(rename = "vault_unavailable")]
    VaultUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "vault_passphrase_policy")]
    VaultPassphrasePolicy,
    #[serde(rename = "vault_wrong_passphrase")]
    VaultWrongPassphrase,
    #[serde(rename = "vault_busy")]
    VaultBusy,
    #[serde(rename = "vault_cooldown")]
    VaultCooldown,
    #[serde(rename = "vault_session_closed")]
    VaultSessionClosed,
    #[serde(rename = "vault_session_owned")]
    VaultSessionOwned,
    #[serde(rename = "vault_already_configured")]
    VaultAlreadyConfigured,
    #[serde(rename = "vault_capacity")]
    VaultCapacity,
    #[serde(rename = "vault_audit_unavailable")]
    VaultAuditUnavailable,
    #[serde(rename = "vault_migration_unavailable")]
    VaultMigrationUnavailable,
    #[serde(rename = "vault_change_unchanged")]
    VaultChangeUnchanged,
    #[serde(rename = "vault_change_unchanged_audit_unavailable")]
    VaultChangeUnchangedAuditUnavailable,
    #[serde(rename = "vault_change_not_confirmed")]
    VaultChangeNotConfirmed,
    #[serde(rename = "vault_change_not_confirmed_audit_unavailable")]
    VaultChangeNotConfirmedAuditUnavailable,
    #[serde(rename = "vault_changed_audit_unavailable")]
    VaultChangedAuditUnavailable,
    #[serde(rename = "vault_device_key_missing")]
    VaultDeviceKeyMissing,
    #[serde(rename = "vault_device_key_unavailable")]
    VaultDeviceKeyUnavailable,
    #[serde(rename = "vault_recovery_code_needed")]
    VaultRecoveryCodeNeeded,
    #[serde(rename = "vault_recovery_code_invalid")]
    VaultRecoveryCodeInvalid,
    #[serde(rename = "vault_wrong_recovery_code")]
    VaultWrongRecoveryCode,
    #[serde(rename = "vault_recovery_code_not_confirmed")]
    VaultRecoveryCodeNotConfirmed,
    #[serde(rename = "vault_password_change_needed")]
    VaultPasswordChangeNeeded,
}
impl VaultErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultUnavailable => "vault_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::VaultBusy => "vault_busy",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultSessionClosed => "vault_session_closed",
            Self::VaultSessionOwned => "vault_session_owned",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultCapacity => "vault_capacity",
            Self::VaultAuditUnavailable => "vault_audit_unavailable",
            Self::VaultMigrationUnavailable => "vault_migration_unavailable",
            Self::VaultChangeUnchanged => "vault_change_unchanged",
            Self::VaultChangeUnchangedAuditUnavailable => {
                "vault_change_unchanged_audit_unavailable"
            }
            Self::VaultChangeNotConfirmed => "vault_change_not_confirmed",
            Self::VaultChangeNotConfirmedAuditUnavailable => {
                "vault_change_not_confirmed_audit_unavailable"
            }
            Self::VaultChangedAuditUnavailable => "vault_changed_audit_unavailable",
            Self::VaultDeviceKeyMissing => "vault_device_key_missing",
            Self::VaultDeviceKeyUnavailable => "vault_device_key_unavailable",
            Self::VaultRecoveryCodeNeeded => "vault_recovery_code_needed",
            Self::VaultRecoveryCodeInvalid => "vault_recovery_code_invalid",
            Self::VaultWrongRecoveryCode => "vault_wrong_recovery_code",
            Self::VaultRecoveryCodeNotConfirmed => "vault_recovery_code_not_confirmed",
            Self::VaultPasswordChangeNeeded => "vault_password_change_needed",
        }
    }
}
impl nessa_product_values::ErrorCode for VaultErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatSaveParams {
    pub token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BoatErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "boat_storage_unavailable")]
    BoatStorageUnavailable,
    #[serde(rename = "boat_resource_missing")]
    BoatResourceMissing,
    #[serde(rename = "boat_unreachable")]
    BoatUnreachable,
    #[serde(rename = "boat_worker_unavailable")]
    BoatWorkerUnavailable,
    #[serde(rename = "boat_environment_blocks_credentials")]
    BoatEnvironmentBlocksCredentials,
    #[serde(rename = "boat_sign_in_unavailable")]
    BoatSignInUnavailable,
}
impl BoatErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::InvalidRequest => "invalid_request",
            Self::BoatStorageUnavailable => "boat_storage_unavailable",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatUnreachable => "boat_unreachable",
            Self::BoatWorkerUnavailable => "boat_worker_unavailable",
            Self::BoatEnvironmentBlocksCredentials => "boat_environment_blocks_credentials",
            Self::BoatSignInUnavailable => "boat_sign_in_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for BoatErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatStatus {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<BoatSignInState>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoatSignInState {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent37SaveParams {
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Agent37ErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "agent37_not_configured")]
    Agent37NotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "agent37_storage_unavailable")]
    Agent37StorageUnavailable,
    #[serde(rename = "agent37_resource_missing")]
    Agent37ResourceMissing,
    #[serde(rename = "agent37_unreachable")]
    Agent37Unreachable,
    #[serde(rename = "agent37_unavailable")]
    Agent37Unavailable,
}
impl Agent37ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::Agent37NotConfigured => "agent37_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::Agent37StorageUnavailable => "agent37_storage_unavailable",
            Self::Agent37ResourceMissing => "agent37_resource_missing",
            Self::Agent37Unreachable => "agent37_unreachable",
            Self::Agent37Unavailable => "agent37_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for Agent37ErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Agent37Status {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Cloud {
    #[serde(rename = "boat")]
    Boat,
    #[serde(rename = "agent37")]
    Agent37,
}
impl Cloud {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Agent37 => "agent37",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudChooseParams {
    pub cloud: Cloud,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "cloud_not_configured")]
    CloudNotConfigured,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "cloud_storage_unavailable")]
    CloudStorageUnavailable,
}
impl CloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::InvalidRequest => "invalid_request",
            Self::CloudStorageUnavailable => "cloud_storage_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for CloudErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudChoice {
    pub cloud: Cloud,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "aws_setup_unavailable")]
    AwsSetupUnavailable,
    #[serde(rename = "aws_setup_not_open")]
    AwsSetupNotOpen,
    #[serde(rename = "aws_setup_moved_on")]
    AwsSetupMovedOn,
    #[serde(rename = "aws_profile_unknown")]
    AwsProfileUnknown,
    #[serde(rename = "aws_region_needed")]
    AwsRegionNeeded,
    #[serde(rename = "aws_denied")]
    AwsDenied,
    #[serde(rename = "aws_unavailable")]
    AwsUnavailable,
    #[serde(rename = "aws_stack_stuck")]
    AwsStackStuck,
    #[serde(rename = "aws_audit_unavailable")]
    AwsAuditUnavailable,
}
impl AwsSetupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::AwsSetupUnavailable => "aws_setup_unavailable",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AwsAuditUnavailable => "aws_audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for AwsSetupErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsProfileKind {
    #[serde(rename = "keys")]
    Keys,
    #[serde(rename = "singleSignOn")]
    SingleSignOn,
    #[serde(rename = "assumedRole")]
    AssumedRole,
    #[serde(rename = "process")]
    Process,
    #[serde(rename = "other")]
    Other,
}
impl AwsProfileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keys => "keys",
            Self::SingleSignOn => "singleSignOn",
            Self::AssumedRole => "assumedRole",
            Self::Process => "process",
            Self::Other => "other",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsProfile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    pub kind: AwsProfileKind,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsProfilesResult {
    pub profiles: Vec<AwsProfile>,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupStep {
    #[serde(rename = "looking")]
    Looking,
    #[serde(rename = "foreign")]
    Foreign,
    #[serde(rename = "offering")]
    Offering,
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "shown")]
    Shown,
    #[serde(rename = "executing")]
    Executing,
    #[serde(rename = "following")]
    Following,
    #[serde(rename = "protecting")]
    Protecting,
    #[serde(rename = "verifying")]
    Verifying,
    #[serde(rename = "removable")]
    Removable,
    #[serde(rename = "removing")]
    Removing,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "undone")]
    Undone,
    #[serde(rename = "notServing")]
    NotServing,
}
impl AwsSetupStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Looking => "looking",
            Self::Foreign => "foreign",
            Self::Offering => "offering",
            Self::Planning => "planning",
            Self::Shown => "shown",
            Self::Executing => "executing",
            Self::Following => "following",
            Self::Protecting => "protecting",
            Self::Verifying => "verifying",
            Self::Removable => "removable",
            Self::Removing => "removing",
            Self::Ready => "ready",
            Self::Undone => "undone",
            Self::NotServing => "notServing",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupOffer {
    #[serde(rename = "create")]
    Create,
    #[serde(rename = "update")]
    Update,
}
impl AwsSetupOffer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsChangeAction {
    #[serde(rename = "add")]
    Add,
    #[serde(rename = "modify")]
    Modify,
    #[serde(rename = "remove")]
    Remove,
}
impl AwsChangeAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Modify => "modify",
            Self::Remove => "remove",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsChange {
    pub action: AwsChangeAction,
    pub logical_id: String,
    pub kind: String,
    pub replaces: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupTrouble {
    pub code: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupView {
    pub setup: u64,
    pub run: u64,
    pub profile: String,
    pub region: String,
    pub release: String,
    pub step: AwsSetupStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<AwsSetupOffer>,
    pub changes: Vec<AwsChange>,
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<AwsSetupTrouble>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupResult {
    pub setup: AwsSetupView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<AwsSetupView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupBeginParams {
    pub profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupForm {
    pub gateway_address: String,
    pub admin_email: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupPlanParams {
    pub setup: u64,
    pub run: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<AwsSetupForm>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupPressParams {
    pub setup: u64,
    pub run: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupCloseParams {
    pub setup: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGatewayParams {
    pub setup: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGatewayResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_at: Option<String>,
    pub recorded: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxState {
    #[serde(rename = "asking")]
    Asking,
    #[serde(rename = "setting_up")]
    SettingUp,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "stopping")]
    Stopping,
    #[serde(rename = "sleeping")]
    Sleeping,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "removing")]
    Removing,
    #[serde(rename = "failed")]
    Failed,
}
impl CloudBoxState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asking => "asking",
            Self::SettingUp => "setting_up",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Sleeping => "sleeping",
            Self::Refused => "refused",
            Self::Removing => "removing",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxSummary {
    pub box_id: String,
    pub name: String,
    pub cloud: Cloud,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub state: CloudBoxState,
    pub may_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_for: Option<CloudBoxRefusedFor>,
    pub extra_machines: Vec<String>,
    pub lost_its_label: bool,
    pub on_another_account: bool,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxRefusedFor {
    #[serde(rename = "gone")]
    Gone,
    #[serde(rename = "another_machine")]
    AnotherMachine,
    #[serde(rename = "not_as_agreed")]
    NotAsAgreed,
    #[serde(rename = "lost_its_label")]
    LostItsLabel,
}
impl CloudBoxRefusedFor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::AnotherMachine => "another_machine",
            Self::NotAsAgreed => "not_as_agreed",
            Self::LostItsLabel => "lost_its_label",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudMachine {
    pub cloud: Cloud,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxCreateParams {
    pub box_id: String,
    pub name: String,
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxEnsureParams {
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxIdParams {
    pub box_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxRenameParams {
    pub box_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxesListResult {
    pub complete: bool,
    pub boxes: Vec<CloudBoxSummary>,
    pub other_machines: Vec<CloudMachine>,
    pub unread: Vec<Cloud>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxCreateResult {
    pub cloud_box: CloudBoxSummary,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxWakeResult {
    pub box_id: String,
    pub url: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxResult {
    pub cloud_box: CloudBoxSummary,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxDeleteResult {
    pub box_id: String,
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxRemoveParams {
    pub request_id: String,
    pub box_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxRemoveResult {
    pub request_id: String,
    pub box_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "cloud_not_configured")]
    CloudNotConfigured,
    #[serde(rename = "cloud_box_not_found")]
    CloudBoxNotFound,
    #[serde(rename = "cloud_box_already_exists")]
    CloudBoxAlreadyExists,
    #[serde(rename = "cloud_box_not_active")]
    CloudBoxNotActive,
    #[serde(rename = "cloud_box_active_work")]
    CloudBoxActiveWork,
    #[serde(rename = "cloud_box_in_use")]
    CloudBoxInUse,
    #[serde(rename = "cloud_box_stopping")]
    CloudBoxStopping,
    #[serde(rename = "cloud_box_still_running")]
    CloudBoxStillRunning,
    #[serde(rename = "cloud_box_being_removed")]
    CloudBoxBeingRemoved,
    #[serde(rename = "cloud_box_on_another_account")]
    CloudBoxOnAnotherAccount,
    #[serde(rename = "cloud_box_on_this_account")]
    CloudBoxOnThisAccount,
    #[serde(rename = "cloud_box_not_offered")]
    CloudBoxNotOffered,
    #[serde(rename = "cloud_box_not_running")]
    CloudBoxNotRunning,
    #[serde(rename = "cloud_box_held")]
    CloudBoxHeld,
    #[serde(rename = "cloud_box_sign_in_refused")]
    CloudBoxSignInRefused,
    #[serde(rename = "cloud_box_no_funds")]
    CloudBoxNoFunds,
    #[serde(rename = "cloud_box_account_not_ready")]
    CloudBoxAccountNotReady,
    #[serde(rename = "cloud_box_no_clear_answer")]
    CloudBoxNoClearAnswer,
    #[serde(rename = "cloud_box_several_machines")]
    CloudBoxSeveralMachines,
    #[serde(rename = "cloud_box_still_being_set_up")]
    CloudBoxStillBeingSetUp,
    #[serde(rename = "cloud_box_admission_refused")]
    CloudBoxAdmissionRefused,
    #[serde(rename = "cloud_box_machine_gone")]
    CloudBoxMachineGone,
    #[serde(rename = "cloud_box_another_machine")]
    CloudBoxAnotherMachine,
    #[serde(rename = "cloud_box_lost_its_label")]
    CloudBoxLostItsLabel,
    #[serde(rename = "cloud_box_image_missing")]
    CloudBoxImageMissing,
    #[serde(rename = "cloud_box_bootstrap_failed")]
    CloudBoxBootstrapFailed,
    #[serde(rename = "cloud_box_storage_unavailable")]
    CloudBoxStorageUnavailable,
}
impl CloudBoxErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::CloudNotConfigured => "cloud_not_configured",
            Self::CloudBoxNotFound => "cloud_box_not_found",
            Self::CloudBoxAlreadyExists => "cloud_box_already_exists",
            Self::CloudBoxNotActive => "cloud_box_not_active",
            Self::CloudBoxActiveWork => "cloud_box_active_work",
            Self::CloudBoxInUse => "cloud_box_in_use",
            Self::CloudBoxStopping => "cloud_box_stopping",
            Self::CloudBoxStillRunning => "cloud_box_still_running",
            Self::CloudBoxBeingRemoved => "cloud_box_being_removed",
            Self::CloudBoxOnAnotherAccount => "cloud_box_on_another_account",
            Self::CloudBoxOnThisAccount => "cloud_box_on_this_account",
            Self::CloudBoxNotOffered => "cloud_box_not_offered",
            Self::CloudBoxNotRunning => "cloud_box_not_running",
            Self::CloudBoxHeld => "cloud_box_held",
            Self::CloudBoxSignInRefused => "cloud_box_sign_in_refused",
            Self::CloudBoxNoFunds => "cloud_box_no_funds",
            Self::CloudBoxAccountNotReady => "cloud_box_account_not_ready",
            Self::CloudBoxNoClearAnswer => "cloud_box_no_clear_answer",
            Self::CloudBoxSeveralMachines => "cloud_box_several_machines",
            Self::CloudBoxStillBeingSetUp => "cloud_box_still_being_set_up",
            Self::CloudBoxAdmissionRefused => "cloud_box_admission_refused",
            Self::CloudBoxMachineGone => "cloud_box_machine_gone",
            Self::CloudBoxAnotherMachine => "cloud_box_another_machine",
            Self::CloudBoxLostItsLabel => "cloud_box_lost_its_label",
            Self::CloudBoxImageMissing => "cloud_box_image_missing",
            Self::CloudBoxBootstrapFailed => "cloud_box_bootstrap_failed",
            Self::CloudBoxStorageUnavailable => "cloud_box_storage_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for CloudBoxErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VmLifetimeMode {
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "after")]
    After,
}
impl VmLifetimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::After => "after",
        }
    }
}
pub type VmLifetimeSeconds = u64;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BoatRuntimeSelection {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "never")]
    Never,
    #[serde(rename = "after")]
    After,
}
impl BoatRuntimeSelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Never => "never",
            Self::After => "after",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteGateway {
    pub id: String,
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub local_port: u64,
    pub added_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteListResult {
    pub items: Vec<RemoteGateway>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RemoteErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "wrongGateway")]
    WrongGateway,
    #[serde(rename = "remote_already_added")]
    RemoteAlreadyAdded,
    #[serde(rename = "remote_not_found")]
    RemoteNotFound,
    #[serde(rename = "remote_limit")]
    RemoteLimit,
    #[serde(rename = "remote_no_port")]
    RemoteNoPort,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl RemoteErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::WrongGateway => "wrongGateway",
            Self::RemoteAlreadyAdded => "remote_already_added",
            Self::RemoteNotFound => "remote_not_found",
            Self::RemoteLimit => "remote_limit",
            Self::RemoteNoPort => "remote_no_port",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for RemoteErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteAddParams {
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteIdParams {
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteCredentialResult {
    pub id: String,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetChangeResult {
    pub revision: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BudgetErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "budget_subject_not_found")]
    BudgetSubjectNotFound,
    #[serde(rename = "budget_capacity")]
    BudgetCapacity,
    #[serde(rename = "budget_store_unavailable")]
    BudgetStoreUnavailable,
    #[serde(rename = "usage_window_too_long")]
    UsageWindowTooLong,
}
impl BudgetErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetCapacity => "budget_capacity",
            Self::BudgetStoreUnavailable => "budget_store_unavailable",
            Self::UsageWindowTooLong => "usage_window_too_long",
        }
    }
}
impl nessa_product_values::ErrorCode for BudgetErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetLimitView {
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
    pub limit_micros: CostMicros,
    pub spent_micros: CostMicros,
    pub reserved_micros: CostMicros,
    pub period_end_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_at_ms: Option<u64>,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetListResult {
    pub revision: u64,
    pub limits: Vec<BudgetLimitView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetRemoveParams {
    pub request_id: String,
    pub revision: u64,
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetScopeRef {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetSetParams {
    pub request_id: String,
    pub revision: u64,
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
    pub limit_micros: CostMicros,
}
pub type CostMicros = u64;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountChangeResult {
    pub request_id: String,
    pub applied: bool,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountClearKeyParams {
    pub request_id: String,
    pub revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelAccountErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_conflict")]
    RevisionConflict,
    #[serde(rename = "group_not_found")]
    GroupNotFound,
    #[serde(rename = "model_key_rejected")]
    ModelKeyRejected,
    #[serde(rename = "model_provider_unanswered")]
    ModelProviderUnanswered,
    #[serde(rename = "model_account_store_unavailable")]
    ModelAccountStoreUnavailable,
}
impl ModelAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionConflict => "revision_conflict",
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
            Self::ModelAccountStoreUnavailable => "model_account_store_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for ModelAccountErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountParams {
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountRevisionConflictDetails {
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountSetKeyParams {
    pub request_id: String,
    pub revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
    pub api_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountView {
    pub group_id: String,
    pub revision: u64,
    pub keys: Vec<ModelProviderName>,
    pub falls_back_to_organization: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelProviderName {
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "openai")]
    Openai,
}
impl ModelProviderName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageListResult {
    pub rows: Vec<ModelUsageRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelUsageOutcome {
    #[serde(rename = "settled")]
    Settled,
    #[serde(rename = "forfeit")]
    Forfeit,
    #[serde(rename = "refused_budget")]
    RefusedBudget,
    #[serde(rename = "refused_key_removed")]
    RefusedKeyRemoved,
    #[serde(rename = "provider_refused")]
    ProviderRefused,
}
impl ModelUsageOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Settled => "settled",
            Self::Forfeit => "forfeit",
            Self::RefusedBudget => "refused_budget",
            Self::RefusedKeyRemoved => "refused_key_removed",
            Self::ProviderRefused => "provider_refused",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageRow {
    pub request_id: String,
    pub conversation_id: String,
    pub execution_id: String,
    pub run_epoch: u64,
    pub store_incarnation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_request_id: Option<String>,
    pub owning_group_id: String,
    pub initiator_id: String,
    pub origin_kind: String,
    pub payer_kind: String,
    pub payer_id: String,
    pub payer_fallback: bool,
    pub provider: ModelProviderName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ModelUsageTokens>,
    pub cost_micros: u64,
    pub reserved_micros: u64,
    pub price_version: String,
    pub outcome: ModelUsageOutcome,
    pub admitted_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelUsageTokens {
    pub uncached_input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_read: u64,
    pub cache_write5m: u64,
    pub cache_write30m: u64,
    pub cache_write1h: u64,
    pub cache_write12h: u64,
    pub unsplit_input: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsplit_ceiling: Option<String>,
    pub server_tool_uses: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageRow {
    pub subject: BudgetScopeRef,
    pub cost_micros: CostMicros,
    pub requests: u64,
    pub turns: u64,
    pub chats_active: u64,
    pub chats_created: u64,
    pub issues_created: u64,
    pub issues_closed: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageSummaryParams {
    pub from: String,
    pub to: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageSummaryResult {
    pub from: String,
    pub to: String,
    pub as_of_ms: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub reconciled_through: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unattributed_micros: Option<CostMicros>,
    pub rows: Vec<UsageRow>,
    pub total: UsageRow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeCloud {
    #[serde(rename = "boat")]
    Boat,
    #[serde(rename = "modal")]
    Modal,
    #[serde(rename = "lambda")]
    Lambda,
}
impl ComputeCloud {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boat => "boat",
            Self::Modal => "modal",
            Self::Lambda => "lambda",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeReasonDetails {
    pub reason: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeErrorCode {
    #[serde(rename = "compute_not_configured")]
    ComputeNotConfigured,
    #[serde(rename = "compute_not_connected")]
    ComputeNotConnected,
    #[serde(rename = "compute_already_connected")]
    ComputeAlreadyConnected,
    #[serde(rename = "compute_in_use")]
    ComputeInUse,
    #[serde(rename = "compute_key_refused")]
    ComputeKeyRefused,
    #[serde(rename = "compute_account_refused")]
    ComputeAccountRefused,
    #[serde(rename = "compute_quota")]
    ComputeQuota,
    #[serde(rename = "compute_no_room")]
    ComputeNoRoom,
    #[serde(rename = "compute_shape_not_offered")]
    ComputeShapeNotOffered,
    #[serde(rename = "compute_out_of_bounds")]
    ComputeOutOfBounds,
    #[serde(rename = "compute_group_differs")]
    ComputeGroupDiffers,
    #[serde(rename = "compute_job_differs")]
    ComputeJobDiffers,
    #[serde(rename = "compute_rejected")]
    ComputeRejected,
    #[serde(rename = "compute_not_found")]
    ComputeNotFound,
    #[serde(rename = "compute_unavailable")]
    ComputeUnavailable,
    #[serde(rename = "compute_uncertain")]
    ComputeUncertain,
    #[serde(rename = "compute_left_running")]
    ComputeLeftRunning,
    #[serde(rename = "compute_unrecorded")]
    ComputeUnrecorded,
    #[serde(rename = "compute_storage_unavailable")]
    ComputeStorageUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
}
impl ComputeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ComputeNotConfigured => "compute_not_configured",
            Self::ComputeNotConnected => "compute_not_connected",
            Self::ComputeAlreadyConnected => "compute_already_connected",
            Self::ComputeInUse => "compute_in_use",
            Self::ComputeKeyRefused => "compute_key_refused",
            Self::ComputeAccountRefused => "compute_account_refused",
            Self::ComputeQuota => "compute_quota",
            Self::ComputeNoRoom => "compute_no_room",
            Self::ComputeShapeNotOffered => "compute_shape_not_offered",
            Self::ComputeOutOfBounds => "compute_out_of_bounds",
            Self::ComputeGroupDiffers => "compute_group_differs",
            Self::ComputeJobDiffers => "compute_job_differs",
            Self::ComputeRejected => "compute_rejected",
            Self::ComputeNotFound => "compute_not_found",
            Self::ComputeUnavailable => "compute_unavailable",
            Self::ComputeUncertain => "compute_uncertain",
            Self::ComputeLeftRunning => "compute_left_running",
            Self::ComputeUnrecorded => "compute_unrecorded",
            Self::ComputeStorageUnavailable => "compute_storage_unavailable",
            Self::VaultLocked => "vault_locked",
        }
    }
}
impl nessa_product_values::ErrorCode for ComputeErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAccount {
    pub cloud: ComputeCloud,
    pub connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_problem: Option<String>,
    pub ends_machines_itself: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAccounts {
    pub accounts: Vec<ComputeAccount>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeConnectParams {
    pub cloud: ComputeCloud,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeDisconnectParams {
    pub cloud: ComputeCloud,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_machines: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeCloudParams {
    pub cloud: ComputeCloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeOffer {
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    pub gpus: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents_per_hour: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeOffers {
    pub offers: Vec<ComputeOffer>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputePrice {
    pub cloud: ComputeCloud,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu: Option<String>,
    pub gpus: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_gib: Option<u64>,
    pub micros_per_hour: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputePrices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_on: Option<String>,
    pub prices: Vec<ComputePrice>,
    pub complete: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeMachineState {
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "stopping")]
    Stopping,
    #[serde(rename = "broken")]
    Broken,
}
impl ComputeMachineState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Ready => "ready",
            Self::Stopping => "stopping",
            Self::Broken => "broken",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeMachine {
    pub machine: u64,
    pub id: String,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    pub state: ComputeMachineState,
    pub ends_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroup {
    pub group: String,
    pub ready: bool,
    pub machines: Vec<ComputeMachine>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroupSummary {
    pub group: String,
    pub machines: u64,
    pub ready: bool,
    pub ends_at: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroups {
    pub groups: Vec<ComputeGroupSummary>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroupParams {
    pub cloud: ComputeCloud,
    pub group: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStartParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub size: u64,
    pub shape: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStopResult {
    pub stopped: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAddresses {
    pub addresses: Vec<ComputeAddress>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeAddress {
    pub machine: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeRunParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    pub seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeRunResult {
    pub code: i64,
    pub stdout: String,
    pub stderr: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeStartJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
    pub script: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeReadJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
    pub from: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeJobParams {
    pub cloud: ComputeCloud,
    pub group: String,
    pub machine: u64,
    pub job: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ComputeJobState {
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "ended")]
    Ended,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "lost")]
    Lost,
}
impl ComputeJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Ended => "ended",
            Self::Stopped => "stopped",
            Self::Lost => "lost",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeJobRead {
    pub state: ComputeJobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
    pub output: String,
    pub output_bytes: u64,
}
