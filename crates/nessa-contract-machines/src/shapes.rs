#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalMode, ApprovalModeChoice, BudgetPeriod, FollowId, NativeHooksChoice, ProductGrant,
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
    pub start_levels: Vec<String>,
    pub fast_mode: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlisted: Option<bool>,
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
    pub items: Vec<AgentOption>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeUpdate {
    #[serde(rename = "possible")]
    Possible,
    #[serde(rename = "running")]
    Running,
}
impl AgentRuntimeUpdate {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Possible => "possible",
            Self::Running => "running",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentRuntimeUpdateTrouble {
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed_out")]
    TimedOut,
    #[serde(rename = "not_enough")]
    NotEnough,
    #[serde(rename = "not_recorded")]
    NotRecorded,
}
impl AgentRuntimeUpdateTrouble {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::NotEnough => "not_enough",
            Self::NotRecorded => "not_recorded",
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
    pub update: Option<AgentRuntimeUpdate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_trouble: Option<AgentRuntimeUpdateTrouble>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<AgentRuntimeNote>>,
    pub generation: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsListRuntimesResult {
    pub items: Vec<AgentRuntimeStatus>,
    pub snapshot_id: CatalogSnapshotId,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsCheckRuntimesParams {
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
pub struct AgentsCheckRuntimesResult {
    pub generations: Vec<AgentRuntimeGeneration>,
    pub gateway_epoch: GatewayEpoch,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsUpdateRuntimesParams {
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
pub struct AgentsUpdateRuntimesResult {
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
    pub if_launch_digest: Option<String>,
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
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "busy")]
    Busy,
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
            Self::NotSupported => "not_supported",
            Self::Busy => "busy",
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
pub struct AgentsListDetailsResult {
    pub items: Vec<AgentDescription>,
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
    pub account_id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
    pub state: AgentAccountState,
    pub sign_in: AgentAccountSignIn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_expires_at_ms: Option<u64>,
    pub is_default: bool,
    pub revision: u64,
    pub key_set: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AgentAccountErrorCode {
    #[serde(rename = "unavailable")]
    Unavailable,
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
            Self::Unavailable => "unavailable",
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
    pub items: Vec<AwayKey>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeySetParams {
    pub request_id: String,
    pub agent: String,
    pub key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwayKeyDeleteParams {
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCard {
    pub agent: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionCopyStands {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "held")]
    Held,
    #[serde(rename = "open")]
    Open,
}
impl SessionCopyStands {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Held => "held",
            Self::Open => "open",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopy {
    pub stands: SessionCopyStands,
    #[serde(deserialize_with = "Option::deserialize")]
    pub trip: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub agents: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesGetParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesAddParams {
    pub request_id: String,
    pub session_id: String,
    pub trip: u64,
    pub project_id: String,
    pub card: SessionCard,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesOpenParams {
    pub request_id: String,
    pub session_id: String,
    pub trip: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesCloseParams {
    pub request_id: String,
    pub session_id: String,
    pub trip: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesDeleteParams {
    pub request_id: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesPackParams {
    pub request_id: String,
    pub session_id: String,
    pub trip: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCopiesPackResult {
    pub card: SessionCard,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionCopyErrorCode {
    #[serde(rename = "copy_at_work")]
    CopyAtWork,
    #[serde(rename = "copy_not_now")]
    CopyNotNow,
    #[serde(rename = "copy_unfit")]
    CopyUnfit,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl SessionCopyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CopyAtWork => "copy_at_work",
            Self::CopyNotNow => "copy_not_now",
            Self::CopyUnfit => "copy_unfit",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for SessionCopyErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionWork {
    #[serde(rename = "here")]
    Here,
    #[serde(rename = "going")]
    Going,
    #[serde(rename = "there")]
    There,
    #[serde(rename = "returning")]
    Returning,
}
impl SessionWork {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Going => "going",
            Self::There => "there",
            Self::Returning => "returning",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum FolderCallAction {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "list")]
    List,
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "write")]
    Write,
    #[serde(rename = "edit")]
    Edit,
}
impl FolderCallAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::List => "list",
            Self::Read => "read",
            Self::Write => "write",
            Self::Edit => "edit",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCall {
    pub call_id: String,
    pub session_id: String,
    pub action: FolderCallAction,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCallsTakeParams {
    pub request_id: String,
    pub session_ids: Vec<String>,
    pub working_call_ids: Vec<String>,
    pub wait_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCallsTakeResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub call: Option<FolderCall>,
    pub ended_call_ids: Vec<String>,
    pub at_work: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderCallsAnswerParams {
    pub request_id: String,
    pub call_id: String,
    pub done: bool,
    pub said: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionFolderAsk {
    pub ask_id: String,
    pub path: String,
    pub why: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlace {
    pub session_id: String,
    pub work: SessionWork,
    #[serde(deserialize_with = "Option::deserialize")]
    pub box_id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub trouble: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub told: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub folder_ask: Option<SessionFolderAsk>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlaceList {
    pub items: Vec<SessionPlace>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlacesMoveParams {
    pub request_id: String,
    pub session_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub box_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlacesMoveResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub place: Option<SessionPlace>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub stays: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionPlaceErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl SessionPlaceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for SessionPlaceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum HandoverSide {
    #[serde(rename = "given")]
    Given,
    #[serde(rename = "received")]
    Received,
}
impl HandoverSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Given => "given",
            Self::Received => "received",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum HandoverStage {
    #[serde(rename = "asked")]
    Asked,
    #[serde(rename = "theirs")]
    Theirs,
    #[serde(rename = "returning")]
    Returning,
    #[serde(rename = "arriving")]
    Arriving,
    #[serde(rename = "here")]
    Here,
    #[serde(rename = "over")]
    Over,
}
impl HandoverStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::Theirs => "theirs",
            Self::Returning => "returning",
            Self::Arriving => "arriving",
            Self::Here => "here",
            Self::Over => "over",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Handover {
    pub session_id: String,
    pub side: HandoverSide,
    pub stage: HandoverStage,
    pub username: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub trouble: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub told: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoverList {
    pub items: Vec<Handover>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoverAsk {
    pub invitation_id: String,
    pub username: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    pub bytes: u64,
    pub asked_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoversChanged {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoverAskList {
    pub items: Vec<HandoverAsk>,
    pub complete: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub trouble: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoversStartParams {
    pub request_id: String,
    pub session_id: String,
    pub username: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoversAcceptParams {
    pub request_id: String,
    pub invitation_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoversDeclineParams {
    pub request_id: String,
    pub invitation_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum HandoverWish {
    #[serde(rename = "cancel")]
    Cancel,
    #[serde(rename = "take_back")]
    TakeBack,
    #[serde(rename = "hand_back")]
    HandBack,
}
impl HandoverWish {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cancel => "cancel",
            Self::TakeBack => "take_back",
            Self::HandBack => "hand_back",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoversEndParams {
    pub request_id: String,
    pub session_id: String,
    pub wish: HandoverWish,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HandoverResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub handover: Option<Handover>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub stays: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum HandoverErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl HandoverErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for HandoverErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwayKeyErrorCode {
    #[serde(rename = "away_key_not_taken")]
    AwayKeyNotTaken,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
}
impl AwayKeyErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwayKeyNotTaken => "away_key_not_taken",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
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
pub struct AgentAccountsListResult {
    pub items: Vec<AgentAccount>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsAddParams {
    pub request_id: String,
    pub agent: String,
    pub label: String,
    pub kind: AgentAccountKind,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsRenameParams {
    pub account_id: AgentAccountId,
    pub agent: String,
    pub label: String,
    pub if_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsDeleteParams {
    pub account_id: AgentAccountId,
    pub agent: String,
    pub if_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsGetSignInCommandParams {
    pub account_id: AgentAccountId,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsGetSignInCommandResult {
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
pub struct AgentAccountsSetKeyParams {
    pub request_id: String,
    pub account_id: AgentAccountId,
    pub agent: String,
    pub key: String,
    pub if_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentAccountsSetDefaultParams {
    pub account_id: AgentAccountId,
    pub agent: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentsFollowParams {
    pub follow_id: FollowId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhonesGetEndpointParams {}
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
pub struct PhonesAuthorizeParams {
    pub original: PhoneOriginal,
    pub signature: Vec<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhonesGetAuthorizationParams {
    pub of_request_id: Vec<u64>,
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
pub struct PairingsCreateParams {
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
pub struct PairingsApproveParams {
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
    #[serde(rename = "signed_out")]
    SignedOut,
}
impl PairingTerminalCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CredentialRevoked => "credential_revoked",
            Self::Denied => "denied",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Restarted => "restarted",
            Self::SignedOut => "signed_out",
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
pub struct PairingsApproveResult {
    pub status: PairingOwnerStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_stopped: Option<PairingActivationStop>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsCreateResult {
    pub code: String,
    pub status: PairingOwnerStatus,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsListResult {
    pub complete: bool,
    pub items: Vec<PairingOwnerStatus>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsSetLinkingParams {
    pub enabled: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingLinkingApply {
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "started")]
    Started,
    #[serde(rename = "restarting")]
    Restarting,
}
impl PairingLinkingApply {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Started => "started",
            Self::Restarting => "restarting",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsSetLinkingResult {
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
pub struct PairingsSetTunnelParams {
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
pub struct PairingsSetTunnelResult {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingAccountDevices {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "always")]
    Always,
}
impl PairingAccountDevices {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Always => "always",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsGetAccountDevicesResult {
    pub allow: PairingAccountDevices,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsSetAccountDevicesParams {
    pub request_id: String,
    pub allow: PairingAccountDevices,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsSetAccountDevicesResult {
    pub allow: PairingAccountDevices,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PairingsGetTunnelResult {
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
pub struct MachinesGetOverviewResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<DeviceMachine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PairingErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "pairing_not_found")]
    PairingNotFound,
    #[serde(rename = "pairing_slot_occupied")]
    PairingSlotOccupied,
    #[serde(rename = "pairing_limit_reached")]
    PairingLimitReached,
    #[serde(rename = "pairing_conflict")]
    PairingConflict,
    #[serde(rename = "pairing_ineligible")]
    PairingIneligible,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "pairing_address_in_use")]
    PairingAddressInUse,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "pairing_linking_off")]
    PairingLinkingOff,
    #[serde(rename = "pairing_tunnel_incomplete")]
    PairingTunnelIncomplete,
}
impl PairingErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PairingNotFound => "pairing_not_found",
            Self::PairingSlotOccupied => "pairing_slot_occupied",
            Self::PairingLimitReached => "pairing_limit_reached",
            Self::PairingConflict => "pairing_conflict",
            Self::PairingIneligible => "pairing_ineligible",
            Self::Busy => "busy",
            Self::Unavailable => "unavailable",
            Self::PairingAddressInUse => "pairing_address_in_use",
            Self::AuditUnavailable => "audit_unavailable",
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
pub struct PeerGatewaysAddParams {
    pub address: String,
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGatewaysRemoveParams {
    pub peer_key: [u8; 32],
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGatewaysSetRelayParams {
    pub peer_key: [u8; 32],
    #[serde(deserialize_with = "Option::deserialize")]
    pub relay: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGatewaysSetCopiedParams {
    pub peer_key: [u8; 32],
    pub sessions: Vec<String>,
    pub keep_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGatewaysSetCopiedResult {
    pub peer_key: [u8; 32],
    pub sessions: Vec<String>,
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
    pub sessions: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PeerGatewaysListResult {
    pub items: Vec<PeerGateway>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PeerErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "peer_not_found")]
    PeerNotFound,
    #[serde(rename = "peer_exists")]
    PeerExists,
    #[serde(rename = "peer_limit_reached")]
    PeerLimitReached,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "peer_unreachable")]
    PeerUnreachable,
    #[serde(rename = "peer_invitation_refused")]
    PeerInvitationRefused,
    #[serde(rename = "peer_wrong_invitation")]
    PeerWrongInvitation,
    #[serde(rename = "peer_own_gateway")]
    PeerOwnGateway,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl PeerErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotSupported => "not_supported",
            Self::PeerNotFound => "peer_not_found",
            Self::PeerExists => "peer_exists",
            Self::PeerLimitReached => "peer_limit_reached",
            Self::Busy => "busy",
            Self::PeerUnreachable => "peer_unreachable",
            Self::PeerInvitationRefused => "peer_invitation_refused",
            Self::PeerWrongInvitation => "peer_wrong_invitation",
            Self::PeerOwnGateway => "peer_own_gateway",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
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
    pub recovery_code_set_at_ms: Option<u64>,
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Secret {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    pub last_four: String,
    pub kept_in: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_session: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Secrets {
    pub items: Vec<Secret>,
    pub vault_locked: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretSetParams {
    pub request_id: String,
    pub name: String,
    pub value: String,
    pub session_id: String,
    pub kept_in: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretLendParams {
    pub request_id: String,
    pub name: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretReplaceParams {
    pub request_id: String,
    pub name: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretRevokeParams {
    pub request_id: String,
    pub name: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecretDeleteParams {
    pub request_id: String,
    pub name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SecretErrorCode {
    #[serde(rename = "secret_name_taken")]
    SecretNameTaken,
    #[serde(rename = "secret_not_found")]
    SecretNotFound,
    #[serde(rename = "secret_limit_reached")]
    SecretLimitReached,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl SecretErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SecretNameTaken => "secret_name_taken",
            Self::SecretNotFound => "secret_not_found",
            Self::SecretLimitReached => "secret_limit_reached",
            Self::VaultLocked => "vault_locked",
            Self::AuditUnavailable => "audit_unavailable",
            Self::Unavailable => "unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for SecretErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VaultErrorCode {
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "vault_passphrase_policy")]
    VaultPassphrasePolicy,
    #[serde(rename = "vault_wrong_passphrase")]
    VaultWrongPassphrase,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "vault_cooldown")]
    VaultCooldown,
    #[serde(rename = "vault_connection_closed")]
    VaultConnectionClosed,
    #[serde(rename = "vault_held_elsewhere")]
    VaultHeldElsewhere,
    #[serde(rename = "vault_already_configured")]
    VaultAlreadyConfigured,
    #[serde(rename = "vault_limit_reached")]
    VaultLimitReached,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "vault_unchanged")]
    VaultUnchanged,
    #[serde(rename = "vault_unchanged_unrecorded")]
    VaultUnchangedUnrecorded,
    #[serde(rename = "vault_change_unconfirmed")]
    VaultChangeUnconfirmed,
    #[serde(rename = "vault_change_unconfirmed_unrecorded")]
    VaultChangeUnconfirmedUnrecorded,
    #[serde(rename = "vault_changed_unrecorded")]
    VaultChangedUnrecorded,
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
            Self::Unavailable => "unavailable",
            Self::VaultLocked => "vault_locked",
            Self::VaultPassphrasePolicy => "vault_passphrase_policy",
            Self::VaultWrongPassphrase => "vault_wrong_passphrase",
            Self::Busy => "busy",
            Self::VaultCooldown => "vault_cooldown",
            Self::VaultConnectionClosed => "vault_connection_closed",
            Self::VaultHeldElsewhere => "vault_held_elsewhere",
            Self::VaultAlreadyConfigured => "vault_already_configured",
            Self::VaultLimitReached => "vault_limit_reached",
            Self::AuditUnavailable => "audit_unavailable",
            Self::VaultUnchanged => "vault_unchanged",
            Self::VaultUnchangedUnrecorded => "vault_unchanged_unrecorded",
            Self::VaultChangeUnconfirmed => "vault_change_unconfirmed",
            Self::VaultChangeUnconfirmedUnrecorded => "vault_change_unconfirmed_unrecorded",
            Self::VaultChangedUnrecorded => "vault_changed_unrecorded",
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
pub struct BoatConnectParams {
    pub token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BoatErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "boat_resource_missing")]
    BoatResourceMissing,
    #[serde(rename = "boat_unreachable")]
    BoatUnreachable,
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
            Self::Unavailable => "unavailable",
            Self::BoatResourceMissing => "boat_resource_missing",
            Self::BoatUnreachable => "boat_unreachable",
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
pub struct Agent37ConnectParams {
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Agent37ErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "agent37_not_connected")]
    Agent37NotConnected,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unavailable")]
    Unavailable,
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
            Self::Agent37NotConnected => "agent37_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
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
pub struct BoxesSetProviderParams {
    pub cloud: Cloud,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "box_provider_not_connected")]
    BoxProviderNotConnected,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl CloudErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::InvalidRequest => "invalid_request",
            Self::Unavailable => "unavailable",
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
pub enum MachinePlaceKind {
    #[serde(rename = "home")]
    Home,
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "documents")]
    Documents,
    #[serde(rename = "downloads")]
    Downloads,
}
impl MachinePlaceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Desktop => "desktop",
            Self::Documents => "documents",
            Self::Downloads => "downloads",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachinePlace {
    pub kind: MachinePlaceKind,
    pub name: String,
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersListPlacesResult {
    pub items: Vec<MachinePlace>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MachineEntryKind {
    #[serde(rename = "folder")]
    Folder,
    #[serde(rename = "file")]
    File,
}
impl MachineEntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::File => "file",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineEntry {
    pub name: String,
    pub path: String,
    pub kind: MachineEntryKind,
    pub repository: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersListParams {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersListResult {
    pub path: String,
    pub items: Vec<MachineEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersSearchParams {
    pub path: String,
    pub words: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersSearchResult {
    pub items: Vec<MachineEntry>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MachineFoldersCreateParams {
    pub request_id: String,
    pub path: String,
    pub name: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MachineFolderErrorCode {
    #[serde(rename = "path_not_found")]
    PathNotFound,
    #[serde(rename = "not_a_folder")]
    NotAFolder,
    #[serde(rename = "folder_denied")]
    FolderDenied,
    #[serde(rename = "folder_exists")]
    FolderExists,
    #[serde(rename = "folder_name_refused")]
    FolderNameRefused,
}
impl MachineFolderErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::FolderDenied => "folder_denied",
            Self::FolderExists => "folder_exists",
            Self::FolderNameRefused => "folder_name_refused",
        }
    }
}
impl nessa_product_values::ErrorCode for MachineFolderErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSetupErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "aws_setup_not_open")]
    AwsSetupNotOpen,
    #[serde(rename = "aws_setup_moved_on")]
    AwsSetupMovedOn,
    #[serde(rename = "aws_profile_unknown")]
    AwsProfileUnknown,
    #[serde(rename = "aws_region_needed")]
    AwsRegionNeeded,
    #[serde(rename = "aws_signed_out")]
    AwsSignedOut,
    #[serde(rename = "aws_denied")]
    AwsDenied,
    #[serde(rename = "aws_unavailable")]
    AwsUnavailable,
    #[serde(rename = "aws_stack_stuck")]
    AwsStackStuck,
    #[serde(rename = "aws_region_unknown")]
    AwsRegionUnknown,
    #[serde(rename = "aws_no_browser_sign_in")]
    AwsNoBrowserSignIn,
    #[serde(rename = "aws_sign_in_not_open")]
    AwsSignInNotOpen,
    #[serde(rename = "aws_sign_in_moved_on")]
    AwsSignInMovedOn,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl AwsSetupErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSupported => "not_supported",
            Self::AwsSetupNotOpen => "aws_setup_not_open",
            Self::AwsSetupMovedOn => "aws_setup_moved_on",
            Self::AwsProfileUnknown => "aws_profile_unknown",
            Self::AwsRegionNeeded => "aws_region_needed",
            Self::AwsSignedOut => "aws_signed_out",
            Self::AwsDenied => "aws_denied",
            Self::AwsUnavailable => "aws_unavailable",
            Self::AwsStackStuck => "aws_stack_stuck",
            Self::AwsRegionUnknown => "aws_region_unknown",
            Self::AwsNoBrowserSignIn => "aws_no_browser_sign_in",
            Self::AwsSignInNotOpen => "aws_sign_in_not_open",
            Self::AwsSignInMovedOn => "aws_sign_in_moved_on",
            Self::AuditUnavailable => "audit_unavailable",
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
    #[serde(rename = "console")]
    Console,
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
            Self::Console => "console",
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsRegion {
    pub id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupListProfilesResult {
    pub items: Vec<AwsProfile>,
    pub truncated: bool,
    pub regions: Vec<AwsRegion>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<AwsSetupForm>,
    pub changes: Vec<AwsChange>,
    pub made: Vec<AwsMade>,
    pub undoing: bool,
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
pub struct AwsSetupGetResult {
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
    pub sizes: AwsSetupSizes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<AwsSetupSignIn>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupSignIn {
    pub issuer: String,
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enterprise_name: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsGatewaySize {
    #[serde(rename = "t3.micro")]
    T3Micro,
    #[serde(rename = "t3.small")]
    T3Small,
    #[serde(rename = "t3.medium")]
    T3Medium,
    #[serde(rename = "t3.large")]
    T3Large,
}
impl AwsGatewaySize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::T3Micro => "t3.micro",
            Self::T3Small => "t3.small",
            Self::T3Medium => "t3.medium",
            Self::T3Large => "t3.large",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsDatabaseSize {
    #[serde(rename = "db.t4g.micro")]
    DbT4gMicro,
    #[serde(rename = "db.t4g.small")]
    DbT4gSmall,
    #[serde(rename = "db.t4g.medium")]
    DbT4gMedium,
    #[serde(rename = "db.t4g.large")]
    DbT4gLarge,
}
impl AwsDatabaseSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DbT4gMicro => "db.t4g.micro",
            Self::DbT4gSmall => "db.t4g.small",
            Self::DbT4gMedium => "db.t4g.medium",
            Self::DbT4gLarge => "db.t4g.large",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupSizes {
    pub gateway: AwsGatewaySize,
    pub database: AwsDatabaseSize,
    pub two_zones: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGetTemplateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<AwsSetupSizes>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGetTemplateResult {
    pub template: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsMadeState {
    #[serde(rename = "working")]
    Working,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "undoing")]
    Undoing,
    #[serde(rename = "undone")]
    Undone,
    #[serde(rename = "kept")]
    Kept,
    #[serde(rename = "notRemoved")]
    NotRemoved,
}
impl AwsMadeState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::Undoing => "undoing",
            Self::Undone => "undone",
            Self::Kept => "kept",
            Self::NotRemoved => "notRemoved",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsMade {
    pub logical_id: String,
    pub kind: String,
    pub state: AwsMadeState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    pub began_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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
pub struct AwsSetupGetGatewayParams {
    pub setup: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSetupGetGatewayResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_at: Option<String>,
    pub recorded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSignInStep {
    #[serde(rename = "opening")]
    Opening,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "finishing")]
    Finishing,
    #[serde(rename = "account")]
    Account,
    #[serde(rename = "role")]
    Role,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
}
impl AwsSignInStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Waiting => "waiting",
            Self::Finishing => "finishing",
            Self::Account => "account",
            Self::Role => "role",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum AwsSignInCause {
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "notAllowed")]
    NotAllowed,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "unreachable")]
    Unreachable,
    #[serde(rename = "unknownAddress")]
    UnknownAddress,
    #[serde(rename = "noAccess")]
    NoAccess,
    #[serde(rename = "notSaved")]
    NotSaved,
    #[serde(rename = "notRecorded")]
    NotRecorded,
}
impl AwsSignInCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::NotAllowed => "notAllowed",
            Self::Refused => "refused",
            Self::Unreachable => "unreachable",
            Self::UnknownAddress => "unknownAddress",
            Self::NoAccess => "noAccess",
            Self::NotSaved => "notSaved",
            Self::NotRecorded => "notRecorded",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInAccount {
    pub id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInView {
    pub attempt: u64,
    pub step: AwsSignInStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounts: Option<Vec<AwsSignInAccount>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AwsSignInAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<AwsSignInCause>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInResult {
    pub sign_in: AwsSignInView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInGetResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<AwsSignInView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInBeginParams {
    pub request_id: String,
    pub region: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInRenewParams {
    pub request_id: String,
    pub profile: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInAnswerParams {
    pub request_id: String,
    pub attempt: u64,
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AwsSignInCancelParams {
    pub request_id: String,
    pub attempt: u64,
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
pub struct BoxesCreateParams {
    pub box_id: String,
    pub name: String,
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxesEnsureParams {
    pub cloud: Cloud,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudBoxIdParams {
    pub box_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxesRenameParams {
    pub box_id: String,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxesListResult {
    pub complete: bool,
    pub items: Vec<CloudBoxSummary>,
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
pub struct BoxesWakeResult {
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
pub struct BoxesDeleteResult {
    pub box_id: String,
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxesRemoveParams {
    pub request_id: String,
    pub box_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxesRemoveResult {
    pub request_id: String,
    pub box_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CloudBoxErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "box_provider_not_connected")]
    BoxProviderNotConnected,
    #[serde(rename = "box_not_found")]
    BoxNotFound,
    #[serde(rename = "box_exists")]
    BoxExists,
    #[serde(rename = "box_not_active")]
    BoxNotActive,
    #[serde(rename = "box_active_work")]
    BoxActiveWork,
    #[serde(rename = "box_in_use")]
    BoxInUse,
    #[serde(rename = "box_stopping")]
    BoxStopping,
    #[serde(rename = "box_still_running")]
    BoxStillRunning,
    #[serde(rename = "box_being_removed")]
    BoxBeingRemoved,
    #[serde(rename = "box_on_another_account")]
    BoxOnAnotherAccount,
    #[serde(rename = "box_on_this_account")]
    BoxOnThisAccount,
    #[serde(rename = "box_not_offered")]
    BoxNotOffered,
    #[serde(rename = "box_not_running")]
    BoxNotRunning,
    #[serde(rename = "box_held")]
    BoxHeld,
    #[serde(rename = "box_sign_in_refused")]
    BoxSignInRefused,
    #[serde(rename = "box_no_funds")]
    BoxNoFunds,
    #[serde(rename = "box_account_not_ready")]
    BoxAccountNotReady,
    #[serde(rename = "box_no_clear_answer")]
    BoxNoClearAnswer,
    #[serde(rename = "box_several_machines")]
    BoxSeveralMachines,
    #[serde(rename = "box_still_being_set_up")]
    BoxStillBeingSetUp,
    #[serde(rename = "box_admission_refused")]
    BoxAdmissionRefused,
    #[serde(rename = "box_machine_gone")]
    BoxMachineGone,
    #[serde(rename = "box_another_machine")]
    BoxAnotherMachine,
    #[serde(rename = "box_lost_its_label")]
    BoxLostItsLabel,
    #[serde(rename = "box_image_missing")]
    BoxImageMissing,
    #[serde(rename = "box_no_release")]
    BoxNoRelease,
    #[serde(rename = "box_bootstrap_failed")]
    BoxBootstrapFailed,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl CloudBoxErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::VaultLocked => "vault_locked",
            Self::BoxProviderNotConnected => "box_provider_not_connected",
            Self::BoxNotFound => "box_not_found",
            Self::BoxExists => "box_exists",
            Self::BoxNotActive => "box_not_active",
            Self::BoxActiveWork => "box_active_work",
            Self::BoxInUse => "box_in_use",
            Self::BoxStopping => "box_stopping",
            Self::BoxStillRunning => "box_still_running",
            Self::BoxBeingRemoved => "box_being_removed",
            Self::BoxOnAnotherAccount => "box_on_another_account",
            Self::BoxOnThisAccount => "box_on_this_account",
            Self::BoxNotOffered => "box_not_offered",
            Self::BoxNotRunning => "box_not_running",
            Self::BoxHeld => "box_held",
            Self::BoxSignInRefused => "box_sign_in_refused",
            Self::BoxNoFunds => "box_no_funds",
            Self::BoxAccountNotReady => "box_account_not_ready",
            Self::BoxNoClearAnswer => "box_no_clear_answer",
            Self::BoxSeveralMachines => "box_several_machines",
            Self::BoxStillBeingSetUp => "box_still_being_set_up",
            Self::BoxAdmissionRefused => "box_admission_refused",
            Self::BoxMachineGone => "box_machine_gone",
            Self::BoxAnotherMachine => "box_another_machine",
            Self::BoxLostItsLabel => "box_lost_its_label",
            Self::BoxImageMissing => "box_image_missing",
            Self::BoxNoRelease => "box_no_release",
            Self::BoxBootstrapFailed => "box_bootstrap_failed",
            Self::Unavailable => "unavailable",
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
    pub remote_gateway_id: String,
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub local_port: u64,
    pub added_at_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteGatewaysListResult {
    pub items: Vec<RemoteGateway>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteGatewaysChanged {}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RemoteErrorCode {
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "wrong_gateway")]
    WrongGateway,
    #[serde(rename = "remote_exists")]
    RemoteExists,
    #[serde(rename = "remote_not_found")]
    RemoteNotFound,
    #[serde(rename = "remote_limit_reached")]
    RemoteLimitReached,
    #[serde(rename = "remote_no_port")]
    RemoteNoPort,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl RemoteErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::WrongGateway => "wrong_gateway",
            Self::RemoteExists => "remote_exists",
            Self::RemoteNotFound => "remote_not_found",
            Self::RemoteLimitReached => "remote_limit_reached",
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
pub struct RemoteGatewaysAddParams {
    pub ssh_alias: String,
    pub gateway_id: String,
    pub build_version: String,
    pub credential: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteIdParams {
    pub remote_gateway_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteGatewaysGetCredentialResult {
    pub remote_gateway_id: String,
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
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "budget_subject_not_found")]
    BudgetSubjectNotFound,
    #[serde(rename = "budget_limit_reached")]
    BudgetLimitReached,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "usage_window_too_long")]
    UsageWindowTooLong,
}
impl BudgetErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::BudgetSubjectNotFound => "budget_subject_not_found",
            Self::BudgetLimitReached => "budget_limit_reached",
            Self::Unavailable => "unavailable",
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
pub struct BudgetsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetsListResult {
    pub revision: u64,
    pub items: Vec<BudgetLimitView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetsDeleteParams {
    pub request_id: String,
    pub if_revision: u64,
    pub scope: BudgetScopeRef,
    pub period: BudgetPeriod,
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
pub struct BudgetsSetParams {
    pub request_id: String,
    pub if_revision: u64,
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
pub struct ModelKeysDeleteParams {
    pub request_id: String,
    pub if_revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelAccountErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "group_not_found")]
    GroupNotFound,
    #[serde(rename = "model_key_rejected")]
    ModelKeyRejected,
    #[serde(rename = "model_provider_unanswered")]
    ModelProviderUnanswered,
    #[serde(rename = "unavailable")]
    Unavailable,
}
impl ModelAccountErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::RevisionMoved => "revision_moved",
            Self::GroupNotFound => "group_not_found",
            Self::ModelKeyRejected => "model_key_rejected",
            Self::ModelProviderUnanswered => "model_provider_unanswered",
            Self::Unavailable => "unavailable",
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
pub struct ModelKeysListParams {
    pub group_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelKeysSetParams {
    pub request_id: String,
    pub if_revision: u64,
    pub group_id: String,
    pub provider: ModelProviderName,
    pub api_key: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelAccountView {
    pub group_id: String,
    pub revision: u64,
    pub items: Vec<ModelProviderName>,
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
pub struct UsageListModelRequestsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageListModelRequestsResult {
    pub items: Vec<ModelUsageRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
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
    pub session_id: String,
    pub turn_id: String,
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
    pub sessions_active: u64,
    pub sessions_created: u64,
    pub issues_created: u64,
    pub issues_closed: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageGetSummaryParams {
    pub from: String,
    pub to: String,
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageGetSummaryResult {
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
pub enum SimulatorPower {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "on")]
    On,
    #[serde(rename = "stopping")]
    Stopping,
}
impl SimulatorPower {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Starting => "starting",
            Self::On => "on",
            Self::Stopping => "stopping",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorsMissing {
    #[serde(rename = "mac")]
    Mac,
    #[serde(rename = "silicon")]
    Silicon,
    #[serde(rename = "macos")]
    Macos,
    #[serde(rename = "xcode")]
    Xcode,
    #[serde(rename = "xcode_opened")]
    XcodeOpened,
    #[serde(rename = "system")]
    System,
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "helper")]
    Helper,
}
impl SimulatorsMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::Silicon => "silicon",
            Self::Macos => "macos",
            Self::Xcode => "xcode",
            Self::XcodeOpened => "xcode_opened",
            Self::System => "system",
            Self::Phone => "phone",
            Self::Node => "node",
            Self::Helper => "helper",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorsPart {
    #[serde(rename = "system")]
    System,
    #[serde(rename = "phone")]
    Phone,
    #[serde(rename = "helper")]
    Helper,
}
impl SimulatorsPart {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Phone => "phone",
            Self::Helper => "helper",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorsInstall {
    pub part: SimulatorsPart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorsInstallParams {
    pub request_id: String,
    pub part: SimulatorsPart,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorsCancelInstallParams {
    pub request_id: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorsNotReadyDetails {
    pub missing: SimulatorsMissing,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorFailedDetails {
    pub reason: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorErrorCode {
    #[serde(rename = "simulators_not_ready")]
    SimulatorsNotReady,
    #[serde(rename = "simulator_not_found")]
    SimulatorNotFound,
    #[serde(rename = "simulator_off")]
    SimulatorOff,
    #[serde(rename = "simulator_stopped")]
    SimulatorStopped,
    #[serde(rename = "simulator_element_gone")]
    SimulatorElementGone,
    #[serde(rename = "simulator_touch_off")]
    SimulatorTouchOff,
    #[serde(rename = "simulator_failed")]
    SimulatorFailed,
}
impl SimulatorErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SimulatorsNotReady => "simulators_not_ready",
            Self::SimulatorNotFound => "simulator_not_found",
            Self::SimulatorOff => "simulator_off",
            Self::SimulatorStopped => "simulator_stopped",
            Self::SimulatorElementGone => "simulator_element_gone",
            Self::SimulatorTouchOff => "simulator_touch_off",
            Self::SimulatorFailed => "simulator_failed",
        }
    }
}
impl nessa_product_values::ErrorCode for SimulatorErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Simulator {
    pub simulator_id: String,
    pub name: String,
    pub system: String,
    pub power: SimulatorPower,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<SimulatorModel>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorModel {
    pub name: String,
    pub width: u64,
    pub height: u64,
    pub folds: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Simulators {
    pub items: Vec<Simulator>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<SimulatorsMissing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<SimulatorsInstall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_megabytes: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorParams {
    pub simulator_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorPowerParams {
    pub request_id: String,
    pub simulator_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorSpot {
    pub x: u64,
    pub y: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorElement {
    pub element_id: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub enabled: bool,
    pub x: u64,
    pub y: u64,
    pub width: u64,
    pub height: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorScreen {
    pub items: Vec<SimulatorElement>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorPicture {
    pub media_type: String,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LiveFeed {
    pub ticket: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorTapParams {
    pub request_id: String,
    pub simulator_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<SimulatorSpot>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorDragParams {
    pub request_id: String,
    pub simulator_id: String,
    pub from: SimulatorSpot,
    pub to: SimulatorSpot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milliseconds: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorTouchParams {
    pub request_id: String,
    pub simulator_id: String,
    pub touch_id: String,
    pub step: u64,
    pub spot: SimulatorSpot,
    pub lifted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorFoldParams {
    pub request_id: String,
    pub simulator_id: String,
    pub degrees: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorOrientation {
    #[serde(rename = "portrait")]
    Portrait,
    #[serde(rename = "portrait_upside_down")]
    PortraitUpsideDown,
    #[serde(rename = "landscape_left")]
    LandscapeLeft,
    #[serde(rename = "landscape_right")]
    LandscapeRight,
}
impl SimulatorOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::PortraitUpsideDown => "portrait_upside_down",
            Self::LandscapeLeft => "landscape_left",
            Self::LandscapeRight => "landscape_right",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorTurnParams {
    pub request_id: String,
    pub simulator_id: String,
    pub orientation: SimulatorOrientation,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorAppearance {
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "dark")]
    Dark,
}
impl SimulatorAppearance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorTextSize {
    #[serde(rename = "extra_small")]
    ExtraSmall,
    #[serde(rename = "small")]
    Small,
    #[serde(rename = "medium")]
    Medium,
    #[serde(rename = "large")]
    Large,
    #[serde(rename = "extra_large")]
    ExtraLarge,
    #[serde(rename = "extra_extra_large")]
    ExtraExtraLarge,
    #[serde(rename = "extra_extra_extra_large")]
    ExtraExtraExtraLarge,
    #[serde(rename = "accessibility_medium")]
    AccessibilityMedium,
    #[serde(rename = "accessibility_large")]
    AccessibilityLarge,
    #[serde(rename = "accessibility_extra_large")]
    AccessibilityExtraLarge,
    #[serde(rename = "accessibility_extra_extra_large")]
    AccessibilityExtraExtraLarge,
    #[serde(rename = "accessibility_extra_extra_extra_large")]
    AccessibilityExtraExtraExtraLarge,
}
impl SimulatorTextSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExtraSmall => "extra_small",
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::ExtraLarge => "extra_large",
            Self::ExtraExtraLarge => "extra_extra_large",
            Self::ExtraExtraExtraLarge => "extra_extra_extra_large",
            Self::AccessibilityMedium => "accessibility_medium",
            Self::AccessibilityLarge => "accessibility_large",
            Self::AccessibilityExtraLarge => "accessibility_extra_large",
            Self::AccessibilityExtraExtraLarge => "accessibility_extra_extra_large",
            Self::AccessibilityExtraExtraExtraLarge => "accessibility_extra_extra_extra_large",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorLook {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<SimulatorAppearance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<SimulatorTextSize>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorSetLookParams {
    pub request_id: String,
    pub simulator_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<SimulatorAppearance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<SimulatorTextSize>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorTypeParams {
    pub request_id: String,
    pub simulator_id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_keys: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SimulatorButton {
    #[serde(rename = "home")]
    Home,
    #[serde(rename = "side")]
    Side,
    #[serde(rename = "delete")]
    Delete,
    #[serde(rename = "return")]
    Return,
}
impl SimulatorButton {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Side => "side",
            Self::Delete => "delete",
            Self::Return => "return",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimulatorPressParams {
    pub request_id: String,
    pub simulator_id: String,
    pub button: SimulatorButton,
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
    pub items: Vec<ComputeAccount>,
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
    pub items: Vec<ComputeOffer>,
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
    pub items: Vec<ComputePrice>,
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
    pub ends_at_seconds: u64,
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
    pub ends_at_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComputeGroups {
    pub items: Vec<ComputeGroupSummary>,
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
    pub items: Vec<ComputeAddress>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PhoneAlertErrorCode {
    #[serde(rename = "device_not_paired")]
    DeviceNotPaired,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
}
impl PhoneAlertErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeviceNotPaired => "device_not_paired",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for PhoneAlertErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PhoneAlertEnvironment {
    #[serde(rename = "development")]
    Development,
    #[serde(rename = "production")]
    Production,
}
impl PhoneAlertEnvironment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PhoneAlertKind {
    #[serde(rename = "needsYou")]
    NeedsYou,
    #[serde(rename = "finished")]
    Finished,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "handoff")]
    Handoff,
}
impl PhoneAlertKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NeedsYou => "needsYou",
            Self::Finished => "finished",
            Self::Failed => "failed",
            Self::Handoff => "handoff",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAlertsSetParams {
    pub request_id: String,
    pub device_token: String,
    pub environment: PhoneAlertEnvironment,
    pub kinds: Vec<PhoneAlertKind>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneAlertsRemoveParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreeSettingsChange {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_disk_space: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_old_worktrees: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreeSettings {
    pub share_disk_space: bool,
    pub clear_old_worktrees: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreeSetup {
    pub folder: String,
    pub commands: Vec<String>,
    pub is_on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesSetSetupParams {
    pub request_id: String,
    pub folder: String,
    pub commands: Vec<String>,
    pub is_on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesListSetupsResult {
    pub items: Vec<WorktreeSetup>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Worktree {
    pub session_id: String,
    pub project: String,
    pub branch: String,
    pub folder: String,
    pub stands: WorktreeStands,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goes_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesListResult {
    pub items: Vec<Worktree>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesGetContentsParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreeContents {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frees_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_by: Option<WorktreeHeldBy>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesRemoveParams {
    pub request_id: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesRemoveResult {
    pub outcome: WorktreeRemoval,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesRestoreParams {
    pub request_id: String,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorktreesRestoreResult {
    pub outcome: WorktreeRestoral,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorktreeStands {
    #[serde(rename = "used")]
    Used,
    #[serde(rename = "kept")]
    Kept,
    #[serde(rename = "removed")]
    Removed,
}
impl WorktreeStands {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Used => "used",
            Self::Kept => "kept",
            Self::Removed => "removed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorktreeHeldBy {
    #[serde(rename = "other_repository")]
    OtherRepository,
    #[serde(rename = "git_at_work")]
    GitAtWork,
    #[serde(rename = "hidden_changes")]
    HiddenChanges,
    #[serde(rename = "not_whole")]
    NotWhole,
}
impl WorktreeHeldBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OtherRepository => "other_repository",
            Self::GitAtWork => "git_at_work",
            Self::HiddenChanges => "hidden_changes",
            Self::NotWhole => "not_whole",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorktreeRemoval {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "not_kept")]
    NotKept,
    #[serde(rename = "other_repository")]
    OtherRepository,
    #[serde(rename = "git_at_work")]
    GitAtWork,
    #[serde(rename = "hidden_changes")]
    HiddenChanges,
    #[serde(rename = "not_whole")]
    NotWhole,
}
impl WorktreeRemoval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NotKept => "not_kept",
            Self::OtherRepository => "other_repository",
            Self::GitAtWork => "git_at_work",
            Self::HiddenChanges => "hidden_changes",
            Self::NotWhole => "not_whole",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorktreeRestoral {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "not_removed")]
    NotRemoved,
    #[serde(rename = "no_project")]
    NoProject,
    #[serde(rename = "folder_taken")]
    FolderTaken,
}
impl WorktreeRestoral {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NotRemoved => "not_removed",
            Self::NoProject => "no_project",
            Self::FolderTaken => "folder_taken",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessagesMissing {
    #[serde(rename = "mac")]
    Mac,
    #[serde(rename = "full_disk_access")]
    FullDiskAccess,
    #[serde(rename = "messages")]
    Messages,
}
impl MessagesMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::FullDiskAccess => "full_disk_access",
            Self::Messages => "messages",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesAccess {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<MessagesMissing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageAddress {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageMoment {
    pub unix_ms: u64,
    pub here: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagePerson {
    pub name: String,
    pub addresses: Vec<MessageAddress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<MessageMoment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more_addresses: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagePeople {
    pub items: Vec<MessagePerson>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesFindPeopleParams {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessagePictureKind {
    #[serde(rename = "jpeg")]
    Jpeg,
    #[serde(rename = "png")]
    Png,
}
impl MessagePictureKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagePicture {
    pub kind: MessagePictureKind,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageContact {
    pub names: Vec<String>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<MessagePicture>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesGetPersonParams {
    pub address: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageMember {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageTalk {
    pub talk_id: String,
    pub name: String,
    pub group: bool,
    pub people: Vec<MessageMember>,
    pub unread: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<MessageMoment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newest: Option<MessageEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more_people: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageTalks {
    pub items: Vec<MessageTalk>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesListTalksParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessageReactionKind {
    #[serde(rename = "loved")]
    Loved,
    #[serde(rename = "liked")]
    Liked,
    #[serde(rename = "disliked")]
    Disliked,
    #[serde(rename = "laughed")]
    Laughed,
    #[serde(rename = "emphasized")]
    Emphasized,
    #[serde(rename = "questioned")]
    Questioned,
    #[serde(rename = "other")]
    Other,
}
impl MessageReactionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loved => "loved",
            Self::Liked => "liked",
            Self::Disliked => "disliked",
            Self::Laughed => "laughed",
            Self::Emphasized => "emphasized",
            Self::Questioned => "questioned",
            Self::Other => "other",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageReaction {
    pub kind: MessageReactionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<String>,
    pub to: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageFile {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageEntry {
    pub message_id: String,
    pub talk_id: String,
    pub talk_name: String,
    pub from_me: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<MessageMember>,
    pub at: MessageMoment,
    pub text: String,
    pub unread: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction: Option<MessageReaction>,
    pub files: Vec<MessageFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more_files: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageEntries {
    pub items: Vec<MessageEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesNotReadyDetails {
    pub missing: MessagesMissing,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesFailedDetails {
    pub reason: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesSendParams {
    pub request_id: String,
    pub session_id: String,
    pub view_id: String,
    pub version: String,
    pub text: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessageOutcome {
    #[serde(rename = "sent")]
    Sent,
    #[serde(rename = "unknown")]
    Unknown,
}
impl MessageOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessageSent {
    pub outcome: MessageOutcome,
    pub text: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessagesNotSentWhy {
    #[serde(rename = "not_on_this_computer")]
    NotOnThisComputer,
    #[serde(rename = "waits_for_their_yes")]
    WaitsForTheirYes,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "failed")]
    Failed,
}
impl MessagesNotSentWhy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotOnThisComputer => "not_on_this_computer",
            Self::WaitsForTheirYes => "waits_for_their_yes",
            Self::NotAllowed => "not_allowed",
            Self::Failed => "failed",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MessagesNotSentDetails {
    pub why: MessagesNotSentWhy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum MessagesErrorCode {
    #[serde(rename = "messages_not_ready")]
    MessagesNotReady,
    #[serde(rename = "messages_nobody_found")]
    MessagesNobodyFound,
    #[serde(rename = "messages_failed")]
    MessagesFailed,
    #[serde(rename = "messages_not_sent")]
    MessagesNotSent,
}
impl MessagesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MessagesNotReady => "messages_not_ready",
            Self::MessagesNobodyFound => "messages_nobody_found",
            Self::MessagesFailed => "messages_failed",
            Self::MessagesNotSent => "messages_not_sent",
        }
    }
}
impl nessa_product_values::ErrorCode for MessagesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
