use super::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;
use serde::Serialize;

/// Most bytes of a conversation view's application transcript body, as the
/// projection bounds it; product catalogue enrichment is serialized
/// afterward. A device reads a saved view against the same bound.
pub const MAX_VIEW_BYTES: usize = 60_000;

/// Current confirmed selection used to enrich the product view from the same
/// catalog that powers agents.list. Equality lets Projection own replacements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSelectionView {
    pub agent: AgentId,
    pub model: String,
    pub approval_mode: ConversationApprovalMode,
}

/// A bounded replacement view. Its revision is transient and is not a durable event cursor.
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
    /// Every review waiting on a person now, as the live review owners hold
    /// them, oldest first: a small entry of fixed size each, never given up
    /// for the view's size. What each shows is read with
    /// `reviews.read`.
    pub permissions: Vec<ConversationReviewEntry>,
    /// Questions the agent is waiting on, oldest first.
    pub questions: Vec<ConversationQuestionEntry>,
    pub tools: Vec<ConversationTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::plan::ConversationAgentPlan>,
    pub capabilities: ConversationCapabilities,
    pub lifecycle: ConversationLifecycle,
    /// Something was left out that no read gives back: a gap between the
    /// turns listed, a tool's output, a note. Older turns that are only
    /// before the first one listed are [`Self::earlier`] instead.
    pub truncated: bool,
    /// Turns, or the start of the first turn listed, came before what this
    /// view lists and are read with `sessions.getEarlier`. Always sent.
    pub earlier: bool,
    /// Whether the bounded view contains every currently waiting identity.
    pub queue_complete: bool,
    /// Completeness of the committed transcript independently of display limits.
    pub transcript_state: ConversationTranscriptState,
    /// Why whole pending interactions were omitted from the bounded display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction_view_error: Option<String>,
    /// The name the gateway gave the conversation from its first message —
    /// the same title `sessions.list` shows, from the same summary — or
    /// `None` before anything was said. Always on the wire, as `null` then.
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationSandboxView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<String>,
    /// The conversation's latest lease: where its agent runs and under what
    /// limits, or why it could not. Absent before any lease was recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<ConversationLeaseView>,
    /// Getting a cloud machine ready for its agent, oldest first: the
    /// opening under way, if any, and the last one that finished, as this
    /// gateway saw them since it started (`SetupSteps`). Empty, and not
    /// sent, for a conversation that runs on no cloud machine.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setup: Vec<ConversationSetup>,
    /// Artifacts the conversation recorded, each held when it was recorded,
    /// the newest `nessa_projection::MAX_VIEW_ARTIFACTS`
    /// in the order they were recorded. Empty before any was recorded. A
    /// record is history: it stays when the hold is let go, as closing the
    /// conversation does, and whether the bytes are still held is asked
    /// when they are fetched.
    pub artifacts: Vec<ConversationArtifact>,
    pub artifacts_total: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artifacts_unread: bool,
    /// Notes left in the conversation, the newest
    /// `nessa_projection::MAX_VIEW_NOTES` in the order
    /// they were left. Empty before any was left.
    pub notes: Vec<ConversationNote>,
    /// Switches and the fork the conversation began as, in the order they
    /// were recorded, at most `nessa_projection::MAX_VIEW_HANDOFFS`,
    /// the newest. Empty before any.
    pub handoffs: Vec<ConversationHandoff>,
    /// Records this read could not apply, oldest first, at most 32. Empty
    /// when every record could be read. Always sent, including when empty,
    /// and a chat with no turns may still list these.
    #[serde(default)]
    pub unreadable: Vec<ConversationUnreadable>,
    /// More records could not be read than [`Self::unreadable`] lists. The
    /// transcript ends with one line for that. Always sent.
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

/// One saved record the fold could not read. `id` is its physical position.
/// `after_execution_id` is the last turn accepted when it was skipped.
///
/// The line a transcript draws for this is where a future report action
/// attaches. This view does not carry a report control.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUnreadable {
    pub id: String,
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
}

/// Product status of the last physical committed read.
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
/// An acknowledged model change follows the native harness boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationModelChangeEffect {
    /// Claude uses the selection for subsequent responses.
    SubsequentResponses,
    /// Codex snapshots the selection when the next native turn starts.
    NextTurn,
}
/// The pending request is separate from the last durably confirmed selection.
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
/// Current provider attachment lifecycle. It grants no operation authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLifecycle {
    pub phase: ConversationLifecyclePhase,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<ConversationStartupFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_failure: Option<ConversationAttachmentEvidenceFailure>,
}
/// Bounded diagnostic for late mandatory attachment-audit evidence failure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAttachmentEvidenceFailure {
    pub code: ConversationAttachmentEvidenceFailureCode,
    pub message: String,
}
/// The only cause of phase-independent attachment evidence failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationAttachmentEvidenceFailureCode {
    Audit,
}
/// Product-facing provider attachment phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLifecyclePhase {
    Absent,
    Starting,
    Attached,
    Failed,
}
/// Bounded diagnostic for the latest failed provider attachment.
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
/// Stable category for a provider attachment failure.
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
    /// This failed turn also failed independent required work, beside an
    /// authentication refusal or a usage limit. The person-facing diagnostic
    /// stays in `error`. Absent for a pure refusal or a pure usage limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_work_failed: Option<bool>,
    pub parts: Vec<ConversationPart>,
    /// Where the turn's first listed part starts in the whole turn, when the
    /// view begins partway through it. What comes before — the person's
    /// message and the parts ahead of it — is read with
    /// `sessions.getEarlier`. Absent when the turn is listed from its
    /// start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<ConversationPartPosition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steering_offset: Option<usize>,
    #[serde(skip)]
    pub event_count: usize,
    /// Byte length of `parts[*].text`, updated when that text is set, replaced, or removed.
    /// `the_text_budget_keeps_a_running_total`.
    #[serde(skip)]
    pub retained_text: usize,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    /// Where this turn sits in the conversation's history: how many turns
    /// came before it. A client lays out turns it has not read yet by it.
    pub turn: u32,
    pub user_text: String,
    /// Sent again after a restart or a failure cut its first try short.
    /// `user_text` is still the person's own words: the notice the agent was
    /// given is never shown as theirs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retried: Option<bool>,
    /// The turn this one carries on, for a turn the gateway sent again
    /// (`retried`). A person's view folds a chain of these into one message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// How many tries came before this one in its chain, from its own
    /// identity, for a turn the gateway sent again: a view listing only part
    /// of a chain still counts its tries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_attempt: Option<u32>,
    /// This turn ended, and the gateway will send it again: its history still
    /// owes the work and its chain has a successor left. Absent once it was
    /// carried on, moved past, declined, or when the chain is spent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_owed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_sent: Option<bool>,
    /// When the gateway's next failure retry for this conversation is due, in
    /// Unix milliseconds. Set by the gateway when it publishes the view, on
    /// the message whose retry is owed; absent on the projection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    pub attachments: Vec<ConversationAttachment>,
    pub files: Vec<ConversationLinkedFile>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub uploads: Vec<ConversationUploadedFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactAsk>,
    /// The app that wrote this turn on the person's behalf; absent when the
    /// person wrote it.
    #[serde(rename = "mcpApp", skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    /// The source turn whose agent wrote this input; absent for a person or app.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steering_target: Option<String>,
    pub status: ConversationMessageStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// A provider usage limit on this failed turn: which harness, how it can
    /// end, and the reset instant when the harness named a trustworthy one.
    /// The projection publishes those facts from the saved error. Whether a
    /// continuation is scheduled is added when the gateway publishes the view.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<ConversationUsageLimit>,
    /// A cost limit that had no room for this failed turn's next model
    /// request: the egress refused it and the leader recorded the refusal on
    /// the turn. When present it is the turn's failure, whatever the agent
    /// itself reported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<ConversationBudgetExhausted>,
    /// Who the turn ran for and who pays, as its record fixed them at
    /// admission. Present on a turn of a group-owned conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_facts: Option<ConversationTurnFacts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::plan::ConversationAgentPlan>,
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

/// A place in a turn: the part, counted from the turn's first, and the byte
/// within that part's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPartPosition {
    pub part: usize,
    pub byte: usize,
}

/// A place in a conversation's history: the start of a turn, before the
/// person's message, when `at` is absent; otherwise a place among its parts,
/// after the person's message.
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

/// What came before a point in a conversation, as `sessions.getEarlier`
/// answers. `messages` end where the point is, oldest first; the first one
/// starts partway through its turn when it carries `starts_at`. `tools` are
/// the calls those messages made. `handoffs` holds the fork the conversation
/// began as, with its copied turns, once the page reaches the start. `more`
/// says whether anything is before the first message's start. `truncated`
/// says the page left out something no read gives back, as a view's does.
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

/// Which harness reported a usage limit, sent as its agent name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationUsageLimitProvider(pub nessa_types::agents::AgentId);

impl Serialize for ConversationUsageLimitProvider {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.name())
    }
}

/// How a published usage limit can end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationUsageLimitRecovery {
    /// `resets_at_ms` is an absolute Unix instant in milliseconds.
    TimedReset,
    /// The account needs a person. No reset is published.
    UserAction,
    /// A usage limit with no trustworthy reset instant.
    Unknown,
}

/// The usage-limit facts a transcript card reads. `auto_resuming` is absent
/// on the projection and set only when a schedule has been accepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUsageLimit {
    pub provider: ConversationUsageLimitProvider,
    pub recovery: ConversationUsageLimitRecovery,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resets_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_resuming: Option<bool>,
    /// The plan of the account that hit the limit, when the agent reports one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_name: Option<String>,
    /// Where the person can upgrade that plan: only an `https` URL.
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
    /// As [`ConversationMessage::app`].
    #[serde(rename = "mcpApp", skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    /// The source turn whose agent wrote this waiting input.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub mode: ConversationPendingMode,
}
/// The MCP App that wrote a turn on the person's behalf: the tool call whose
/// UI it is, and the server and tool that call was to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessageApp {
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub tool_id: String,
    pub server: String,
    pub tool: String,
}
/// Verified origin of an agent-authored message or note. It carries no
/// permission to act as the source turn's human initiator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAgentSource {
    #[serde(rename = "sessionId")]
    pub conversation_id: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
}
/// One image a turn referred to. The view never carries its bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAttachment {
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
}
/// One file a turn pointed the agent at. The view carries the path, because
/// the path is the whole of what the turn carried; nothing was ever read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLinkedFile {
    pub path: String,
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
/// One review waiting on a person, as a view lists it: its key and who asked,
/// with the start of the tool's name to say what it is while the rest is
/// read. Its encoding never exceeds `MAX_REVIEW_ENTRY_BYTES`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationReviewEntry {
    /// The review's own key, 32 lowercase hex digits: new for every review
    /// opened, so a review whose identities are reused is a new entry.
    #[serde(rename = "reviewId")]
    pub review: String,
    pub origin: ConversationReviewKind,
    /// The start of the reviewed tool's name, clipped so its encoding takes
    /// at most `MAX_REVIEW_ENTRY_TOOL_NAME_BYTES`.
    pub tool_name: String,
}
/// Who asked for a review an entry lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConversationReviewKind {
    Harness,
    #[serde(rename = "mcpApp")]
    App,
}
/// A pending review with all it shows: what `reviews.read`
/// reads for one entry of the view.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPermission {
    /// The key the view lists it under: an answer names it, so a review
    /// whose identities are reused is never answered by mistake.
    #[serde(rename = "reviewId")]
    pub review: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub permission_id: String,
    pub tool_id: String,
    pub title: String,
    pub tool_name: String,
    /// The reviewed input, exactly as the agent gave it.
    pub arguments_json: String,
    pub options: Vec<ConversationPermissionOption>,
    /// Who asked for the review: the agent, or an MCP App.
    pub origin: ConversationPermissionOrigin,
    /// What the review asks the person to allow. The agent's reviews ask a
    /// tool; an app's say what the gateway's `ReviewAsk` opened them for.
    pub ask: ConversationPermissionAsk,
    /// Present when this review answers itself if nobody does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<ConversationPermissionDeadline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<ConversationBrowserAsk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publish: Option<ConversationPublishAsk>,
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
/// What happens if nobody answers a review, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPermissionDeadline {
    pub wait_ms: u64,
    /// Unix milliseconds when the deadline decides. A reloaded client counts
    /// down from this, not from `wait_ms` measured again at reload.
    pub due_at_ms: u64,
    pub effect: ConversationPermissionOptionEffect,
    /// Past-tense reason recorded if the deadline wins. The pending card does
    /// not show this sentence.
    pub reason: String,
    /// The only refusal offered stops the agent's turn.
    pub stops_turn: bool,
}
/// What a review asks the person to allow: running a tool, or an MCP App
/// sending one message in the conversation as them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPermissionAsk {
    Tool,
    Message,
}
/// Who asked for a review. For [`ConversationPermissionOrigin::Harness`],
/// the review's execution and tool are the agent's call being reviewed; for
/// [`ConversationPermissionOrigin::App`], they are the app — the tool call
/// whose UI it is — and `server` and `tool` the tool it asked to call, `tool`
/// being the review's `tool_name` (`review_of` in `app_reviews` builds both
/// from one name; `nessa-conversation/tests/conversation/app_reviews.rs` asserts they agree).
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
    /// What choosing it decides, as the domain classified the offer: a surface
    /// picks an option by this, never by its label or identifier.
    pub effect: ConversationPermissionOptionEffect,
    pub remembers: bool,
}
/// Whether an option allows or denies the reviewed request. Only an option
/// deciding that one request is published: the projection offers no review
/// with another (`nessa-projection`, "a review reaching beyond its request").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationPermissionOptionEffect {
    Allow,
    Deny,
}
/// One question waiting on a person, as a view lists it: its key, and the
/// start of the agent's message to say what it is while the rest is read.
/// Its encoding never exceeds `MAX_QUESTION_ENTRY_BYTES`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationQuestionEntry {
    /// The question's own key, 32 lowercase hex digits: new for every
    /// question asked, so one whose identities are reused is a new entry.
    #[serde(rename = "questionSetId")]
    pub question: String,
    /// The start of the agent's message, clipped so its encoding takes at
    /// most `MAX_QUESTION_ENTRY_MESSAGE_BYTES`.
    pub message: String,
}
/// One question an agent is waiting on an answer to, with all it asks.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationQuestion {
    /// The key the view lists it under: an answer names it.
    #[serde(rename = "questionSetId")]
    pub question: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub question_id: String,
    /// The agent's own framing of why it is asking.
    pub message: String,
    pub questions: Vec<ConversationAsked>,
}
/// One thing asked, and what may be answered.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAsked {
    pub key: String,
    pub prompt: String,
    pub header: Option<String>,
    /// Whether several options may be chosen rather than one.
    pub multi_select: bool,
    /// Whether an answer in the answerer's own words is accepted.
    pub free_text: bool,
    /// Whether an answer must include this question; declining the whole ask
    /// is still possible.
    pub required: bool,
    pub options: Vec<ConversationAnswerOption>,
}
/// One offered answer: what is recorded, and what is read.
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
    /// Gateway-owned task associated with this original native call. Its status outlives the provider turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_task_id: Option<String>,
    pub input: String,
    pub details: String,
    #[serde(rename = "turnId")]
    pub execution_id: String,
    pub tool_id: String,
    pub title: String,
    /// What the call does, as the provider categorised it. Empty until it says.
    pub kind: String,
    pub status: String,
    /// The MCP server and tool the call went to, once the harness named them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcp: Option<ConversationMcpTool>,
    /// The call's structured result as JSON text, when it was reported and fits
    /// in [`MAX_STRUCTURED_CONTENT_BYTES`]; its text stays in `details`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<String>,
    /// The hooks choice of the process start this call ran under, read from
    /// the call's saved events. Absent when that start recorded none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_hooks: Option<NativeHooksChoice>,
    /// When the session first heard of the call, in Unix milliseconds.
    /// Absent for a call saved before the time was recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    /// When the session heard the call finished or failed, in Unix
    /// milliseconds. Absent while it runs, and for a call saved before the
    /// time was recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    /// The files the call changed, as the agent reported them, in its order:
    /// at most [`MAX_TOOL_CHANGES`]. The same changes are written into
    /// `details` as text; these are for a reader that draws them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ConversationToolChange>,
    /// The call changed files `changes` does not list: more than
    /// [`MAX_TOOL_CHANGES`], one whose path is past
    /// [`MAX_TOOL_CHANGE_PATH_BYTES`], or the list was given up for room. A reader
    /// totalling the changes knows the total is not the call's.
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
/// The most file changes one tool call lists. The schema states it again;
/// `nessa-conversation/tests/conversation/agreement.rs` holds the two together.
pub const MAX_TOOL_CHANGES: usize = 16;
/// The most bytes of one side of a file change a view carries, before or
/// after. Past it the side is cut at a character boundary and the change says
/// so (`cut`). The schema states it again; the agreement test holds the two
/// together.
pub const MAX_TOOL_CHANGE_SIDE_BYTES: usize = 7000;
/// The most bytes of a changed file's path a view carries; a change to a file
/// with a longer path is left out of the list, and the list says it is cut.
/// Stated again by the schema, held to it by the agreement test.
pub const MAX_TOOL_CHANGE_PATH_BYTES: usize = 4096;
/// One file a tool call changed: its path, and its text before and after.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationToolChange {
    /// The file's path as the agent named it, unresolved, at most
    /// [`MAX_TOOL_CHANGE_PATH_BYTES`].
    pub path: String,
    /// The text before the change. Absent when the agent did not say — a
    /// file it created reads that way — which differs from an empty file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The text after the change, which may be empty.
    pub after: String,
    /// A side was longer than [`MAX_TOOL_CHANGE_SIDE_BYTES`] and is cut.
    pub cut: bool,
}
/// The most bytes of a tool's structured result a view carries. The schema
/// states it again; `nessa-conversation/tests/conversation/agreement.rs` holds the two together.
pub const MAX_STRUCTURED_CONTENT_BYTES: usize = 16384;
/// An MCP tool's identity, copied from the SDK's validated `McpTool`, and the
/// UI resource the tool declared, as its server last listed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationMcpTool {
    pub server: String,
    pub tool: String,
    /// The tool's `ui://` resource, filled when the view is read
    /// (`nessa_projection::McpToolUis`); absent when the tool has none or
    /// it is not known.
    #[serde(rename = "resourceUri", skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    /// The call's arguments, one JSON object encoded, as the gateway's MCP
    /// connection saw them. At most
    /// `MAX_MCP_ARGUMENTS_BYTES` (the SDK's bound on an MCP call's arguments),
    /// the bound the schema publishes. Absent when the call did not go
    /// through that connection, the harness named no call id it could match,
    /// or the arguments did not fit — never cut.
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
    /// The opened agent advertised image input and this gateway can supply the bytes.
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

/// User-visible support facts for provider transport and Nessa policy integration.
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
    /// What an agent supports before its connection has said: the SDK's
    /// capabilities before negotiation (`OperationCapabilities::default()`),
    /// as a view shows them. `nessa-projection` checks the two agree.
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

/// The conversations one list names, and whether they are all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationList {
    /// Most recently updated first, at most
    /// [`MAX_LISTED_CONVERSATIONS`](super::MAX_LISTED_CONVERSATIONS).
    pub conversations: Vec<ConversationListEntry>,
    /// Whether these are every conversation the caller has under the list's
    /// filter: `false` when the bound left some out, or when a stored record
    /// or summary of the caller's own could not be read back, which lasts
    /// until an operator repairs it. Nobody else's conversations are read to
    /// answer it, so nobody else's damage makes it `false`. A conversation
    /// missing from a complete list is not there under that filter: deleted,
    /// under the other filter, or one the gateway has no summary for (nothing
    /// was said in it, or its summary was never written).
    pub complete: bool,
}
/// One page of an observation pass, and whether the pass is finished.
///
/// [`ConversationList`] stays the newest-first bound. This is the creation-order
/// page a caller walks when that list is not the whole catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationObservation {
    pub conversations: Vec<ConversationListEntry>,
    /// True only when this page finishes the pass.
    pub complete: bool,
    /// Where the next page resumes. Absent when the pass is finished, or when
    /// this page cannot resume.
    pub cursor: Option<ConversationObservationCursor>,
}
/// The cursor an observation pass echoes. Creation order, not newest-first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationObservationCursor {
    pub incarnation: String,
    pub boundary: u64,
    pub creation: u64,
    pub id: String,
    /// Whose catalogue the pass is in. `None` is the caller's own. With a
    /// boundary of 0 the pass has not begun that owner's catalogue.
    pub owner: Option<nessa_auth_core::OwnerRef>,
}
/// One conversation as a row in a list of them: what it is called, the last
/// thing said in it, and when. The product boundary maps it to the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationListEntry {
    pub conversation_id: String,
    pub title: Option<String>,
    pub preview: Option<String>,
    pub created_at_ms: u64,
    /// When something was last said in it; its creation time until then.
    pub updated_at_ms: u64,
    /// Open on this gateway with a turn under way.
    pub running: bool,
    /// Somebody archived it, and nothing has been said in it since.
    pub archived: bool,
    /// The stored channel it was created in; `None` is the default channel.
    pub channel_id: Option<String>,
    /// The question an agent in it asked its owner with `ask_owner`, while
    /// no person has written in it since.
    pub ask: Option<OwnerAsk>,
    /// The questions its live agent waits on the owner to answer, oldest
    /// first, as the conversation's view lists them. Empty while it is not
    /// open here, and for a reader who is not its owner.
    pub questions: Vec<ConversationQuestionEntry>,
    /// When the running turn started, on the gateway's clock. Present
    /// exactly while `running`, and read from the same scheduling edge.
    pub running_since_ms: Option<u64>,
    /// The running agent's own plan for its newest turn, as step counts.
    pub plan: Option<ListedPlan>,
}

/// How far an agent is through the plan it published for its newest turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedPlan {
    pub completed: u16,
    pub in_progress: u16,
    pub total: u16,
}

/// Most words an [`OwnerAsk`] question holds: it is read at a glance, in a
/// notice title and on a card.
pub const MAX_ASK_QUESTION_WORDS: usize = 20;
/// Most bytes of an [`OwnerAsk`] question. A notice title shows 120
/// characters; this keeps one whole.
pub const MAX_ASK_QUESTION_BYTES: usize = 160;
/// Most bytes of a choice's label.
pub const MAX_ASK_LABEL_BYTES: usize = 40;
/// Most bytes of a choice's consequence, and of the reason for the
/// recommendation.
pub const MAX_ASK_LINE_BYTES: usize = 200;
/// Fewest and most choices an ask offers.
pub const MIN_ASK_CHOICES: usize = 2;
pub const MAX_ASK_CHOICES: usize = 4;
/// Most pros, and most cons, a choice lists.
pub const MAX_ASK_DETAILS: usize = 2;
/// Most bytes of one pro or con.
pub const MAX_ASK_DETAIL_BYTES: usize = 120;
/// Most bytes of an ask's background, in Markdown.
pub const MAX_ASK_BACKGROUND_BYTES: usize = 3000;
pub const MAX_ASK_CHOICE_DETAIL_BYTES: usize = 2000;
/// Most steps an ask lists, and most bytes of one.
pub const MAX_ASK_STEPS: usize = 6;
pub const MAX_ASK_STEP_BYTES: usize = 120;
pub const MAX_ASK_ASSUMPTIONS: usize = 4;
/// Most bytes a whole ask takes as JSON, the bound the store holds its
/// `ask` columns to. Every part can be within its own bound and the whole,
/// escaped, still past this: such an ask is refused as too detailed.
pub const MAX_ASK_JSON_BYTES: usize = 8192;

/// A question an agent asked the person who owns its conversation, with
/// `ask_owner`: one short question, two to four choices that each say what
/// happens if chosen, and the one the agent recommends, with why.
///
/// It waits with the conversation until a person writes in it: that message
/// is the answer, whether it is a tapped choice or anything else they typed.
/// A later ask in the same conversation replaces it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAsk {
    /// New for every ask, 32 lowercase hex digits: a notice and a tab are
    /// for one ask, and a second ask in the same conversation is a new one.
    pub ask_id: String,
    pub question: String,
    pub choices: Vec<OwnerAskChoice>,
    /// Index into `choices` of the one the agent recommends.
    pub recommended: u8,
    /// Why the agent recommends it, in one line.
    pub reason: String,
    /// When it was asked, in Unix milliseconds.
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_pause_ended_at_ms: Option<u64>,
    /// Set when the ask is an agent's request to raise the chat's access
    /// (`request_access`): the gateway wrote the question and the choices,
    /// and a client draws it as the red access card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<RaisedAccess>,
    /// One line under the question with what the card is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Whether the recommended choice may be picked for the person when
    /// they do not answer in time. Absent is [`AutoPick::Never`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick: Option<AutoPick>,
    /// What the person needs to know to decide, in Markdown: what the agent
    /// found, the evidence, what it would and would not do. A client shows
    /// it folded under the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// What the agent did to get to the question, one line each, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<AskAssumption>,
    /// The person it is for: who started the turn that asked it. Kept for
    /// every ask, so it stays theirs when the conversation moves to a group.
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

/// Whether an ask may be answered with its recommended choice when nobody
/// answers in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoPick {
    /// It may, when the recommended choice is easy to undo.
    Allowed,
    /// It waits for the person.
    Never,
}

impl AutoPick {
    /// Its word on the wire.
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

/// How hard a choice is to take back once made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskUndo {
    Easy,
    Costly,
    No,
}

impl AskUndo {
    /// Its word on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Costly => "costly",
            Self::No => "no",
        }
    }
}

/// How much work a choice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskEffort {
    Small,
    Medium,
    Large,
}

impl AskEffort {
    /// Its word on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }
}

/// The access an agent asked its owner to raise a chat to: one of the
/// approval modes above Ask. Approving is the person's own access command;
/// the ask itself changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaisedAccess {
    Auto,
    Full,
}

impl RaisedAccess {
    /// The approval mode approving sets.
    pub fn mode(self) -> ConversationApprovalMode {
        match self {
            Self::Auto => ConversationApprovalMode::Auto,
            Self::Full => ConversationApprovalMode::Full,
        }
    }

    /// The access asked for, when `mode` is above Ask.
    pub fn of(mode: ConversationApprovalMode) -> Option<Self> {
        match mode {
            ConversationApprovalMode::Ask => None,
            ConversationApprovalMode::Auto => Some(Self::Auto),
            ConversationApprovalMode::Full => Some(Self::Full),
        }
    }

    /// Whether a chat at `mode` already holds this access or more.
    pub fn held_at(self, mode: ConversationApprovalMode) -> bool {
        let rank = |mode| match mode {
            ConversationApprovalMode::Ask => 0,
            ConversationApprovalMode::Auto => 1,
            ConversationApprovalMode::Full => 2,
        };
        rank(mode) >= rank(self.mode())
    }

    /// The question the card asks, in Nessa's words, never the agent's.
    pub fn question(self) -> &'static str {
        match self {
            Self::Auto => "Allow auto approval in this chat?",
            Self::Full => "Allow full access in this chat?",
        }
    }

    /// What approving allows, one plain line each, shown once it is approved.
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

    /// The ask a `request_access` call leaves for the owner: Nessa's
    /// question, Approve and Not now, and the agent's reason. Not now is the
    /// recommended choice, so anything that picks for the person picks the
    /// one that changes nothing.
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
                },
                OwnerAskChoice {
                    label: ACCESS_DECLINE.to_owned(),
                    consequence: "Keeps this chat's access as it is.".to_owned(),
                    undo: None,
                    effort: None,
                    pros: Vec::new(),
                    cons: Vec::new(),
                    detail: None,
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

/// The choice that raises the access on an access ask.
pub const ACCESS_APPROVE: &str = "Approve";
/// The choice that leaves it as it is.
pub const ACCESS_DECLINE: &str = "Not now";

/// One choice an [`OwnerAsk`] offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerAskChoice {
    pub label: String,
    /// What happens if the person picks it, in one line.
    pub consequence: String,
    /// How hard it is to take back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<AskUndo>,
    /// How much work it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<AskEffort>,
    /// At most [`MAX_ASK_DETAILS`] lines for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pros: Vec<String>,
    /// At most [`MAX_ASK_DETAILS`] lines against it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cons: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Why an ask was refused: every part has to fit on a card and in a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerAskRefusal {
    /// The question is empty, past [`MAX_ASK_QUESTION_WORDS`] words or
    /// [`MAX_ASK_QUESTION_BYTES`] bytes.
    QuestionTooLong,
    /// Fewer than [`MIN_ASK_CHOICES`] or more than [`MAX_ASK_CHOICES`]
    /// choices, or two with the same label.
    Choices,
    /// A label, consequence or reason is empty or past its bound.
    LineTooLong,
    /// `recommended` names no choice.
    Recommended,
    /// A part holds a line break or another control character: each is one
    /// line.
    NotOneLine,
    /// Its key is not 32 lowercase hex digits: a damaged row, never an
    /// agent's mistake.
    Key,
    /// It names an access to raise, but its question or choices are not the
    /// ones Nessa writes for it: a damaged row, never an agent's mistake.
    Access,
    Details,
    /// It allows an auto-pick, but the recommended choice is not marked easy
    /// to undo.
    AutoPick,
}

pub fn is_interaction_key(key: &str) -> bool {
    key.len() == 32
        && key
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl OwnerAskRefusal {
    /// The code the agent is answered with.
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
    /// Whether every part fits. Checked when it is asked and again when it
    /// is read back, so a damaged row is never shown.
    ///
    /// # Errors
    /// The first part that does not fit.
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
        if self.auto_pick == Some(AutoPick::Allowed) && !self.recommended_is_easy_to_undo() {
            return Err(OwnerAskRefusal::AutoPick);
        }
        if !is_interaction_key(&self.ask_id) {
            return Err(OwnerAskRefusal::Key);
        }
        // An access ask is Nessa's own words and choices: a row that says
        // otherwise was not written by `request_access`.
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

    fn recommended_is_easy_to_undo(&self) -> bool {
        self.choices
            .get(usize::from(self.recommended))
            .is_some_and(|choice| choice.undo == Some(AskUndo::Easy))
    }
}
/// Shortest wait before an ask's recommended choice is picked for its owner.
pub const MIN_AUTO_PICK_SECONDS: u32 = 60;
/// Longest wait: a day.
pub const MAX_AUTO_PICK_SECONDS: u32 = 24 * 60 * 60;
/// The wait until the owner sets one: five minutes.
pub const DEFAULT_AUTO_PICK_SECONDS: u32 = 5 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionSettings {
    pub auto_pick: bool,
    pub auto_pick_after_seconds: u32,
}

/// Most bytes of an answer a decision keeps: the person's message, cut on a
/// character boundary. The whole message is in the conversation.
pub const MAX_DECISION_ANSWER_BYTES: usize = 1024;
/// The most a decision's outcome takes as JSON, the bound the metadata store
/// holds its `owner_decisions.outcome` column to. An answer of
/// [`MAX_DECISION_ANSWER_BYTES`] can take six times that once escaped (a
/// control character is written `\u00XX`), and still fits.
pub const MAX_DECISION_OUTCOME_JSON_BYTES: usize = 8192;

pub const MAX_DECISIONS_LISTED: usize = 100;

/// One question an agent asked the owner, and what became of it: still
/// waiting, answered by the owner's next message, or replaced by a newer ask
/// before anyone answered. The history a conversation's decisions list
/// shows (`sessions.listDecisions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecision {
    pub ask: OwnerAsk,
    /// `None` while it waits.
    pub outcome: Option<OwnerDecisionOutcome>,
    /// While it waits: the owner paused its auto-pick.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_pick_paused: bool,
    /// While it waits: when auto-pick sends its recommended choice, in Unix
    /// milliseconds. `None` when it will not: the agent did not allow it,
    /// the owner turned auto-pick off, or paused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_show_anyway: bool,
}

/// How an ask stopped waiting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state",
    deny_unknown_fields
)]
pub enum OwnerDecisionOutcome {
    /// The owner wrote in the conversation: that message is the answer.
    Decided {
        /// The message, cut to [`MAX_DECISION_ANSWER_BYTES`].
        text: String,
        /// The choice it names, when it is one: its label, or its label then
        /// `". "` and a note.
        choice: Option<u8>,
        at_ms: u64,
        settled_by: DecisionActor,
    },
    Returned {
        reason: String,
        at_ms: u64,
        settled_by: DecisionActor,
    },
    /// A newer ask, `by`, took its place before anyone answered.
    Replaced { by: String, at_ms: u64 },
    /// The person it was for could no longer use the conversation, so the
    /// turn that asked it was stopped before they answered.
    Withdrawn { at_ms: u64 },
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

/// The surface a message sent for the owner by auto-pick is written from:
/// what tells it apart from one they typed or tapped, in the turn's origin
/// and in the decision it settles.
pub const AUTO_PICK_SURFACE: &str = "auto-pick";

pub const HELPER_SURFACE: &str = "decision-helper";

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
    /// The message auto-pick sends for the owner after `after_seconds` with no
    /// answer: the recommended choice's label, then a note the agent and the
    /// person read, so it is answered as that choice
    /// ([`OwnerDecisionOutcome::answered`]) and still says how it was made.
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

/// A wait in words: "5 minutes", "1 hour", "90 seconds".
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

/// Result of an exact pending-order request; a stale view is safe to refresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationReorderOutcome {
    Applied,
    Unchanged,
    QueueChanged,
    PriorityConflict,
}

/// One opening of a conversation's cloud machine: each step it took.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSetup {
    pub state: ConversationSetupState,
    /// The message whose send this opening served, when a send started it.
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// In the order they began; only the last can still be under way.
    pub steps: Vec<ConversationSetupStep>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationSetupState {
    Running,
    /// The agent started.
    Ready,
    /// The machine or the agent did not start.
    Failed,
}

/// One step of getting a cloud machine ready, on the gateway's clock.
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
    /// A new machine is being made.
    Creating,
    /// A resting machine is being started.
    Waking,
    /// This build of Nessa is being put on it.
    Installing,
    /// The gateway is reaching it.
    Connecting,
    /// The agent is being started there.
    Starting,
}

/// The conversation's latest lease as its records fold. A lease of a kind
/// this build cannot read is shown as [`ConversationLeaseState::Unreadable`]
/// with nothing else claimed about it, rather than failing the view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationLeaseView {
    pub state: ConversationLeaseState,
    /// Which issuance of this conversation's leases it is. Absent for an
    /// unreadable lease, which does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<ConversationLeaseEnvironment>,
    /// The environment's name when it is a machine of its own: its SSH
    /// destination, or a paired environment's `peer:<key>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationLeaseSandbox>,
    /// Why it is ending or ended: the first cause recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<ConversationLeaseCause>,
    /// What the environment reported releasing, once it has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<ConversationLeaseCleanup>,
    /// Why it was refused, when it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refusal: Option<ConversationLeaseRefusal>,
    /// Events that arrived after it ended and were dropped.
    pub dropped_events: u64,
    /// Command leases running under it now (row L14); absent when none is.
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
    /// A thread workspace in the user's Boat account.
    Boat,
    /// The gateway's own machine.
    Here,
    /// A machine reached over SSH, named by `host`.
    Ssh,
    /// A paired environment that dials in, named by `host`.
    Peer,
    OrgSandbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationLeaseSandbox {
    /// Whatever the agent's harness encloses by default; nothing more.
    HarnessDefault,
    /// Nothing encloses the work: it runs as the environment's account.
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

/// The record outlives the hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationArtifact {
    pub artifact_id: String,
    pub version: u32,
    pub source: ConversationArtifactSource,
    pub actor: ConversationArtifactActor,
    #[serde(rename = "recordedAtMs")]
    pub recorded_at: u64,
    /// The turn that was running when it was recorded, if one was.
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// The name it was published under, for people only.
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// SHA-256 of its bytes: `sha256:` and 64 lowercase hexadecimal digits.
    pub digest: String,
    /// What it was declared as.
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    /// Its length in bytes.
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

/// One note left in the conversation, as everyone who reads it sees it: who
/// left it, what it says, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationNote {
    pub message_id: String,
    pub text: String,
    pub accepted_at_ms: u64,
    pub delivery: ConversationNoteDelivery,
    pub delivery_state: ConversationNoteState,
    /// The turn that took it, when one did.
    #[serde(rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    /// Why it was retired, when it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationNoteRetiredReason>,
    /// The last turn accepted before it, which it is shown after.
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    pub author: ConversationNoteAuthor,
}
/// What a note was left for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteDelivery {
    RecordOnly,
    NextTurn,
}
/// Where a note stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteState {
    Recorded,
    Pending,
    Assigned,
    Retired,
}
/// Why a note was retired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteRetiredReason {
    Expired,
    PermissionLost,
    Withdrawn,
}
/// A point after which the conversation's agent ran in a native session that
/// had not seen the turns before it: a switch to another agent or model, or
/// the fork the conversation began as. The first turn after it was given
/// those turns as text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoff {
    pub handoff_id: String,
    pub kind: ConversationHandoffKind,
    pub at_ms: u64,
    /// The last turn the conversation held when it was recorded, which it is
    /// shown after; absent before any turn, as a fork always is.
    #[serde(rename = "afterTurnId", skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    /// A switch's agent and model before and after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ConversationHandoffAgent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<ConversationHandoffAgent>,
    /// A fork's copied turns, oldest first; empty for a switch.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<ConversationCarriedTurn>,
    /// Copied turns left out: by the copy's own bounds, or by this view's.
    #[serde(skip_serializing_if = "is_zero")]
    pub omitted_turns: u32,
}
fn is_zero(value: &u32) -> bool {
    *value == 0
}
/// Which handoff it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationHandoffKind {
    Switch,
    Restart,
    Fork,
}
/// An agent and model a switch left or went to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationHandoffAgent {
    /// The agent, when the history's provider is one Nessa has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
/// One turn a fork copied: what was said, and the agent's final reply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationCarriedTurn {
    /// Verified author of the copied input, when an agent wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}

/// Who left a note: under which authority, from which surface.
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
/// Under which authority a note was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationNoteAuthorKind {
    Owner,
    Grant,
    Agent,
}

/// Non-secret runtime facts selected by server composition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConversationRuntime {
    pub model: String,
    pub provider: String,
    pub workspace: String,
}

/// Ordered provider output and local notices at their retained execution-local offsets.
/// A tool call is one part, at its first update's offset; its state is its `tools` entry
/// (`tests/conversation/tool_parts.rs`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationPart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    pub offset: usize,
    pub kind: String,
    pub text: String,
    pub tool_id: String,
    /// Decimal identity of a local notice; empty otherwise.
    ///
    /// A review notice uses the declined-review id. A hook notice and a
    /// deadline notice use the permission id. Those identities are
    /// independent, so one decimal may name each of them.
    /// [`notice_kind`](Self::notice_kind) says which decision it is.
    pub notice_id: String,
    /// `review`, `hook`, or `deadline` on a local notice; empty on every other part.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notice_kind: String,
}

/// Original stored-file input; no execution-specific placement path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationUploadedFile {
    pub digest: String,
    #[serde(rename = "mediaType")]
    pub mime_type: String,
    pub size: u64,
    pub name: String,
}
