#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalMode, ApprovalModeChoice, ArtifactCommentId, ArtifactId, ArtifactVersion, BudgetPeriod,
    CloudPageId, ConversationAgentExit, ConversationArtifact, ConversationPlanProgress,
    ConversationQuestionEntry, ConversationSummary, ConversationViewCursor, FollowId, FollowPlace,
    IssueSource, IssueSourceView, NativeHooksChoice, OwnerAsk, PageAccess, PageKind, RecordScope,
    WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageStatus {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "injected")]
    Injected,
    #[serde(rename = "unresolved")]
    Unresolved,
}
impl ConversationMessageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Injected => "injected",
            Self::Unresolved => "unresolved",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPendingMode {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "steering")]
    Steering,
}
impl ConversationPendingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Steering => "steering",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationDisposition {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "injected")]
    Injected,
    #[serde(rename = "settled")]
    Settled,
}
impl ConversationDisposition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Injected => "injected",
            Self::Settled => "settled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationLifecyclePhase {
    #[serde(rename = "absent")]
    Absent,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "attached")]
    Attached,
    #[serde(rename = "failed")]
    Failed,
}
impl ConversationLifecyclePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Starting => "starting",
            Self::Attached => "attached",
            Self::Failed => "failed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationStartupFailureCode {
    #[serde(rename = "audit")]
    Audit,
    #[serde(rename = "provider")]
    Provider,
    #[serde(rename = "storage")]
    Storage,
    #[serde(rename = "cleanup")]
    Cleanup,
    #[serde(rename = "agent_unavailable")]
    AgentUnavailable,
    #[serde(rename = "context_not_restored")]
    ContextNotRestored,
    #[serde(rename = "agent_exited")]
    AgentExited,
}
impl ConversationStartupFailureCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Audit => "audit",
            Self::Provider => "provider",
            Self::Storage => "storage",
            Self::Cleanup => "cleanup",
            Self::AgentUnavailable => "agent_unavailable",
            Self::ContextNotRestored => "context_not_restored",
            Self::AgentExited => "agent_exited",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStartupFailure {
    pub code: ConversationStartupFailureCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<ConversationAgentExit>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAttachmentEvidenceFailure {
    pub code: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLifecycle {
    pub phase: ConversationLifecyclePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<ConversationStartupFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_failure: Option<ConversationAttachmentEvidenceFailure>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionDenialSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_offered_permission_reviews")]
    SupportedForOfferedPermissionReviews,
}
impl PermissionDenialSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForOfferedPermissionReviews => {
                "supported_for_offered_permission_reviews"
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum NativeHookSuppressionSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_user_configured_hooks")]
    SupportedForUserConfiguredHooks,
}
impl NativeHookSuppressionSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForUserConfiguredHooks => "supported_for_user_configured_hooks",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CompactionReportingSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_with_invocation_correlation")]
    SupportedWithInvocationCorrelation,
}
impl CompactionReportingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedWithInvocationCorrelation => "supported_with_invocation_correlation",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelSwitchReportingSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_after_validated_switch")]
    SupportedAfterValidatedSwitch,
}
impl ModelSwitchReportingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedAfterValidatedSwitch => "supported_after_validated_switch",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionDeferralSupport {
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_nonterminal_outcome")]
    SupportedWithNonterminalOutcome,
}
impl PermissionDeferralSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::Unsupported => "unsupported",
            Self::SupportedWithNonterminalOutcome => "supported_with_nonterminal_outcome",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ElicitationForwardingSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_correlated_round_trip")]
    SupportedWithCorrelatedRoundTrip,
}
impl ElicitationForwardingSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedWithCorrelatedRoundTrip => "supported_with_correlated_round_trip",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PreToolPolicySupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported_not_implemented")]
    UnsupportedNotImplemented,
    #[serde(rename = "supported_at_permission_gate")]
    SupportedAtPermissionGate,
}
impl PreToolPolicySupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::UnsupportedNotImplemented => "unsupported_not_implemented",
            Self::SupportedAtPermissionGate => "supported_at_permission_gate",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PolicyEndTurnSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_current_invocation")]
    SupportedForCurrentInvocation,
}
impl PolicyEndTurnSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForCurrentInvocation => "supported_for_current_invocation",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PolicyCloseSessionSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_session")]
    SupportedForSession,
}
impl PolicyCloseSessionSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedForSession => "supported_for_session",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum IncomingElicitationSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_with_correlated_round_trip")]
    SupportedWithCorrelatedRoundTrip,
}
impl IncomingElicitationSupport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
            Self::SupportedWithCorrelatedRoundTrip => "supported_with_correlated_round_trip",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
    pub policy_close_session: PolicyCloseSessionSupport,
    pub incoming_elicitation: IncomingElicitationSupport,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCapabilities {
    pub queue: bool,
    pub steer: bool,
    pub resume: bool,
    pub permissions: bool,
    pub image_input: bool,
    pub agent_features: ConversationAgentFeatures,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAttachment {
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadedFileAttachment {
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedFile {
    pub path: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentBeginParams {
    pub conversation_id: String,
    pub request_id: String,
    pub digest: String,
    pub mime_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationArtifactReference {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_id: Option<ArtifactCommentId>,
}
pub type ChangesVersion = String;
pub type ChangesPath = String;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ChangedStatus {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "modified")]
    Modified,
    #[serde(rename = "deleted")]
    Deleted,
    #[serde(rename = "renamed")]
    Renamed,
    #[serde(rename = "submodule")]
    Submodule,
}
impl ChangedStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Renamed => "renamed",
            Self::Submodule => "submodule",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ChangesErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "conversation_not_found")]
    ConversationNotFound,
    #[serde(rename = "changes_unavailable")]
    ChangesUnavailable,
    #[serde(rename = "changes_git_unavailable")]
    ChangesGitUnavailable,
    #[serde(rename = "changes_git_failed")]
    ChangesGitFailed,
    #[serde(rename = "guide_stale")]
    GuideStale,
    #[serde(rename = "guide_unknown_path")]
    GuideUnknownPath,
    #[serde(rename = "guide_incomplete")]
    GuideIncomplete,
    #[serde(rename = "guide_parts_out_of_range")]
    GuidePartsOutOfRange,
    #[serde(rename = "guide_bad_range")]
    GuideBadRange,
    #[serde(rename = "guide_bad_sequence")]
    GuideBadSequence,
    #[serde(rename = "guide_too_large")]
    GuideTooLarge,
}
impl ChangesErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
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
impl nessa_product_values::ErrorCode for ChangesErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesErrorDetails {
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<ChangesReadPage>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadPage {
    pub version: ChangesVersion,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesRepository {
    pub name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub branch: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub base_ref: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub base_commit: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangedFile {
    pub path: ChangesPath,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_path: Option<String>,
    pub status: ChangedStatus,
    pub additions: u64,
    pub deletions: u64,
    pub binary: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub new_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub large_stamp: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesTotals {
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesReadResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<ChangesRepository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<ChangedFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totals: Option<ChangesTotals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesFileParams {
    pub conversation_id: String,
    pub version: ChangesVersion,
    pub path: ChangesPath,
    pub side: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub old_blob: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub new_blob: Option<String>,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesFileResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileLines {
    pub start: u64,
    pub end: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileRef {
    pub path: ChangesPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<FileLines>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SequenceActor {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SequenceStep {
    pub from: String,
    pub to: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sequence {
    pub actors: Vec<SequenceActor>,
    pub steps: Vec<SequenceStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeFlow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Sequence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Sequence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unchanged: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeOverview {
    pub title: String,
    pub summary: String,
    pub points: Vec<String>,
    pub flow: ChangeFlow,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GuidePart {
    pub title: String,
    pub body: String,
    pub files: Vec<FileRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmallerGroup {
    pub label: String,
    pub files: Vec<FileRef>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmallerRest {
    pub label: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeSmaller {
    pub summary: String,
    pub groups: Vec<ChangeSmallerGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<ChangeSmallerRest>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeGuide {
    pub overview: ChangeOverview,
    pub parts: Vec<GuidePart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smaller: Option<ChangeSmaller>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideReadParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideReadResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<ChangeGuide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideSetParams {
    pub conversation_id: String,
    pub version: ChangesVersion,
    pub guide: ChangeGuide,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGuideSetResult {
    pub root: String,
    pub version: ChangesVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentBeginResult {
    pub request_id: String,
    pub state: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ticket: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at_ms: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub mime_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentWriteParams {
    pub ticket: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentWriteResult {
    pub received: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub mime_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUsageLimit {
    pub provider: String,
    pub recovery: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_resuming: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgrade_url: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessage {
    pub execution_id: String,
    pub turn: u64,
    pub user_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retried: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_attempt: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_owed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_sent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at_ms: Option<u64>,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub status: ConversationMessageStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authentication_required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_work_failed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<ConversationUsageLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<ConversationBudgetExhausted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_facts: Option<ConversationTurnFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_target: Option<String>,
    pub parts: Vec<ConversationPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<ConversationPartPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationAgentPlan>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPending {
    pub execution_id: String,
    pub text: String,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<ConversationMessageApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub mode: ConversationPendingMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentSource {
    pub conversation_id: String,
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageApp {
    pub execution_id: String,
    pub tool_id: String,
    pub server: String,
    pub tool: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionOption {
    pub id: String,
    pub label: String,
    pub effect: ConversationPermissionOptionEffect,
    pub remembers: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionOptionEffect {
    #[serde(rename = "allow")]
    Allow,
    #[serde(rename = "deny")]
    Deny,
}
impl ConversationPermissionOptionEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionDeadline {
    pub wait_ms: u64,
    pub due_at_ms: u64,
    pub effect: ConversationPermissionOptionEffect,
    pub reason: String,
    pub stops_turn: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPublishAsk {
    pub artifact_id: ArtifactId,
    pub version: ArtifactVersion,
    pub title: String,
    pub kind: PageKind,
    pub access: PageAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub together: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_id: Option<CloudPageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub taken_down: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermission {
    pub review: String,
    pub execution_id: String,
    pub permission_id: String,
    pub tool_id: String,
    pub title: String,
    pub options: Vec<ConversationPermissionOption>,
    pub tool_name: String,
    pub origin: ConversationPermissionOrigin,
    pub ask: ConversationPermissionAsk,
    pub arguments_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<ConversationPermissionDeadline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<ConversationBrowserAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<ConversationPublishAsk>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReviewEntry {
    pub review: String,
    pub origin: String,
    pub tool_name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationTool {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_task_id: Option<String>,
    pub execution_id: String,
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub details: String,
    pub input: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<ConversationMcpTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_hooks: Option<NativeHooksChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<ConversationToolChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<ConversationToolStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_cut: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationToolStep {
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationToolChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub after: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMcpTool {
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetup {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub steps: Vec<ConversationSetupStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetupStep {
    pub step: String,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationView {
    pub conversation_id: String,
    pub revision: String,
    pub server_now_ms: u64,
    pub messages: Vec<ConversationMessage>,
    pub pending: Vec<ConversationPending>,
    pub permissions: Vec<ConversationReviewEntry>,
    pub tools: Vec<ConversationTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationAgentPlan>,
    pub capabilities: ConversationCapabilities,
    pub lifecycle: ConversationLifecycle,
    pub truncated: bool,
    pub earlier: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_view_error: Option<String>,
    pub queue_complete: bool,
    pub transcript_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<ConversationRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Vec<ConversationSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<ConversationLease>,
    pub artifacts: Vec<ConversationArtifact>,
    pub artifacts_total: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts_unread: Option<bool>,
    pub notes: Vec<ConversationNote>,
    pub handoffs: Vec<ConversationHandoff>,
    pub unreadable: Vec<ConversationUnreadable>,
    pub unreadable_truncated: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    pub questions: Vec<ConversationQuestionEntry>,
    pub approval_mode: ApprovalMode,
    pub approval_modes: Vec<ApprovalModeChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode_change: Option<ApprovalModeChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_change: Option<ModelChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit_auto_continue: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_change_effect: Option<ModelChangeEffect>,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<ConversationSandbox>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCreateParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCreateResult {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWhoamiParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionIdentity {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub root_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub approval_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_execution_id: Option<String>,
    pub subagents: Vec<SessionChild>,
    pub truncated: bool,
    pub ownership_known: bool,
    pub guidance: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionChild {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub open: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadTranscriptParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_tools: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSearchTranscriptParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    pub query: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadAttachmentParams {
    pub conversation_id: String,
    pub attachment_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachment {
    pub attachment_id: String,
    pub mime_type: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptTool {
    pub tool_id: String,
    pub title: String,
    pub status: String,
    pub input: String,
    pub details: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptTurn {
    pub turn: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    pub said: String,
    pub reply: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<TranscriptTool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<TranscriptAttachment>>,
    pub clipped: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptPage {
    pub conversation_id: String,
    pub root_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_conversation_id: Option<String>,
    pub omitted_turns: u64,
    pub turns: Vec<TranscriptTurn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachmentRange {
    pub attachment_id: String,
    pub mime_type: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPeekResult {
    pub conversation_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub execution_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPartPosition {
    pub part: u64,
    pub byte: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPoint {
    pub execution_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<ConversationPartPosition>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadEarlierParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<ConversationPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_turn: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_turn: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEarlier {
    pub conversation_id: String,
    pub messages: Vec<ConversationMessage>,
    pub tools: Vec<ConversationTool>,
    pub handoffs: Vec<ConversationHandoff>,
    pub more: bool,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReadParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecision {
    pub ask: OwnerAsk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OwnerDecisionOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pick_due_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_show_anyway: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum OwnerDecisionState {
    #[serde(rename = "decided")]
    Decided,
    #[serde(rename = "returned")]
    Returned,
    #[serde(rename = "replaced")]
    Replaced,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
impl OwnerDecisionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decided => "decided",
            Self::Returned => "returned",
            Self::Replaced => "replaced",
            Self::Withdrawn => "withdrawn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerDecisionOutcome {
    pub state: OwnerDecisionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<String>,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionExplainParams {
    pub ask_id: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionExplainResult {
    pub ask_id: String,
    pub reason: String,
    pub explained_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionChangeNote {
    pub text: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogRow {
    pub ask_id: String,
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub ask: OwnerAsk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<OwnerDecisionOutcome>,
    pub against_recommendation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_reason: Option<String>,
    pub changes: Vec<DecisionChangeNote>,
    pub asked_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogResult {
    pub rows: Vec<DecisionLogRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewTotals {
    pub decided: u64,
    pub by_you: u64,
    pub by_helper: u64,
    pub against: u64,
    pub sent_back: u64,
    pub guessed: u64,
    pub predicted: u64,
    pub rules: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionDayBucket {
    pub day_ms: u64,
    pub by_you: u64,
    pub by_helper: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionProjectSummary {
    pub project_id: String,
    pub name: String,
    pub totals: DecisionOverviewTotals,
    pub vision: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DecisionRecentActor {
    #[serde(rename = "you")]
    You,
    #[serde(rename = "helper")]
    Helper,
    #[serde(rename = "sent-back")]
    SentBack,
}
impl DecisionRecentActor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Helper => "helper",
            Self::SentBack => "sent-back",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionRecentRow {
    pub ask_id: String,
    pub question: String,
    pub answer: String,
    pub by: DecisionRecentActor,
    pub against: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taught: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    pub can_show_anyway: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionOverviewResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub days: Vec<DecisionDayBucket>,
    pub totals: DecisionOverviewTotals,
    pub projects: Vec<DecisionProjectSummary>,
    pub recent: Vec<DecisionRecentRow>,
    pub proposals: Vec<ProjectRuleProposal>,
    pub guesses: Vec<DecisionAgentGuess>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_question: Option<DecisionRuleQuestion>,
    pub helper: DecisionHelperSettingsState,
    pub notes: Vec<DecisionHelperNote>,
    pub truncated: bool,
    pub notes_truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleSource {
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumption: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleHistoryEntry {
    pub rev: u64,
    pub action: String,
    pub actor: String,
    pub at_ms: u64,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleRecord {
    pub id: String,
    pub project_id: String,
    pub text: String,
    pub state: String,
    pub rev: u64,
    pub source: ProjectRuleSource,
    pub updated_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<ProjectRuleHistoryEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleProposal {
    pub id: String,
    pub project_id: String,
    pub text: String,
    pub proposer: String,
    pub source: ProjectRuleSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub base_rev: u64,
    pub stale: bool,
    pub created_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRulesParams {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_history: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_inactive: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRulesResult {
    pub project_id: String,
    pub rules: Vec<ProjectRuleRecord>,
    pub proposals: Vec<ProjectRuleProposal>,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RuleChangeAction {
    #[serde(rename = "propose")]
    Propose,
    #[serde(rename = "confirm")]
    Confirm,
    #[serde(rename = "reject")]
    Reject,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "retire")]
    Retire,
    #[serde(rename = "decline")]
    Decline,
    #[serde(rename = "ask_question")]
    AskQuestion,
}
impl RuleChangeAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Propose => "propose",
            Self::Confirm => "confirm",
            Self::Reject => "reject",
            Self::Edit => "edit",
            Self::Retire => "retire",
            Self::Decline => "decline",
            Self::AskQuestion => "ask_question",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChangeParams {
    pub project_id: String,
    pub action: RuleChangeAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_rev: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ProjectRuleSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChangeResult {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<ProjectRuleRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<ProjectRuleProposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask_id: Option<String>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperFlags {
    pub screen: bool,
    pub send_back: bool,
    pub easy_choices: String,
    pub easy_after_seconds: u64,
    pub ask_why: bool,
    pub rule_questions: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperSettingsState {
    pub defaults: DecisionHelperFlags,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<DecisionHelperFlags>,
    pub rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperChange {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easy_choices: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easy_after_seconds: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionSetHelperParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub change: DecisionHelperChange,
    pub base_rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperSettingsParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionSetHelperResult {
    pub helper: DecisionHelperSettingsState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperNote {
    pub id: String,
    pub text: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_rev: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperReturn {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
    pub why: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperAnswered {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
    pub choice: String,
    pub reason: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperQueueParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperQueueResult {
    pub screening: u64,
    pub returned: Vec<DecisionHelperReturn>,
    pub answered: Vec<DecisionHelperAnswered>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionShowAnywayParams {
    pub conversation_id: String,
    pub ask_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionShowAnywayResult {
    pub ask: OwnerAsk,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionForgetNoteParams {
    pub note_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionForgetNoteResult {
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionAgentGuess {
    pub text: String,
    pub count: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionRuleQuestion {
    pub conversation_id: String,
    pub ask_id: String,
    pub question: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChanged {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub rev: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListResult {
    pub conversations: Vec<ConversationSummary>,
    pub complete: bool,
    pub server_now_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_conversation_ids: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveCursor {
    pub incarnation: String,
    pub boundary: String,
    pub creation: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationObserveCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationObserveResult {
    pub conversations: Vec<ConversationSummary>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<ConversationObserveCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSendParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub text: String,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<bool>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub expected_ask_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub returns_ask: Option<bool>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub follow_up_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_selection: Option<ConversationExpectedSelection>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRemoveParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStopParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandOperation {
    #[serde(rename = "create")]
    Create,
    #[serde(rename = "submit")]
    Submit,
    #[serde(rename = "steer")]
    Steer,
    #[serde(rename = "stop")]
    Stop,
}
impl ConversationCommandOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Submit => "submit",
            Self::Steer => "steer",
            Self::Stop => "stop",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandStage {
    #[serde(rename = "accepted")]
    Accepted,
    #[serde(rename = "attempted")]
    Attempted,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "settled")]
    Settled,
}
impl ConversationCommandStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Attempted => "attempted",
            Self::Ready => "ready",
            Self::Settled => "settled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationCommandOutcome {
    #[serde(rename = "dispatched")]
    Dispatched,
    #[serde(rename = "withdrawn")]
    Withdrawn,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "already_final")]
    AlreadyFinal,
    #[serde(rename = "no_effect")]
    NoEffect,
    #[serde(rename = "refused_after_save")]
    RefusedAfterSave,
    #[serde(rename = "unavailable_after_save")]
    UnavailableAfterSave,
}
impl ConversationCommandOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dispatched => "dispatched",
            Self::Withdrawn => "withdrawn",
            Self::Cancelled => "cancelled",
            Self::AlreadyFinal => "already_final",
            Self::NoEffect => "no_effect",
            Self::RefusedAfterSave => "refused_after_save",
            Self::UnavailableAfterSave => "unavailable_after_save",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCommandReceipt {
    pub request_id: String,
    pub stage: ConversationCommandStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ConversationCommandOutcome>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceiptParams {
    pub conversation_id: String,
    pub request_id: String,
    pub operation: ConversationCommandOperation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub expected_ask_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub returns_ask: Option<bool>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub follow_up_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<ImageAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<LinkedFile>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<ConversationArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceiptResult {
    pub found: bool,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<ConversationCommandStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<ConversationCommandOutcome>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSelectionErrorDetails {
    pub selection_outcome: ConversationSelectionOutcome,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationSelectionOutcome {
    #[serde(rename = "notApplied")]
    NotApplied,
}
impl ConversationSelectionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotApplied => "notApplied",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionSelectionState {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "consumed")]
    Consumed,
    #[serde(rename = "unknown")]
    Unknown,
}
impl ConversationPermissionSelectionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Consumed => "consumed",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionAnswerErrorDetails {
    pub selection_state: ConversationPermissionSelectionState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub review: String,
    pub permission_id: String,
    pub option_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionReviewParams {
    pub conversation_id: String,
    pub review: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionReviewParams {
    pub conversation_id: String,
    pub question: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionReviewResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionReviewResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCancelParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub review: String,
    pub permission_id: String,
    pub reason: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCloseParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationArchiveParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRenameParams {
    pub conversation_id: String,
    pub request_id: String,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDecisionsParams {
    pub conversation_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPauseAutoPickParams {
    pub conversation_id: String,
    pub ask_id: String,
    pub paused: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPauseAutoPickResult {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDecisionsResult {
    pub decisions: Vec<OwnerDecision>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationDeleteParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete_artifacts: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReceipt {
    pub execution_id: String,
    pub disposition: ConversationDisposition,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReorderParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_ids: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationReorderOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "queue_changed")]
    QueueChanged,
    #[serde(rename = "priority_conflict")]
    PriorityConflict,
}
impl ConversationReorderOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Unchanged => "unchanged",
            Self::QueueChanged => "queue_changed",
            Self::PriorityConflict => "priority_conflict",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationReorderResult {
    pub request_id: String,
    pub outcome: ConversationReorderOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLease {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    pub dropped_events: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commands: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRuntime {
    pub model: String,
    pub provider: String,
    pub workspace: String,
    pub agent: String,
    pub model_name: String,
    pub context_window_tokens: u64,
    pub reasoning: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationNoticeKind {
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "hook")]
    Hook,
    #[serde(rename = "deadline")]
    Deadline,
}
impl ConversationNoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Hook => "hook",
            Self::Deadline => "deadline",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPart {
    pub offset: u64,
    pub kind: String,
    pub text: String,
    pub tool_id: String,
    pub notice_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice_kind: Option<ConversationNoticeKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionAsk {
    #[serde(rename = "tool")]
    Tool,
    #[serde(rename = "message")]
    Message,
}
impl ConversationPermissionAsk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Message => "message",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserAsk {
    pub tool: ConversationBrowserTool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sites: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<ConversationBrowserStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<ConversationBrowserTab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs_omitted: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserTab {
    pub title: String,
    pub site: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationBrowserTool {
    #[serde(rename = "browser_tabs")]
    BrowserTabs,
    #[serde(rename = "browser_read")]
    BrowserRead,
    #[serde(rename = "browser_screenshot")]
    BrowserScreenshot,
    #[serde(rename = "browser_navigate")]
    BrowserNavigate,
    #[serde(rename = "browser_act")]
    BrowserAct,
}
impl ConversationBrowserTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BrowserTabs => "browser_tabs",
            Self::BrowserRead => "browser_read",
            Self::BrowserScreenshot => "browser_screenshot",
            Self::BrowserNavigate => "browser_navigate",
            Self::BrowserAct => "browser_act",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBrowserStep {
    pub kind: ConversationBrowserStepKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_y: Option<i64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationBrowserStepKind {
    #[serde(rename = "click")]
    Click,
    #[serde(rename = "type")]
    Type,
    #[serde(rename = "press")]
    Press,
    #[serde(rename = "scroll")]
    Scroll,
    #[serde(rename = "select")]
    Select,
    #[serde(rename = "waitForLoad")]
    WaitForLoad,
}
impl ConversationBrowserStepKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Type => "type",
            Self::Press => "press",
            Self::Scroll => "scroll",
            Self::Select => "select",
            Self::WaitForLoad => "waitForLoad",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationPermissionOriginKind {
    #[serde(rename = "harness")]
    Harness,
    #[serde(rename = "app")]
    App,
}
impl ConversationPermissionOriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Harness => "harness",
            Self::App => "app",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionOrigin {
    pub kind: ConversationPermissionOriginKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerOption {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAsked {
    pub key: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub multi_select: bool,
    pub free_text: bool,
    pub required: bool,
    pub options: Vec<ConversationAnswerOption>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestion {
    pub question: String,
    pub execution_id: String,
    pub question_id: String,
    pub message: String,
    pub questions: Vec<ConversationAsked>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationQuestionChoice {
    pub key: String,
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_words: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAnswerQuestionParams {
    pub conversation_id: String,
    pub request_id: String,
    pub execution_id: String,
    pub question: String,
    pub question_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<ConversationQuestionChoice>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetApprovalModeParams {
    pub conversation_id: String,
    pub request_id: String,
    pub mode: ApprovalMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetApprovalModeResult {
    pub request_id: String,
    pub mode: ApprovalMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApprovalModeChange {
    pub request_id: String,
    pub requested_mode: ApprovalMode,
    pub status: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordPageRequest {
    pub scope: RecordScope,
    pub after: String,
    pub target: String,
    pub max_records: u64,
    pub max_payload_bytes: u64,
    pub max_record_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordWireRecord {
    pub position: String,
    pub id: String,
    pub payload: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsHeadParams {
    pub conversation_id: String,
    pub access_epoch: String,
    pub receiver_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsPageParams {
    pub conversation_id: String,
    pub access_epoch: String,
    pub request: RecordPageRequest,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRecordsPageResult {
    pub request: RecordPageRequest,
    pub records: Vec<RecordWireRecord>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RecordReadErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unauthorized")]
    Unauthorized,
    #[serde(rename = "forbidden")]
    Forbidden,
    #[serde(rename = "wrong_owner")]
    WrongOwner,
    #[serde(rename = "wrong_receiver")]
    WrongReceiver,
    #[serde(rename = "stale_epoch")]
    StaleEpoch,
    #[serde(rename = "unverifiable")]
    Unverifiable,
    #[serde(rename = "identity_changed")]
    IdentityChanged,
    #[serde(rename = "history_pruned")]
    HistoryPruned,
    #[serde(rename = "record_too_large")]
    RecordTooLarge,
    #[serde(rename = "response_too_large")]
    ResponseTooLarge,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
    #[serde(rename = "read_timeout")]
    ReadTimeout,
    #[serde(rename = "source_preparing")]
    SourcePreparing,
}
impl RecordReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::HistoryPruned => "history_pruned",
            Self::RecordTooLarge => "record_too_large",
            Self::ResponseTooLarge => "response_too_large",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
            Self::ReadTimeout => "read_timeout",
            Self::SourcePreparing => "source_preparing",
        }
    }
}
impl nessa_product_values::ErrorCode for RecordReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueEntryKey {
    pub creation: String,
    pub id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueDescriptor {
    pub key: CatalogueEntryKey,
    pub revision: String,
    pub deleted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CataloguePass {
    pub scope: RecordScope,
    pub completed: String,
    pub boundary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CatalogueEntryKey>,
    pub generation: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogueManifestRequest {
    pub pass: CataloguePass,
    pub max_entries: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueHeadParams {
    pub receiver_id: String,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueManifestParams {
    pub request: CatalogueManifestRequest,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueManifestResult {
    pub request: CatalogueManifestRequest,
    pub entries: Vec<CatalogueDescriptor>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueResolveParams {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub max_payload_bytes: u64,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCatalogueResolveResult {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub entry: CatalogueDescriptor,
    pub payload: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CatalogueReadErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "unauthorized")]
    Unauthorized,
    #[serde(rename = "forbidden")]
    Forbidden,
    #[serde(rename = "wrong_owner")]
    WrongOwner,
    #[serde(rename = "wrong_receiver")]
    WrongReceiver,
    #[serde(rename = "stale_epoch")]
    StaleEpoch,
    #[serde(rename = "unverifiable")]
    Unverifiable,
    #[serde(rename = "identity_changed")]
    IdentityChanged,
    #[serde(rename = "source_unavailable")]
    SourceUnavailable,
    #[serde(rename = "oversized_entry")]
    OversizedEntry,
    #[serde(rename = "read_timeout")]
    ReadTimeout,
    #[serde(rename = "response_too_large")]
    ResponseTooLarge,
    #[serde(rename = "temporarily_unavailable")]
    TemporarilyUnavailable,
}
impl CatalogueReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
            Self::ReadTimeout => "read_timeout",
            Self::ResponseTooLarge => "response_too_large",
            Self::TemporarilyUnavailable => "temporarily_unavailable",
        }
    }
}
impl nessa_product_values::ErrorCode for CatalogueReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
pub type ConversationSubscriptionId = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationViewCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationFollowListParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeResult {
    pub subscription_id: ConversationSubscriptionId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUnsubscribeParams {
    pub subscription_id: ConversationSubscriptionId,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationViewed {
    pub subscription_id: ConversationSubscriptionId,
    pub cursor: ConversationViewCursor,
    pub view: ConversationView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRow {
    pub conversation_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub preview: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<OwnerAsk>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLive {
    pub conversation_id: String,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<ConversationPlanProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<ConversationQuestionEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationsLive {
    pub part: u64,
    pub of: u64,
    pub server_now_ms: u64,
    pub conversations: Vec<ConversationLive>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationsShared {
    pub part: u64,
    pub of: u64,
    pub complete: bool,
    pub conversations: Vec<ConversationSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationListFollowed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<ConversationRow>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<ConversationsLive>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<ConversationsShared>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationSubscriptionEndReason {
    #[serde(rename = "lagging")]
    Lagging,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "source_closed")]
    SourceClosed,
    #[serde(rename = "too_large")]
    TooLarge,
}
impl ConversationSubscriptionEndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lagging => "lagging",
            Self::Refused => "refused",
            Self::SourceClosed => "source_closed",
            Self::TooLarge => "too_large",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscriptionEnded {
    pub subscription_id: ConversationSubscriptionId,
    pub reason: ConversationSubscriptionEndReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_event_cursor: Option<ConversationEventCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_delivered: Option<ConversationViewCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageDelivery {
    #[serde(rename = "record_only")]
    RecordOnly,
    #[serde(rename = "next_turn")]
    NextTurn,
}
impl ConversationMessageDelivery {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RecordOnly => "record_only",
            Self::NextTurn => "next_turn",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageState {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "assigned")]
    Assigned,
    #[serde(rename = "retired")]
    Retired,
}
impl ConversationMessageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recorded => "recorded",
            Self::Pending => "pending",
            Self::Assigned => "assigned",
            Self::Retired => "retired",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationMessageRetiredReason {
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "permission_lost")]
    PermissionLost,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
impl ConversationMessageRetiredReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::PermissionLost => "permission_lost",
            Self::Withdrawn => "withdrawn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationAgentPlan {
    pub version: String,
    pub execution_id: String,
    pub steps: Vec<ConversationPlanStep>,
    pub running: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPlanStep {
    pub text: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationUnreadable {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationNote {
    pub message_id: String,
    pub text: String,
    pub accepted_at_ms: u64,
    pub delivery: ConversationMessageDelivery,
    pub delivery_state: ConversationMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    pub author: ConversationNoteAuthor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationNoteAuthorKind {
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "grant")]
    Grant,
    #[serde(rename = "agent")]
    Agent,
}
impl ConversationNoteAuthorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Grant => "grant",
            Self::Agent => "agent",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationNoteAuthor {
    pub kind: ConversationNoteAuthorKind,
    pub surface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationHandoff {
    pub handoff_id: String,
    pub kind: String,
    pub at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<ConversationHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<ConversationHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<Vec<ConversationCarriedTurn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_turns: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationHandoffAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationCarriedTurn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<ConversationAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageParams {
    pub conversation_id: String,
    pub request_id: String,
    pub text: String,
    pub delivery: ConversationMessageDelivery,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageReceipt {
    pub request_id: String,
    pub message_id: String,
    pub accepted_at_ms: u64,
    pub delivery_state: ConversationMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageStatusParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationMessageStatusResult {
    pub found: bool,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_state: Option<ConversationMessageState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<ConversationMessageRetiredReason>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionRuleEffect {
    #[serde(rename = "allow")]
    Allow,
    #[serde(rename = "deny")]
    Deny,
}
impl PermissionRuleEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRule {
    pub id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    pub effect: PermissionRuleEffect,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionRulesParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationPermissionRulesResult {
    pub request_id: String,
    pub rules: Vec<PermissionRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRevokePermissionRuleParams {
    pub request_id: String,
    pub rule_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationRevokePermissionRuleResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionReviewNotice {
    pub conversation_id: String,
    pub execution_id: String,
    pub permission_id: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionReviewWaiting {
    pub reviews: Vec<PermissionReviewNotice>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ConversationEventKind {
    #[serde(rename = "turn.accepted")]
    TurnAccepted,
    #[serde(rename = "turn.started")]
    TurnStarted,
    #[serde(rename = "turn.ended")]
    TurnEnded,
    #[serde(rename = "tool.updated")]
    ToolUpdated,
    #[serde(rename = "state.changed")]
    StateChanged,
}
impl ConversationEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TurnAccepted => "turn.accepted",
            Self::TurnStarted => "turn.started",
            Self::TurnEnded => "turn.ended",
            Self::ToolUpdated => "tool.updated",
            Self::StateChanged => "state.changed",
        }
    }
}
pub type ConversationEventCursor = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEvent {
    pub id: ConversationEventCursor,
    pub cursor: ConversationEventCursor,
    pub kind: ConversationEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSubscribeEventsParams {
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<ConversationEventCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<ConversationEventKind>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationEvents {
    pub subscription_id: ConversationSubscriptionId,
    pub cursor: ConversationEventCursor,
    pub events: Vec<ConversationEvent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetModelParams {
    pub conversation_id: String,
    pub request_id: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationStartFreshParams {
    pub conversation_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSwitchAgentParams {
    pub conversation_id: String,
    pub request_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationForkParams {
    pub conversation_id: String,
    pub request_id: String,
    pub source_conversation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetModelResult {
    pub request_id: String,
    pub model: String,
    pub approval_mode: ApprovalMode,
    pub effect: ModelChangeEffect,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ModelChangeEffect {
    #[serde(rename = "subsequentResponses")]
    SubsequentResponses,
    #[serde(rename = "nextTurn")]
    NextTurn,
}
impl ModelChangeEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SubsequentResponses => "subsequentResponses",
            Self::NextTurn => "nextTurn",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelChange {
    pub request_id: String,
    pub status: String,
    pub requested_model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Channel {
    pub owner: WorkOwner,
    pub channel_id: String,
    pub name: String,
    pub folder: String,
    pub folder_made: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub agent: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub model: Option<String>,
    pub approval_mode: ApprovalMode,
    pub notes: String,
    pub created_at_ms: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub coordinator_conversation_id: Option<String>,
    pub coordinator_on: bool,
    pub place: ChannelPlace,
    #[serde(deserialize_with = "Option::deserialize")]
    pub twin_of: Option<ChannelTwinOf>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelTwin {
    pub r#box: String,
    pub channel: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelPlace {
    pub version: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home_box: Option<String>,
    pub twins: Vec<ChannelTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelTwinOf {
    pub gateway: String,
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelCreateParams {
    pub request_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    pub agent: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resources: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issues: Option<IssueSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_of: Option<ChannelTwinOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelCreateResult {
    pub channel: Channel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issues: Option<IssueSourceView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetCoordinatorParams {
    pub request_id: String,
    pub channel_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetCoordinatorResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetDefaultsParams {
    pub request_id: String,
    pub channel_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetDefaultsResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetHomeParams {
    pub request_id: String,
    pub channel_id: String,
    pub expected_version: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home: Option<ChannelTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelSetHomeResult {
    pub channel: Channel,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPackParams {
    pub request_id: String,
    pub channel_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPack {
    pub size: u64,
    pub digest: String,
    pub history: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderPackResult {
    pub pack: ChannelFolderPack,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderReadParams {
    pub channel_id: String,
    pub digest: String,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderReadResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIconParams {
    pub channel_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIcon {
    pub media_type: String,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelIconResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub icon: Option<ChannelIcon>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderSeedParams {
    pub request_id: String,
    pub channel_id: String,
    pub digest: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelFolderSeedResult {
    pub received: u64,
    pub seeded: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelListResult {
    pub channels: Vec<Channel>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookCursorParams {
    pub conversation_id: String,
    pub credential_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_source_head: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookResetParams {
    pub conversation_id: String,
    pub credential_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookCursorResult {
    pub scope: RecordScope,
    pub position: String,
    pub reset_required: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_source_head: Option<ConversationRecordsHeadResult>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationWebhookResetResult {
    pub request_id: String,
    pub receipt_id: String,
    pub scope: RecordScope,
    pub position: String,
    pub applied_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceStatus {
    pub key_saved: bool,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSaveKeyParams {
    pub key: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceCallPlace {
    #[serde(rename = "decisions")]
    Decisions,
}
impl VoiceCallPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decisions => "decisions",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceStartCallParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<VoiceCallPlace>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallLeaseParams {
    pub grant_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallLeaseResult {
    pub expires_at: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceTransport {
    #[serde(rename = "webrtc")]
    Webrtc,
    #[serde(rename = "scripted")]
    Scripted,
}
impl VoiceTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webrtc => "webrtc",
            Self::Scripted => "scripted",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceToolName {
    #[serde(rename = "send_to_agent")]
    SendToAgent,
    #[serde(rename = "stop_agent")]
    StopAgent,
    #[serde(rename = "read_chat")]
    ReadChat,
    #[serde(rename = "list_changes")]
    ListChanges,
    #[serde(rename = "read_change")]
    ReadChange,
    #[serde(rename = "list_files")]
    ListFiles,
    #[serde(rename = "read_file")]
    ReadFile,
    #[serde(rename = "search_files")]
    SearchFiles,
    #[serde(rename = "open_decision")]
    OpenDecision,
    #[serde(rename = "pick_choice")]
    PickChoice,
    #[serde(rename = "decide")]
    Decide,
    #[serde(rename = "undo")]
    Undo,
    #[serde(rename = "later")]
    Later,
    #[serde(rename = "rethink")]
    Rethink,
}
impl VoiceToolName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SendToAgent => "send_to_agent",
            Self::StopAgent => "stop_agent",
            Self::ReadChat => "read_chat",
            Self::ListChanges => "list_changes",
            Self::ReadChange => "read_change",
            Self::ListFiles => "list_files",
            Self::ReadFile => "read_file",
            Self::SearchFiles => "search_files",
            Self::OpenDecision => "open_decision",
            Self::PickChoice => "pick_choice",
            Self::Decide => "decide",
            Self::Undo => "undo",
            Self::Later => "later",
            Self::Rethink => "rethink",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceReadTool {
    #[serde(rename = "read_chat")]
    ReadChat,
    #[serde(rename = "list_changes")]
    ListChanges,
    #[serde(rename = "read_change")]
    ReadChange,
    #[serde(rename = "list_files")]
    ListFiles,
    #[serde(rename = "read_file")]
    ReadFile,
    #[serde(rename = "search_files")]
    SearchFiles,
}
impl VoiceReadTool {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadChat => "read_chat",
            Self::ListChanges => "list_changes",
            Self::ReadChange => "read_change",
            Self::ListFiles => "list_files",
            Self::ReadFile => "read_file",
            Self::SearchFiles => "search_files",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadArguments {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadParams {
    pub grant_id: String,
    pub ask_id: String,
    pub tool: VoiceReadTool,
    pub arguments: VoiceReadArguments,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceReadResult {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCall {
    pub transport: VoiceTransport,
    pub call_url: String,
    pub client_secret: String,
    pub expires_at: u64,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_expires_at: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceErrorCode {
    #[serde(rename = "voice_not_configured")]
    VoiceNotConfigured,
    #[serde(rename = "voice_key_missing")]
    VoiceKeyMissing,
    #[serde(rename = "voice_key_rejected")]
    VoiceKeyRejected,
    #[serde(rename = "voice_unreachable")]
    VoiceUnreachable,
    #[serde(rename = "voice_storage_unavailable")]
    VoiceStorageUnavailable,
    #[serde(rename = "voice_audit_unavailable")]
    VoiceAuditUnavailable,
    #[serde(rename = "vault_locked")]
    VaultLocked,
    #[serde(rename = "decision_not_waiting")]
    DecisionNotWaiting,
    #[serde(rename = "voice_grant_unknown")]
    VoiceGrantUnknown,
}
impl VoiceErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VoiceNotConfigured => "voice_not_configured",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::VoiceStorageUnavailable => "voice_storage_unavailable",
            Self::VoiceAuditUnavailable => "voice_audit_unavailable",
            Self::VaultLocked => "vault_locked",
            Self::DecisionNotWaiting => "decision_not_waiting",
            Self::VoiceGrantUnknown => "voice_grant_unknown",
        }
    }
}
impl nessa_product_values::ErrorCode for VoiceErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleRole {
    #[serde(rename = "coordinator")]
    Coordinator,
    #[serde(rename = "thread")]
    Thread,
}
impl ReplyStyleRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coordinator => "coordinator",
            Self::Thread => "thread",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleMode {
    #[serde(rename = "plain")]
    Plain,
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "custom")]
    Custom,
}
impl ReplyStyleMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Off => "off",
            Self::Custom => "custom",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleChoice {
    pub mode: ReplyStyleMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleRoles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<ReplyStyleChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ReplyStyleChoice>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleReadParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub channel_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ReplyStyleSelection {
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "plain")]
    Plain,
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "custom")]
    Custom,
}
impl ReplyStyleSelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Plain => "plain",
            Self::Off => "off",
            Self::Custom => "custom",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleSetParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub channel_id: Option<String>,
    pub role: ReplyStyleRole,
    pub mode: ReplyStyleSelection,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    pub nessa: ReplyStyleRoles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<ReplyStyleRoles>,
    pub effective: ReplyStyleEffective,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleEffective {
    pub coordinator: ReplyStyleChoice,
    pub thread: ReplyStyleChoice,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBudgetExhausted {
    pub scope: String,
    pub period: BudgetPeriod,
    pub period_end_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationResetSandboxParams {
    pub conversation_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_lease: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationResetSandboxResult {
    pub request_id: String,
    pub sandbox: ConversationSandbox,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSandbox {
    pub state: String,
    pub generation: u64,
    pub since_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_budget_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSetProfileParams {
    pub conversation_id: String,
    pub request_id: String,
    pub profile_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_unbound: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationTurnFacts {
    pub initiator_id: String,
    pub owning_group_id: String,
    pub payer_kind: String,
    pub payer_id: String,
    pub payer_fallback: bool,
    pub profile_id: String,
    pub profile_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationExpectedSelection {
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationSwitchAgentResult {
    pub request_id: String,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
}
