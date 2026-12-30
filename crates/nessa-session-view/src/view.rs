use super::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use serde::Serialize;

pub const MAX_VIEW_BYTES: usize = 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSelectionView {
    pub agent: AgentId,
    pub model: String,
    pub approval_mode: ConversationApprovalMode,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationView {
    #[serde(skip_serializing)]
    pub selection: Option<ConversationSelectionView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_mode_change: Option<ConversationApprovalModeChangeView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_change: Option<ConversationModelChangeView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_change_effect: Option<ConversationModelChangeEffect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<ConversationRuntime>,
    #[serde(rename = "sessionId")]
    pub conversation_id: String,
    pub revision: String,
    pub messages: Vec<ConversationMessage>,
    pub pending: Vec<ConversationPending>,
    pub permissions: Vec<ConversationReviewEntry>,
    pub questions: Vec<ConversationQuestionEntry>,
    pub tools: Vec<ConversationTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::plan::ConversationAgentPlan>,
    pub capabilities: ConversationCapabilities,
    pub lifecycle: ConversationLifecycle,
    pub truncated: bool,
    pub earlier: bool,
    pub queue_complete: bool,
    pub transcript_state: ConversationTranscriptState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction_view_error: Option<String>,
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationSandboxView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_ask: Option<OwnerAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub posts_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<ConversationLeaseView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setup: Vec<ConversationSetup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<ConversationCompanion>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_views: Vec<super::agent_view::ConversationAgentView>,
    pub artifacts: Vec<ConversationArtifact>,
    pub artifacts_total: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artifacts_unread: bool,
    pub notes: Vec<ConversationNote>,
    pub handoffs: Vec<ConversationHandoff>,
    #[serde(default)]
    pub unreadable: Vec<ConversationUnreadable>,
    pub unreadable_truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSandboxView {
    pub state: &'static str,
    pub generation: u64,
    pub since_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wake_budget_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUnreadable {
    pub id: String,
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationTranscriptState {
    NotLoaded,
    Partial,
    CompleteEmpty,
    Complete,
    Stale,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationApprovalModeChangeView {
    pub request_id: String,
    pub requested_mode: String,
    pub status: ConversationApprovalModeChangeStatus,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationApprovalModeChangeStatus {
    Changing,
    RecoveryRequired,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationModelChangeEffect {
    SubsequentResponses,
    NextTurn,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationModelChangeView {
    pub request_id: String,
    pub requested_model: String,
    pub status: ConversationModelChangeStatus,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationModelChangeStatus {
    Changing,
    RecoveryRequired,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLifecycle {
    pub phase: ConversationLifecyclePhase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<ConversationStartupFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_failure: Option<ConversationAttachmentEvidenceFailure>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAttachmentEvidenceFailure {
    pub code: ConversationAttachmentEvidenceFailureCode,
    pub message: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationAttachmentEvidenceFailureCode {
    Audit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLifecyclePhase {
    Absent,
    Starting,
    Attached,
    Failed,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationStartupFailure {
    pub code: ConversationStartupFailureCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit: Option<ConversationAgentExit>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentExit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationStartupFailureCode {
    Audit,
    Provider,
    Storage,
    Cleanup,
    AgentUnavailable,
    ContextNotRestored,
    AgentExited,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authentication_required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_work_failed: Option<bool>,
    pub parts: Vec<ConversationPart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<ConversationPartPosition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steering_offset: Option<usize>,
    #[serde(skip)]
    pub event_count: usize,
    #[serde(skip)]
    pub retained_text: usize,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub turn: u32,
    pub user_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retried: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_attempt: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_owed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_sent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    pub attachments: Vec<ConversationAttachment>,
    pub files: Vec<ConversationLinkedFile>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uploads: Vec<ConversationUploadedFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub press: Option<super::agent_view::ConversationViewPress>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub person_words: Vec<ConversationPersonWords>,
    #[serde(rename = "mcpApp", skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steering_target: Option<String>,
    pub status: ConversationMessageStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<ConversationUsageLimit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<ConversationBudgetExhausted>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_facts: Option<ConversationTurnFacts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::plan::ConversationAgentPlan>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<super::agent_view::ConversationAgentView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationTurnFacts {
    pub initiator_id: String,
    pub owning_group_id: String,
    pub payer_kind: ConversationPayerKind,
    pub payer_id: String,
    pub payer_fallback: bool,
    pub profile_id: String,
    pub profile_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationBudgetExhausted {
    pub scope: ConversationBudgetScope,
    pub period: ConversationBudgetPeriod,
    pub period_end_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationBudgetScope {
    Organization,
    Team,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationBudgetPeriod {
    Day,
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationPayerKind {
    Team,
    Organization,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPartPosition {
    pub part: usize,
    pub byte: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationPoint {
    pub execution_id: String,
    pub at: Option<ConversationPartPosition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationBound {
    Point(ConversationPoint),
    Turn(usize),
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationEarlier {
    #[serde(rename = "sessionId")]
    pub conversation_id: String,
    pub messages: Vec<ConversationMessage>,
    pub tools: Vec<ConversationTool>,
    pub handoffs: Vec<ConversationHandoff>,
    pub more: bool,
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationUsageLimitProvider(pub nessa_types::agents::AgentId);

impl Serialize for ConversationUsageLimitProvider {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationUsageLimitRecovery {
    TimedReset,
    UserAction,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUsageLimit {
    pub provider: ConversationUsageLimitProvider,
    pub recovery: ConversationUsageLimitRecovery,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_resuming: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upgrade_url: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPending {
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub text: String,
    pub attachments: Vec<ConversationAttachment>,
    pub files: Vec<ConversationLinkedFile>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uploads: Vec<ConversationUploadedFile>,
    #[serde(rename = "mcpApp", skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub mode: ConversationPendingMode,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessageApp {
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub tool_id: String,
    pub server: String,
    pub tool: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentSource {
    #[serde(rename = "sessionId")]
    pub conversation_id: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAttachment {
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLinkedFile {
    pub path: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPersonWords {
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifactAsk {
    pub artifact_id: String,
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationReviewEntry {
    #[serde(rename = "reviewId")]
    pub review: String,
    pub origin: ConversationReviewKind,
    pub tool_name: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationReviewKind {
    Harness,
    #[serde(rename = "mcpApp")]
    App,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPermission {
    #[serde(rename = "reviewId")]
    pub review: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub permission_id: String,
    pub tool_id: String,
    pub title: String,
    pub tool_name: String,
    pub arguments_json: String,
    pub options: Vec<ConversationPermissionOption>,
    pub origin: ConversationPermissionOrigin,
    pub ask: ConversationPermissionAsk,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<ConversationPermissionDeadline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<ConversationBrowserAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publish: Option<ConversationPublishAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<ConversationPush>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPush {
    pub remote: String,
    pub branch: String,
    pub commits: Vec<ConversationPushedCommit>,
    pub more: u64,
    pub forced: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPushedCommit {
    pub id: String,
    pub title: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPublishAsk {
    pub artifact_id: String,
    pub version: u32,
    pub title: String,
    pub kind: ConversationPublishKind,
    pub access: ConversationPublishAccess,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub together: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub taken_down: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationPublishKind {
    App,
    Doc,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationPublishAccess {
    Public,
    Link,
    Private,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationBrowserAsk {
    pub tool: ConversationBrowserTool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<ConversationBrowserStep>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<ConversationBrowserTab>,
    #[serde(skip_serializing_if = "is_zero")]
    pub tabs_omitted: u32,
}
pub const MAX_BROWSER_CARD_TABS: usize = 16;
pub const MAX_BROWSER_TAB_TITLE_CHARS: usize = 120;
pub const MAX_BROWSER_CARD_TAB_BYTES: usize = 4_000;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationBrowserTab {
    pub title: String,
    pub site: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationBrowserTool {
    BrowserTabs,
    BrowserRead,
    BrowserScreenshot,
    BrowserNavigate,
    BrowserAct,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationBrowserStep {
    pub kind: ConversationBrowserStepKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omitted: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationBrowserStepKind {
    Click,
    Type,
    Press,
    Scroll,
    Select,
    WaitForLoad,
}
pub const MAX_BROWSER_STEP_TEXT_CHARS: usize = 120;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPermissionDeadline {
    pub wait_ms: u64,
    pub due_at_ms: u64,
    pub effect: ConversationPermissionOptionEffect,
    pub reason: String,
    pub stops_turn: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPermissionAsk {
    Tool,
    Message,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConversationPermissionOrigin {
    Harness,
    #[serde(rename = "mcpApp")]
    App {
        server: String,
        tool: String,
    },
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPermissionOption {
    pub id: String,
    pub label: String,
    pub effect: ConversationPermissionOptionEffect,
    pub remembers: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPermissionOptionEffect {
    Allow,
    Deny,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationQuestionEntry {
    #[serde(rename = "questionSetId")]
    pub question: String,
    pub message: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationQuestion {
    #[serde(rename = "questionSetId")]
    pub question: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub question_id: String,
    pub message: String,
    pub questions: Vec<ConversationAsked>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAsked {
    pub key: String,
    pub prompt: String,
    pub header: Option<String>,
    pub multi_select: bool,
    pub free_text: bool,
    pub required: bool,
    pub options: Vec<ConversationAnswerOption>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAnswerOption {
    pub value: String,
    pub label: String,
    pub description: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationTool {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_task_id: Option<String>,
    pub input: String,
    pub details: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp: Option<ConversationMcpTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_hooks: Option<NativeHooksChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ConversationToolChange>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changes_cut: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<ConversationToolStep>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub steps_cut: bool,
}
pub const MAX_TOOL_STEPS: usize = 32;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationToolStep {
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
pub const MAX_TOOL_CHANGES: usize = 16;
pub const MAX_TOOL_CHANGE_SIDE_BYTES: usize = 7000;
pub const MAX_TOOL_CHANGE_PATH_BYTES: usize = 4096;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationToolChange {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub after: String,
    pub cut: bool,
}
pub const MAX_STRUCTURED_CONTENT_BYTES: usize = 16384;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationMcpTool {
    pub server: String,
    pub tool: String,
    #[serde(rename = "resourceUri", skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    #[serde(rename = "argumentsJson", skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCapabilities {
    pub queue: bool,
    pub steer: bool,
    pub resume: bool,
    pub permissions: bool,
    pub image_input: bool,
    pub agent_features: ConversationAgentFeatures,
}

impl ConversationCapabilities {
    pub fn read_only() -> Self {
        Self {
            queue: false,
            steer: false,
            resume: false,
            permissions: false,
            image_input: false,
            agent_features: ConversationAgentFeatures::unnegotiated(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentFeatures {
    pub permission_denial: PermissionDenialSupport,
    pub native_hook_suppression: NativeHookSuppressionSupport,
    pub native_hooks: NativeHooksChoice,
    pub compaction_reporting: CompactionReportingSupport,
    pub model_switch_reporting: ModelSwitchReportingSupport,
    pub permission_deferral: PermissionDeferralSupport,
    pub elicitation_forwarding: ElicitationForwardingSupport,
    pub pre_tool_policy: PreToolPolicySupport,
    pub policy_end_turn: PolicyEndTurnSupport,
    #[serde(rename = "policyCloseAgentSession")]
    pub policy_close_session: PolicyCloseSessionSupport,
    pub incoming_elicitation: IncomingElicitationSupport,
}

impl ConversationAgentFeatures {
    pub fn unnegotiated() -> Self {
        Self {
            permission_denial: PermissionDenialSupport::Unknown,
            native_hook_suppression: NativeHookSuppressionSupport::Unknown,
            native_hooks: NativeHooksChoice::Off,
            compaction_reporting: CompactionReportingSupport::UnsupportedNotImplemented,
            model_switch_reporting: ModelSwitchReportingSupport::UnsupportedNotImplemented,
            permission_deferral: PermissionDeferralSupport::UnsupportedNotImplemented,
            elicitation_forwarding: ElicitationForwardingSupport::Unknown,
            pre_tool_policy: PreToolPolicySupport::UnsupportedNotImplemented,
            policy_end_turn: PolicyEndTurnSupport::Unknown,
            policy_close_session: PolicyCloseSessionSupport::Unknown,
            incoming_elicitation: IncomingElicitationSupport::Unknown,
        }
    }
}

macro_rules! support_enum {
    ($name:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }
    };
}

support_enum!(PermissionDenialSupport {
    Unknown,
    Unsupported,
    SupportedForOfferedPermissionReviews
});
support_enum!(NativeHookSuppressionSupport {
    Unknown,
    Unsupported,
    SupportedForUserConfiguredHooks
});
support_enum!(NativeHooksChoice { Off, On });
support_enum!(CompactionReportingSupport {
    UnsupportedNotImplemented,
    SupportedWithInvocationCorrelation
});
support_enum!(ModelSwitchReportingSupport {
    UnsupportedNotImplemented,
    SupportedAfterValidatedSwitch
});
support_enum!(PermissionDeferralSupport {
    UnsupportedNotImplemented,
    Unsupported,
    SupportedWithNonterminalOutcome
});
support_enum!(ElicitationForwardingSupport {
    Unknown,
    Unsupported,
    SupportedWithCorrelatedRoundTrip
});
support_enum!(PreToolPolicySupport {
    Unknown,
    UnsupportedNotImplemented,
    SupportedAtPermissionGate
});
support_enum!(PolicyEndTurnSupport {
    Unknown,
    Unsupported,
    SupportedForCurrentInvocation
});
support_enum!(PolicyCloseSessionSupport {
    Unknown,
    Unsupported,
    SupportedForSession
});
support_enum!(IncomingElicitationSupport {
    Unknown,
    Unsupported,
    SupportedWithCorrelatedRoundTrip
});

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationList {
    pub conversations: Vec<ConversationListEntry>,
    pub complete: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationObservation {
    pub conversations: Vec<ConversationListEntry>,
    pub complete: bool,
    pub cursor: Option<ConversationObservationCursor>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationObservationCursor {
    pub incarnation: String,
    pub boundary: u64,
    pub creation: u64,
    pub id: String,
    pub owner: Option<nessa_auth_core::OwnerRef>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationListEntry {
    pub conversation_id: String,
    pub title: Option<String>,
    pub preview: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub running: bool,
    pub archived: bool,
    pub channel_id: Option<String>,
    pub ask: Option<OwnerAsk>,
    pub questions: Vec<ConversationQuestionEntry>,
    pub running_since_ms: Option<u64>,
    pub plan: Option<ListedPlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedPlan {
    pub completed: u16,
    pub in_progress: u16,
    pub total: u16,
}

pub const MAX_ASK_QUESTION_WORDS: usize = 20;
pub const MAX_ASK_QUESTION_BYTES: usize = 160;
pub const MAX_ASK_LABEL_BYTES: usize = 40;
pub const MAX_ASK_LINE_BYTES: usize = 200;
pub const MIN_ASK_CHOICES: usize = 2;
pub const MAX_ASK_CHOICES: usize = 4;
pub const MAX_ASK_DETAILS: usize = 2;
pub const MAX_ASK_DETAIL_BYTES: usize = 120;
pub const MAX_ASK_BACKGROUND_BYTES: usize = 3000;
pub const MAX_ASK_CHOICE_DETAIL_BYTES: usize = 2000;
pub const MAX_ASK_STEPS: usize = 6;
pub const MAX_ASK_STEP_BYTES: usize = 120;
pub const MAX_ASK_ASSUMPTIONS: usize = 4;
pub const MAX_ASK_JSON_BYTES: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAsk {
    pub ask_id: String,
    pub question: String,
    pub choices: Vec<OwnerAskChoice>,
    pub recommended: u8,
    pub reason: String,
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_pause_ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<RaisedAccess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick: Option<AutoPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<AskAssumption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_of: Option<String>,
    #[serde(default, skip_serializing_if = "OwnerAskKind::is_decision")]
    pub kind: OwnerAskKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screening_deadline_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stakes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_you: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnerAskKind {
    #[default]
    Decision,
    Rule,
}

impl OwnerAskKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Rule => "rule",
        }
    }

    fn is_decision(kind: &Self) -> bool {
        *kind == Self::Decision
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoPick {
    Allowed,
    Never,
}

impl AutoPick {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::Never => "never",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AskRuleRef {
    pub id: String,
    pub rev: u64,
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawAskAssumption {
    text: String,
    basis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rule: Option<AskRuleRef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(try_from = "RawAskAssumption", into = "RawAskAssumption")]
pub struct AskAssumption {
    pub text: String,
    pub basis: AssumptionBasis,
}

impl TryFrom<RawAskAssumption> for AskAssumption {
    type Error = &'static str;

    fn try_from(raw: RawAskAssumption) -> Result<Self, Self::Error> {
        let basis = match (raw.basis.as_str(), raw.rule) {
            ("guess", None) => AssumptionBasis::Guess,
            ("fact", None) => AssumptionBasis::Fact,
            ("rule", Some(rule)) if !rule.id.trim().is_empty() && rule.rev >= 1 => {
                AssumptionBasis::Rule {
                    id: rule.id,
                    rev: rule.rev,
                }
            }
            _ => return Err("invalid assumption basis"),
        };
        Ok(Self {
            text: raw.text,
            basis,
        })
    }
}

impl From<AskAssumption> for RawAskAssumption {
    fn from(assumption: AskAssumption) -> Self {
        match assumption.basis {
            AssumptionBasis::Guess => Self {
                text: assumption.text,
                basis: "guess".to_owned(),
                rule: None,
            },
            AssumptionBasis::Fact => Self {
                text: assumption.text,
                basis: "fact".to_owned(),
                rule: None,
            },
            AssumptionBasis::Rule { id, rev } => Self {
                text: assumption.text,
                basis: "rule".to_owned(),
                rule: Some(AskRuleRef { id, rev }),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssumptionBasis {
    Guess,
    Fact,
    Rule { id: String, rev: u64 },
}

impl AssumptionBasis {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Guess => "guess",
            Self::Fact => "fact",
            Self::Rule { .. } => "rule",
        }
    }

    pub fn rule_ref(&self) -> Option<(&str, u64)> {
        match self {
            Self::Rule { id, rev } => Some((id.as_str(), *rev)),
            Self::Guess | Self::Fact => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskUndo {
    Easy,
    Costly,
    No,
}

impl AskUndo {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Costly => "costly",
            Self::No => "no",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskPick {
    Folder,
}

impl AskPick {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Folder => "folder",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskEffort {
    Small,
    Medium,
    Large,
}

impl AskEffort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaisedAccess {
    Auto,
    Full,
}

impl RaisedAccess {
    pub fn mode(self) -> ConversationApprovalMode {
        match self {
            Self::Auto => ConversationApprovalMode::Auto,
            Self::Full => ConversationApprovalMode::Full,
        }
    }

    pub fn of(mode: ConversationApprovalMode) -> Option<Self> {
        match mode {
            ConversationApprovalMode::Ask => None,
            ConversationApprovalMode::Auto => Some(Self::Auto),
            ConversationApprovalMode::Full => Some(Self::Full),
        }
    }

    pub fn held_at(self, mode: ConversationApprovalMode) -> bool {
        let rank = |mode| match mode {
            ConversationApprovalMode::Ask => 0,
            ConversationApprovalMode::Auto => 1,
            ConversationApprovalMode::Full => 2,
        };
        rank(mode) >= rank(self.mode())
    }

    pub fn question(self) -> &'static str {
        match self {
            Self::Auto => "Allow auto approval in this chat?",
            Self::Full => "Allow full access in this chat?",
        }
    }

    pub fn grants(self) -> [&'static str; 3] {
        match self {
            Self::Auto => [
                "Agents in this chat can run most commands without asking",
                "They still ask you before risky steps",
                "You can undo this from Access, under the message box",
            ],
            Self::Full => [
                "Agents in this chat can run any command",
                "They won't ask you before they act",
                "You can undo this from Access, under the message box",
            ],
        }
    }

    pub fn ask(self, ask_id: String, reason: String) -> OwnerAsk {
        let raised = match self {
            Self::Auto => "Raises this chat to Auto approval.",
            Self::Full => "Raises this chat to Full access.",
        };
        OwnerAsk {
            ask_id,
            question: self.question().to_owned(),
            choices: vec![
                OwnerAskChoice {
                    label: ACCESS_APPROVE.to_owned(),
                    consequence: raised.to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
                OwnerAskChoice {
                    label: ACCESS_DECLINE.to_owned(),
                    consequence: "Keeps this chat's access as it is.".to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
                    picks: None,
                },
            ],
            recommended: 1,
            reason,
            asked_at_ms: 0,
            shown_at_ms: None,
            call_pause_ended_at_ms: None,
            access: Some(self),
            summary: None,
            auto_pick: None,
            background: None,
            steps: Vec::new(),
            assumptions: Vec::new(),
            asked_of: None,
            kind: OwnerAskKind::Decision,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
        }
    }
}

pub const ACCESS_APPROVE: &str = "Approve";
pub const ACCESS_DECLINE: &str = "Not now";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskChoice {
    pub label: String,
    pub consequence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<AskUndo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<AskEffort>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pros: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cons: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picks: Option<AskPick>,
}

impl OwnerAskChoice {
    pub fn may_be_sent_for_the_person(&self) -> bool {
        self.undo == Some(AskUndo::Easy) && self.picks.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerAskRefusal {
    QuestionTooLong,
    Choices,
    LineTooLong,
    Recommended,
    NotOneLine,
    Key,
    Access,
    Details,
    AutoPick,
}

pub fn is_interaction_key(key: &str) -> bool {
    key.len() == 32
        && key
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl OwnerAskRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::QuestionTooLong => "ask_question_too_long",
            Self::Choices => "ask_choices",
            Self::LineTooLong => "ask_line_too_long",
            Self::Recommended => "ask_recommended",
            Self::NotOneLine => "ask_not_one_line",
            Self::Key | Self::Access => "invalid_request",
            Self::Details => "ask_details",
            Self::AutoPick => "ask_auto_pick",
        }
    }
}

impl OwnerAsk {
    pub fn is_screening(&self) -> bool {
        self.shown_at_ms.is_none() && self.screening_deadline_ms.is_some()
    }

    pub fn check(&self) -> Result<(), OwnerAskRefusal> {
        let one_line = |text: &str| !text.chars().any(char::is_control);
        let line = |text: &str, bytes: usize| {
            let text = text.trim();
            !text.is_empty() && text.len() <= bytes
        };
        let mut parts = vec![self.question.as_str(), self.reason.as_str()];
        parts.extend(self.summary.as_deref());
        parts.extend(self.steps.iter().map(String::as_str));
        parts.extend(
            self.assumptions
                .iter()
                .map(|assumption| assumption.text.as_str()),
        );
        for choice in &self.choices {
            parts.push(&choice.label);
            parts.push(&choice.consequence);
            parts.extend(choice.pros.iter().chain(&choice.cons).map(String::as_str));
        }
        if !parts.into_iter().all(one_line) {
            return Err(OwnerAskRefusal::NotOneLine);
        }
        if !line(&self.question, MAX_ASK_QUESTION_BYTES)
            || self.question.split_whitespace().count() > MAX_ASK_QUESTION_WORDS
        {
            return Err(OwnerAskRefusal::QuestionTooLong);
        }
        if !(MIN_ASK_CHOICES..=MAX_ASK_CHOICES).contains(&self.choices.len()) {
            return Err(OwnerAskRefusal::Choices);
        }
        let mut labels = std::collections::HashSet::new();
        for choice in &self.choices {
            if !line(&choice.label, MAX_ASK_LABEL_BYTES)
                || !line(&choice.consequence, MAX_ASK_LINE_BYTES)
            {
                return Err(OwnerAskRefusal::LineTooLong);
            }
            if !labels.insert(choice.label.trim().to_lowercase()) {
                return Err(OwnerAskRefusal::Choices);
            }
        }
        if !line(&self.reason, MAX_ASK_LINE_BYTES) {
            return Err(OwnerAskRefusal::LineTooLong);
        }
        if usize::from(self.recommended) >= self.choices.len() {
            return Err(OwnerAskRefusal::Recommended);
        }
        let details = |lines: &[String]| {
            lines.len() <= MAX_ASK_DETAILS
                && lines.iter().all(|text| line(text, MAX_ASK_DETAIL_BYTES))
        };
        let summary = self
            .summary
            .as_deref()
            .is_none_or(|text| line(text, MAX_ASK_LINE_BYTES));
        let markdown = |text: &str, bytes: usize| {
            !text.trim().is_empty()
                && text.len() <= bytes
                && !text
                    .chars()
                    .any(|character| character.is_control() && !matches!(character, '\n' | '\t'))
        };
        let background = self
            .background
            .as_deref()
            .is_none_or(|text| markdown(text, MAX_ASK_BACKGROUND_BYTES));
        let steps = self.steps.len() <= MAX_ASK_STEPS
            && self.steps.iter().all(|step| line(step, MAX_ASK_STEP_BYTES));
        let assumptions = self.assumptions.len() <= MAX_ASK_ASSUMPTIONS
            && self.assumptions.iter().all(|assumption| {
                line(&assumption.text, MAX_ASK_LINE_BYTES)
                    && match &assumption.basis {
                        AssumptionBasis::Guess | AssumptionBasis::Fact => true,
                        AssumptionBasis::Rule { id, rev } => {
                            one_line(id)
                                && line(
                                    id,
                                    nessa_conversation_core::project_rules::MAX_RULE_ID_BYTES,
                                )
                                && *rev >= 1
                        }
                    }
            });
        let stakes_ok = self
            .stakes
            .as_deref()
            .is_none_or(|s| matches!(s, "low" | "medium" | "high"));
        let why_you_ok = self.why_you.as_deref().is_none_or(|text| {
            line(
                text,
                nessa_conversation_core::decision_helper::MAX_WHY_YOU_BYTES,
            )
        });
        if !summary
            || !background
            || !steps
            || !assumptions
            || !stakes_ok
            || !why_you_ok
            || !self.choices.iter().all(|choice| {
                details(&choice.pros)
                    && details(&choice.cons)
                    && choice
                        .detail
                        .as_deref()
                        .is_none_or(|text| markdown(text, MAX_ASK_CHOICE_DETAIL_BYTES))
            })
        {
            return Err(OwnerAskRefusal::Details);
        }
        if serde_json::to_vec(self).map_or(true, |json| json.len() > MAX_ASK_JSON_BYTES) {
            return Err(OwnerAskRefusal::Details);
        }
        if self.kind == OwnerAskKind::Rule {
            if self.access.is_some() {
                return Err(OwnerAskRefusal::Access);
            }
            if self.auto_pick == Some(AutoPick::Allowed) {
                return Err(OwnerAskRefusal::AutoPick);
            }
        }
        if self.auto_pick == Some(AutoPick::Allowed) && !self.recommended_may_be_sent() {
            return Err(OwnerAskRefusal::AutoPick);
        }
        if !is_interaction_key(&self.ask_id) {
            return Err(OwnerAskRefusal::Key);
        }
        if let Some(access) = self.access {
            let mut written = access.ask(self.ask_id.clone(), self.reason.clone());
            written.asked_at_ms = self.asked_at_ms;
            written.shown_at_ms = self.shown_at_ms;
            written.call_pause_ended_at_ms = self.call_pause_ended_at_ms;
            written.asked_of = self.asked_of.clone();
            if written != *self {
                return Err(OwnerAskRefusal::Access);
            }
        }
        Ok(())
    }

    pub fn auto_pick_deadline(&self, settings: DecisionSettings) -> Option<u64> {
        nessa_conversation_core::decision_helper::auto_pick_due_if_shown(
            self.shown_at_ms,
            self.call_pause_ended_at_ms,
            u64::from(settings.auto_pick_after_seconds) * 1000,
        )
    }

    pub fn named_choice(&self, text: &str) -> Option<usize> {
        let said = text.trim();
        let exact = self
            .choices
            .iter()
            .position(|choice| said.eq_ignore_ascii_case(choice.label.trim()));
        exact.or_else(|| {
            self.choices
                .iter()
                .enumerate()
                .filter(|(_, choice)| {
                    let label = choice.label.trim();
                    said.get(..label.len())
                        .is_some_and(|start| start.eq_ignore_ascii_case(label))
                        && said[label.len()..].starts_with(". ")
                })
                .max_by_key(|(_, choice)| choice.label.trim().len())
                .map(|(index, _)| index)
        })
    }

    pub fn recommended_undo(&self) -> Option<AskUndo> {
        self.choices
            .get(usize::from(self.recommended))
            .and_then(|choice| choice.undo)
    }

    pub fn recommended_may_be_sent(&self) -> bool {
        self.choices
            .get(usize::from(self.recommended))
            .is_some_and(OwnerAskChoice::may_be_sent_for_the_person)
    }
}
pub const MIN_AUTO_PICK_SECONDS: u32 = 60;
pub const MAX_AUTO_PICK_SECONDS: u32 = 24 * 60 * 60;
pub const DEFAULT_AUTO_PICK_SECONDS: u32 = 5 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionSettings {
    pub auto_pick: bool,
    pub auto_pick_after_seconds: u32,
}

pub const MAX_DECISION_ANSWER_BYTES: usize = 1024;
pub const MAX_DECISION_OUTCOME_JSON_BYTES: usize = 8192;

pub const MAX_DECISIONS_LISTED: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecision {
    pub ask: OwnerAsk,
    pub outcome: Option<OwnerDecisionOutcome>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_pick_paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_show_anyway: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state",
    deny_unknown_fields
)]
pub enum OwnerDecisionOutcome {
    Decided {
        text: String,
        choice: Option<u8>,
        at_ms: u64,
        settled_by: DecisionActor,
    },
    Returned {
        reason: String,
        at_ms: u64,
        settled_by: DecisionActor,
    },
    Replaced {
        by: String,
        at_ms: u64,
    },
    Withdrawn {
        at_ms: u64,
    },
}

impl OwnerDecisionOutcome {
    pub fn answered(ask: &OwnerAsk, text: &str, at_ms: u64, settled_by: DecisionActor) -> Self {
        let said = text.trim();
        let choice = ask.named_choice(said);
        Self::Decided {
            text: cut_answer(said),
            choice: choice.and_then(|index| u8::try_from(index).ok()),
            at_ms,
            settled_by,
        }
    }

    pub fn settled(ask: &OwnerAsk, text: &str, at_ms: u64, settlement: Settlement) -> Self {
        match settlement.kind {
            SettleKind::Decided => Self::answered(ask, text, at_ms, settlement.by),
            SettleKind::Returned => Self::Returned {
                reason: cut_answer(
                    text.trim()
                        .strip_prefix(RETURN_PREFIX)
                        .unwrap_or(text.trim())
                        .trim(),
                ),
                at_ms,
                settled_by: settlement.by,
            },
        }
    }
}

pub const RETURN_PREFIX: &str = "Rethink: ";

pub fn return_prompt(words: &str) -> String {
    format!("{RETURN_PREFIX}{}", words.trim())
}

fn cut_answer(said: &str) -> String {
    let mut end = said.len().min(MAX_DECISION_ANSWER_BYTES);
    while !said.is_char_boundary(end) {
        end -= 1;
    }
    said[..end].to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettleKind {
    Decided,
    Returned,
}

impl SettleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decided => "decided",
            Self::Returned => "returned",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settlement {
    pub by: DecisionActor,
    pub kind: SettleKind,
}

impl Settlement {
    pub fn decided(by: DecisionActor) -> Self {
        Self {
            by,
            kind: SettleKind::Decided,
        }
    }
}

pub const AUTO_PICK_SURFACE: &str = "auto-pick";

pub const HELPER_SURFACE: &str = "decision-helper";

pub const ISSUES_SURFACE: &str = "nessa-issues";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionActor {
    Chat,
    Pill,
    Voice,
    AutoPick,
    Helper,
}

impl DecisionActor {
    pub const ALL: [DecisionActor; 5] = [
        Self::Chat,
        Self::Pill,
        Self::Voice,
        Self::AutoPick,
        Self::Helper,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Pill => "pill",
            Self::Voice => "voice",
            Self::AutoPick => "auto_pick",
            Self::Helper => "helper",
        }
    }
}

impl OwnerAsk {
    pub fn auto_pick_text(&self, after_seconds: u32) -> Option<String> {
        let choice = self.choices.get(usize::from(self.recommended))?;
        Some(format!(
            "{}. Picked for you on “{}”: no answer in {}.",
            choice.label.trim(),
            self.question.trim(),
            wait_words(after_seconds)
        ))
    }
}

pub fn wait_words(seconds: u32) -> String {
    let (amount, one, many) = if seconds.is_multiple_of(3600) {
        (seconds / 3600, "hour", "hours")
    } else if seconds.is_multiple_of(60) {
        (seconds / 60, "minute", "minutes")
    } else {
        (seconds, "second", "seconds")
    };
    format!("{amount} {}", if amount == 1 { one } else { many })
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionReceipt {
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub disposition: ConversationDisposition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationMessageStatus {
    Queued,
    Running,
    Completed,
    Cancelled,
    Failed,
    Injected,
    Unresolved,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPendingMode {
    Queued,
    Steering,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationDisposition {
    Queued,
    Injected,
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationReorderOutcome {
    Applied,
    Unchanged,
    QueueChanged,
    PriorityConflict,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCompanion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String>,
    pub view: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub lends: CompanionLends,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_use: Option<CompanionUse>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionUse {
    pub number: u64,
    pub tool: String,
    pub sent: Vec<CompanionUseNumber>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<Vec<CompanionUseNumber>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionUseNumber {
    pub name: String,
    pub value: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CompanionLends {
    #[default]
    Everything,
    Reading,
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSetup {
    pub state: ConversationSetupState,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub steps: Vec<ConversationSetupStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationSetupState {
    Running,
    Ready,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSetupStep {
    pub step: ConversationSetupStepKind,
    pub started_at_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationSetupStepKind {
    Creating,
    Waking,
    Installing,
    Connecting,
    Starting,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLeaseView {
    pub state: ConversationLeaseState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<ConversationLeaseEnvironment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationLeaseSandbox>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<ConversationLeaseCause>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<ConversationLeaseCleanup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<ConversationLeaseRefusal>,
    pub dropped_events: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commands: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseState {
    Live,
    Ending,
    Ended,
    Interrupted,
    Refused,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseEnvironment {
    Boat,
    Here,
    Ssh,
    Peer,
    OrgSandbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseSandbox {
    HarnessDefault,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseCause {
    Stopped,
    Closed,
    Revoked,
    Expired,
    Lost,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseCleanup {
    Confirmed,
    Forced,
    NotHeld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseRefusal {
    SandboxUnavailable,
    EnvironmentUnreachable,
    EnvironmentVersionMismatch,
    EnvironmentBusy,
    AgentUnavailable,
    EnvironmentPlatformUnsupported,
    EnvironmentInstallFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifact {
    pub artifact_id: String,
    pub version: u32,
    pub source: ConversationArtifactSource,
    pub actor: ConversationArtifactActor,
    #[serde(rename = "recordedAtMs")]
    pub recorded_at: u64,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifactSource {
    pub kind: ConversationArtifactSourceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<String>,
    #[serde(rename = "plugin", skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationArtifactSourceKind {
    Lease,
    Person,
    #[serde(rename = "plugin")]
    App,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifactActor {
    pub kind: ConversationArtifactActorKind,
    pub person: String,
    pub surface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationArtifactActorKind {
    Person,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationNote {
    pub message_id: String,
    pub text: String,
    pub accepted_at_ms: u64,
    pub delivery: ConversationNoteDelivery,
    pub delivery_state: ConversationNoteState,
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationNoteRetiredReason>,
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    pub author: ConversationNoteAuthor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteDelivery {
    RecordOnly,
    NextTurn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteState {
    Recorded,
    Pending,
    Assigned,
    Retired,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteRetiredReason {
    Expired,
    PermissionLost,
    Withdrawn,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoff {
    pub handoff_id: String,
    pub kind: ConversationHandoffKind,
    pub at_ms: u64,
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ConversationHandoffAgent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<ConversationHandoffAgent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<ConversationCarriedTurn>,
    #[serde(skip_serializing_if = "is_zero")]
    pub omitted_turns: u32,
}
fn is_zero(value: &u32) -> bool {
    *value == 0
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationHandoffKind {
    Switch,
    Restart,
    Fork,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoffAgent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCarriedTurn {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationNoteAuthor {
    pub kind: ConversationNoteAuthorKind,
    pub surface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteAuthorKind {
    Owner,
    Grant,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationRuntime {
    pub model: String,
    pub provider: String,
    pub workspace: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    pub offset: usize,
    pub kind: String,
    pub text: String,
    pub tool_id: String,
    pub notice_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notice_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<ConversationSkippedAsk>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSkippedAsk {
    pub tool_id: String,
    pub tool_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUploadedFile {
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
    pub name: String,
}
