#![allow(clippy::enum_variant_names)]
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionChallenge {
    pub min_version: u64,
    pub max_version: u64,
    pub nonce: String,
    pub expires_at_seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductClientMetadata {
    pub id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProductSurfaceKind {
    #[serde(rename = "panel")]
    Panel,
    #[serde(rename = "web")]
    Web,
    #[serde(rename = "desktop")]
    Desktop,
    #[serde(rename = "cli")]
    Cli,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductSurface {
    pub kind: ProductSurfaceKind,
    pub instance: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionAuthenticateParams {
    pub min_version: u64,
    pub max_version: u64,
    pub nonce: String,
    pub credential: String,
    pub client: ProductClientMetadata,
    pub surface: ProductSurface,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionReady {
    pub version: u64,
    pub gateway_id: String,
    pub build_version: String,
    pub principal_id: String,
    pub organization_id: String,
    pub membership_id: String,
    pub credential_id: String,
    pub audience_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at_seconds: Option<u64>,
    pub complete: bool,
    pub grants: Vec<ProductGrant>,
    pub methods: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductResource {
    pub organization_id: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductGrant {
    pub action: String,
    pub resource: ProductResource,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotAllowedDetails {
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub missing: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub closed: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConnectionCloseReason {
    #[serde(rename = "authentication_failed")]
    AuthenticationFailed,
    #[serde(rename = "credential_revoked")]
    CredentialRevoked,
    #[serde(rename = "credential_expired")]
    CredentialExpired,
    #[serde(rename = "authorization_lost")]
    AuthorizationLost,
    #[serde(rename = "protocol_incompatible")]
    ProtocolIncompatible,
    #[serde(rename = "handshake_timeout")]
    HandshakeTimeout,
    #[serde(rename = "temporary_unavailable")]
    TemporaryUnavailable,
    #[serde(rename = "gateway_restarting")]
    GatewayRestarting,
    #[serde(rename = "gateway_overloaded")]
    GatewayOverloaded,
    #[serde(rename = "server_shutdown")]
    ServerShutdown,
    #[serde(rename = "transport_interrupted")]
    TransportInterrupted,
    #[serde(rename = "guest_away")]
    GuestAway,
    #[serde(rename = "guest_retry")]
    GuestRetry,
    #[serde(rename = "guest_ended")]
    GuestEnded,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionEnded {
    pub code: ConnectionCloseReason,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAgentExit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHooksChoice {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "on")]
    On,
}
pub type ArtifactId = String;
pub type ArtifactVersion = u64;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactSourceKind {
    #[serde(rename = "lease")]
    Lease,
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "plugin")]
    Plugin,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactSource {
    pub kind: ArtifactSourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactActorKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "agent")]
    Agent,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactActor {
    pub kind: ArtifactActorKind,
    pub person: String,
    pub surface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArtifactKind {
    #[serde(rename = "document")]
    Document,
    #[serde(rename = "page")]
    Page,
    #[serde(rename = "dashboard")]
    Dashboard,
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "word")]
    Word,
    #[serde(rename = "spreadsheet")]
    Spreadsheet,
    #[serde(rename = "slides")]
    Slides,
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "image")]
    Image,
    #[serde(rename = "video")]
    Video,
    #[serde(rename = "audio")]
    Audio,
    #[serde(rename = "code")]
    Code,
    #[serde(rename = "data")]
    Data,
    #[serde(rename = "archive")]
    Archive,
    #[serde(rename = "other")]
    Other,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactAnchor {
    pub quote: String,
    pub prefix: String,
    pub suffix: String,
}
pub type ArtifactCommentId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactCommentReply {
    pub reply_id: ArtifactCommentId,
    pub author: ArtifactActor,
    pub text: String,
    pub created_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactComment {
    pub comment_id: ArtifactCommentId,
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<ArtifactAnchor>,
    pub outdated: bool,
    pub author: ArtifactActor,
    pub text: String,
    pub created_at_ms: u64,
    pub replies: Vec<ArtifactCommentReply>,
    pub reply_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<ArtifactCommentCursor>,
    pub resolved: bool,
}
pub type ArtifactCommentCursor = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactsListCommentsResult {
    pub artifact_id: ArtifactId,
    pub items: Vec<ArtifactComment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<ArtifactCommentCursor>,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionQuestionEntry {
    pub question_set_id: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionArtifact {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub source: ArtifactSource,
    pub actor: ArtifactActor,
    pub recorded_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub digest: String,
    pub media_type: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<ArtifactCommentId>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAsk {
    pub ask_id: String,
    pub question: String,
    pub choices: Vec<OwnerAskChoice>,
    pub recommended: u64,
    pub reason: String,
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_pause_ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<OwnerAskAccess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumptions: Option<Vec<OwnerAskAssumption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screening_deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_you: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskRuleRef {
    pub id: String,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskAssumption {
    pub text: String,
    pub basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<OwnerAskRuleRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskAccess {
    pub mode: String,
    pub grants: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskChoice {
    pub label: String,
    pub consequence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pros: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cons: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picks: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlanProgress {
    pub completed: u64,
    pub in_progress: u64,
    pub total: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSummary {
    pub session_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub preview: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SessionPlanProgress>,
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<OwnerAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<SessionQuestionEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMutationResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpRemoteErrorDetails {
    pub code: i64,
    pub message: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReferenceKind {
    #[serde(rename = "session")]
    Session,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionErrorCode {
    #[serde(rename = "agent_not_configured")]
    AgentNotConfigured,
    #[serde(rename = "agent_unsupported")]
    AgentUnsupported,
    #[serde(rename = "sandbox_unavailable")]
    SandboxUnavailable,
    #[serde(rename = "environment_not_configured")]
    EnvironmentNotConfigured,
    #[serde(rename = "environment_unavailable")]
    EnvironmentUnavailable,
    #[serde(rename = "model_unavailable")]
    ModelUnavailable,
    #[serde(rename = "model_not_offered_by_provider")]
    ModelNotOfferedByProvider,
    #[serde(rename = "approval_mode_unavailable")]
    ApprovalModeUnavailable,
    #[serde(rename = "approval_mode_not_applied")]
    ApprovalModeNotApplied,
    #[serde(rename = "approval_mode_uncertain")]
    ApprovalModeUncertain,
    #[serde(rename = "model_change_not_applied")]
    ModelChangeNotApplied,
    #[serde(rename = "model_change_uncertain")]
    ModelChangeUncertain,
    #[serde(rename = "agent_sign_in_required")]
    AgentSignInRequired,
    #[serde(rename = "agent_unavailable")]
    AgentUnavailable,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "turn_running")]
    TurnRunning,
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "session_limit_reached")]
    SessionLimitReached,
    #[serde(rename = "session_closed")]
    SessionClosed,
    #[serde(rename = "session_setup_changed")]
    SessionSetupChanged,
    #[serde(rename = "session_unreadable")]
    SessionUnreadable,
    #[serde(rename = "deferred_source_unavailable")]
    DeferredSourceUnavailable,
    #[serde(rename = "deferred_source_changed")]
    DeferredSourceChanged,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
    #[serde(rename = "submission_unresolved")]
    SubmissionUnresolved,
    #[serde(rename = "stale_permission")]
    StalePermission,
    #[serde(rename = "agent_startup_deadline")]
    AgentStartupDeadline,
    #[serde(rename = "agent_operation_failed")]
    AgentOperationFailed,
    #[serde(rename = "steering_unconfirmed")]
    SteeringUnconfirmed,
    #[serde(rename = "image_input_unsupported")]
    ImageInputUnsupported,
    #[serde(rename = "attachment_not_found")]
    AttachmentNotFound,
    #[serde(rename = "attachment_unavailable")]
    AttachmentUnavailable,
    #[serde(rename = "attachment_limit_reached")]
    AttachmentLimitReached,
    #[serde(rename = "attachment_cleanup_unavailable")]
    AttachmentCleanupUnavailable,
    #[serde(rename = "upload_ticket_invalid")]
    UploadTicketInvalid,
    #[serde(rename = "upload_failed")]
    UploadFailed,
    #[serde(rename = "unsupported_image")]
    UnsupportedImage,
    #[serde(rename = "image_too_large")]
    ImageTooLarge,
    #[serde(rename = "session_deleted")]
    SessionDeleted,
    #[serde(rename = "session_erase_incomplete")]
    SessionEraseIncomplete,
    #[serde(rename = "mcp_app_unknown")]
    McpAppUnknown,
    #[serde(rename = "mcp_server_mismatch")]
    McpServerMismatch,
    #[serde(rename = "mcp_tool_not_for_app")]
    McpToolNotForApp,
    #[serde(rename = "mcp_server_unavailable")]
    McpServerUnavailable,
    #[serde(rename = "mcp_approval_denied")]
    McpApprovalDenied,
    #[serde(rename = "mcp_approval_expired")]
    McpApprovalExpired,
    #[serde(rename = "mcp_cancelled")]
    McpCancelled,
    #[serde(rename = "mcp_request_too_large")]
    McpRequestTooLarge,
    #[serde(rename = "mcp_result_too_large")]
    McpResultTooLarge,
    #[serde(rename = "mcp_timed_out")]
    McpTimedOut,
    #[serde(rename = "mcp_remote_error")]
    McpRemoteError,
    #[serde(rename = "mcp_unauthorized")]
    McpUnauthorized,
    #[serde(rename = "mcp_unreachable")]
    McpUnreachable,
    #[serde(rename = "mcp_insufficient_scope")]
    McpInsufficientScope,
    #[serde(rename = "capabilities_refused")]
    CapabilitiesRefused,
    #[serde(rename = "device_not_paired")]
    DeviceNotPaired,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "share_comment_only")]
    ShareCommentOnly,
    #[serde(rename = "note_limit_reached")]
    NoteLimitReached,
    #[serde(rename = "drive_policy_unenforceable")]
    DrivePolicyUnenforceable,
    #[serde(rename = "revoked")]
    Revoked,
    #[serde(rename = "revoked_after_save")]
    RevokedAfterSave,
    #[serde(rename = "unavailable_after_save")]
    UnavailableAfterSave,
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "plugin_limit_reached")]
    PluginLimitReached,
    #[serde(rename = "profile_required")]
    ProfileRequired,
    #[serde(rename = "profile_not_usable")]
    ProfileNotUsable,
    #[serde(rename = "owner_required")]
    OwnerRequired,
    #[serde(rename = "sandbox_reset_denied")]
    SandboxResetDenied,
    #[serde(rename = "model_account_missing")]
    ModelAccountMissing,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "replace_required")]
    ReplaceRequired,
    #[serde(rename = "edit_not_found")]
    EditNotFound,
    #[serde(rename = "edit_ambiguous")]
    EditAmbiguous,
    #[serde(rename = "not_a_document")]
    NotADocument,
    #[serde(rename = "version_limit_reached")]
    VersionLimitReached,
    #[serde(rename = "artifact_limit_reached")]
    ArtifactLimitReached,
    #[serde(rename = "output_limit_reached")]
    OutputLimitReached,
    #[serde(rename = "comment_target_gone")]
    CommentTargetGone,
    #[serde(rename = "rate_limited")]
    RateLimited,
    #[serde(rename = "context_not_restored")]
    ContextNotRestored,
    #[serde(rename = "agent_exited")]
    AgentExited,
    #[serde(rename = "selection_changed")]
    SelectionChanged,
    #[serde(rename = "explain_window_expired")]
    ExplainWindowExpired,
    #[serde(rename = "ask_not_settled")]
    AskNotSettled,
    #[serde(rename = "rule_not_found")]
    RuleNotFound,
    #[serde(rename = "rule_basis_moved")]
    RuleBasisMoved,
    #[serde(rename = "rule_limit_reached")]
    RuleLimitReached,
    #[serde(rename = "rule_question_not_allowed")]
    RuleQuestionNotAllowed,
    #[serde(rename = "ask_not_returned")]
    AskNotReturned,
    #[serde(rename = "not_a_repository")]
    NotARepository,
    #[serde(rename = "branch_not_found")]
    BranchNotFound,
    #[serde(rename = "folder_on_other_branch")]
    FolderOnOtherBranch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ApprovalMode {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "full")]
    Full,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeChoice {
    pub id: ApprovalMode,
    pub name: String,
    pub description: String,
}
pub type FollowId = String;
pub type FollowPlace = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum FollowErrorCode {
    #[serde(rename = "follow_limit_reached")]
    FollowLimitReached,
    #[serde(rename = "artifact_not_found")]
    ArtifactNotFound,
    #[serde(rename = "issue_not_permitted")]
    IssueNotPermitted,
    #[serde(rename = "workflow_not_found")]
    WorkflowNotFound,
    #[serde(rename = "workflow_run_not_found")]
    WorkflowRunNotFound,
    #[serde(rename = "turn_not_found")]
    TurnNotFound,
    #[serde(rename = "events_unsupported")]
    EventsUnsupported,
    #[serde(rename = "event_history_pruned")]
    EventHistoryPruned,
    #[serde(rename = "event_history_gap")]
    EventHistoryGap,
    #[serde(rename = "event_too_large")]
    EventTooLarge,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordScope {
    pub receiver: String,
    pub origin: String,
    pub stream: String,
    pub incarnation: String,
    pub schema: String,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionViewCursor {
    pub incarnation: String,
    pub position: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProjectErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "project_folder_not_found")]
    ProjectFolderNotFound,
    #[serde(rename = "project_folder_not_a_directory")]
    ProjectFolderNotADirectory,
    #[serde(rename = "project_folder_refused")]
    ProjectFolderRefused,
    #[serde(rename = "project_resource_not_found")]
    ProjectResourceNotFound,
    #[serde(rename = "project_limit_reached")]
    ProjectLimitReached,
    #[serde(rename = "request_reused")]
    RequestReused,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "project_issues_source_not_found")]
    ProjectIssuesSourceNotFound,
    #[serde(rename = "project_issues_source_not_connected")]
    ProjectIssuesSourceNotConnected,
    #[serde(rename = "project_issues_source_unauthorized")]
    ProjectIssuesSourceUnauthorized,
    #[serde(rename = "project_issues_source_unreachable")]
    ProjectIssuesSourceUnreachable,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
    #[serde(rename = "box_not_found")]
    BoxNotFound,
    #[serde(rename = "project_folder_too_large")]
    ProjectFolderTooLarge,
    #[serde(rename = "folder_pack_gone")]
    FolderPackGone,
    #[serde(rename = "folder_pack_mismatch")]
    FolderPackMismatch,
    #[serde(rename = "project_holds_issues")]
    ProjectHoldsIssues,
    #[serde(rename = "owner_required")]
    OwnerRequired,
    #[serde(rename = "profile_not_usable")]
    ProfileNotUsable,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkOwner {
    pub kind: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSource {
    pub kind: String,
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub repository: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IssueSourceView {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_id: Option<u64>,
    pub state: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmptyResult {}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionRefreshParams {
    pub identity_token: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum BudgetPeriod {
    #[serde(rename = "day")]
    Day,
    #[serde(rename = "month")]
    Month,
}
pub type ListCursor = String;
pub type ArtifactFolderId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactPlace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<ArtifactFolderId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
pub type CloudPageId = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageAccess {
    #[serde(rename = "public")]
    Public,
    #[serde(rename = "link")]
    Link,
    #[serde(rename = "private")]
    Private,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PageKind {
    #[serde(rename = "app")]
    App,
    #[serde(rename = "doc")]
    Doc,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum LiveFeedEnd {
    #[serde(rename = "ended")]
    Ended,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "not_found")]
    NotFound,
    #[serde(rename = "too_slow")]
    TooSlow,
    #[serde(rename = "closing")]
    Closing,
}
pub fn wire_shape_connection_challenge(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("minVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("maxVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("nonce").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("expiresAtSeconds").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.keys().all(|key| {
            ["minVersion", "maxVersion", "nonce", "expiresAtSeconds"].contains(&key.as_str())
        })
    })
}
pub fn wire_shape_product_client_metadata(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("id").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.keys().all(|key| ["id"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_surface_kind(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| ["panel", "web", "desktop", "cli"].contains(&text))
}
pub fn wire_shape_product_surface(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("kind").is_some_and(|field| {
            let _ = field;
            wire_shape_product_surface_kind(field)
        }) && object.get("instance").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object
            .keys()
            .all(|key| ["kind", "instance"].contains(&key.as_str()))
    })
}
pub fn wire_shape_connection_authenticate_params(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("minVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("maxVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_u64()
                .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("nonce").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("credential").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 16384)
        }) && object.get("client").is_some_and(|field| {
            let _ = field;
            wire_shape_product_client_metadata(field)
        }) && object.get("surface").is_some_and(|field| {
            let _ = field;
            wire_shape_product_surface(field)
        }) && object.keys().all(|key| {
            [
                "minVersion",
                "maxVersion",
                "nonce",
                "credential",
                "client",
                "surface",
            ]
            .contains(&key.as_str())
        })
    })
}
pub fn wire_shape_product_resource(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("organizationId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("id").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object
            .keys()
            .all(|key| ["organizationId", "id"].contains(&key.as_str()))
    })
}
pub fn wire_shape_product_grant(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("action").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("resource").is_some_and(|field| {
            let _ = field;
            wire_shape_product_resource(field)
        }) && object
            .keys()
            .all(|key| ["action", "resource"].contains(&key.as_str()))
    })
}
pub fn wire_shape_connection_ready(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.get("version").is_some_and(|field| {
            let _ = field;
            field.as_u64() == Some(1)
        }) && object.get("gatewayId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("buildVersion").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 64)
        }) && object.get("principalId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("organizationId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("membershipId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("credentialId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("audienceId").is_some_and(|field| {
            let _ = field;
            field
                .as_str()
                .is_some_and(|text| text.chars().count() >= 1 && text.chars().count() <= 256)
        }) && object.get("expiresAtSeconds").is_some_and(|field| {
            let _ = field;
            field.is_null()
                || field
                    .as_u64()
                    .is_some_and(|number| number <= 9007199254740991)
        }) && object.get("complete").is_some_and(|field| {
            let _ = field;
            field.as_bool() == Some(true)
        }) && object.get("grants").is_some_and(|field| {
            let _ = field;
            field.as_array().is_some_and(|items| {
                items.len() <= 65536 && items.iter().all(wire_shape_product_grant)
            })
        }) && object.get("methods").is_some_and(|field| {
            let _ = field;
            field.as_array().is_some_and(|items| {
                items.len() <= 1024
                    && items.iter().all(|item| {
                        let _ = item;
                        item.is_string()
                    })
            })
        }) && object.keys().all(|key| {
            [
                "version",
                "gatewayId",
                "buildVersion",
                "principalId",
                "organizationId",
                "membershipId",
                "credentialId",
                "audienceId",
                "expiresAtSeconds",
                "complete",
                "grants",
                "methods",
            ]
            .contains(&key.as_str())
        })
    })
}
