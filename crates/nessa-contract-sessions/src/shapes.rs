#![allow(clippy::enum_variant_names)]
use nessa_product_values::shapes::{
    ApprovalMode, ApprovalModeChoice, ArtifactCommentId, ArtifactId, ArtifactVersion, BudgetPeriod,
    CloudPageId, FollowId, FollowPlace, IssueSource, IssueSourceView, NativeHooksChoice, OwnerAsk,
    PageAccess, PageKind, RecordScope, ScreenMark, ScreenSpot, SessionAgentExit, SessionArtifact,
    SessionPlanProgress, SessionQuestionEntry, SessionSummary, SessionViewCursor, WorkOwner,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionMessageStatus {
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
impl SessionMessageStatus {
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
pub enum SessionPendingMode {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "steering")]
    Steering,
}
impl SessionPendingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Steering => "steering",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionDisposition {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "injected")]
    Injected,
    #[serde(rename = "settled")]
    Settled,
}
impl SessionDisposition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Injected => "injected",
            Self::Settled => "settled",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionLifecyclePhase {
    #[serde(rename = "absent")]
    Absent,
    #[serde(rename = "starting")]
    Starting,
    #[serde(rename = "attached")]
    Attached,
    #[serde(rename = "failed")]
    Failed,
}
impl SessionLifecyclePhase {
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
pub enum SessionStartupFailureCode {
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
impl SessionStartupFailureCode {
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
pub struct SessionStartupFailure {
    pub code: SessionStartupFailureCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<SessionAgentExit>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAttachmentEvidenceFailure {
    pub code: String,
    pub message: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionLifecycle {
    pub phase: SessionLifecyclePhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<SessionStartupFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_failure: Option<SessionAttachmentEvidenceFailure>,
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
pub enum PolicyCloseAgentSessionSupport {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "unsupported")]
    Unsupported,
    #[serde(rename = "supported_for_session")]
    SupportedForSession,
}
impl PolicyCloseAgentSessionSupport {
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
pub struct SessionAgentFeatures {
    pub permission_denial: PermissionDenialSupport,
    pub native_hook_suppression: NativeHookSuppressionSupport,
    pub native_hooks: NativeHooksChoice,
    pub compaction_reporting: CompactionReportingSupport,
    pub model_switch_reporting: ModelSwitchReportingSupport,
    pub permission_deferral: PermissionDeferralSupport,
    pub elicitation_forwarding: ElicitationForwardingSupport,
    pub pre_tool_policy: PreToolPolicySupport,
    pub policy_end_turn: PolicyEndTurnSupport,
    pub policy_close_agent_session: PolicyCloseAgentSessionSupport,
    pub incoming_elicitation: IncomingElicitationSupport,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCapabilities {
    pub queue: bool,
    pub steer: bool,
    pub resume: bool,
    pub permissions: bool,
    pub image_input: bool,
    pub agent_features: SessionAgentFeatures,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAttachment {
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UploadedFileAttachment {
    pub digest: String,
    pub media_type: String,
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
pub struct AttachmentsBeginUploadParams {
    pub session_id: String,
    pub request_id: String,
    pub digest: String,
    pub media_type: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPersonWords {
    pub turn_id: String,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionArtifactReference {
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
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "not_a_repository")]
    NotARepository,
    #[serde(rename = "changes_git_unavailable")]
    ChangesGitUnavailable,
    #[serde(rename = "changes_git_failed")]
    ChangesGitFailed,
    #[serde(rename = "revision_moved")]
    RevisionMoved,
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
            Self::SessionNotFound => "session_not_found",
            Self::NotARepository => "not_a_repository",
            Self::ChangesGitUnavailable => "changes_git_unavailable",
            Self::ChangesGitFailed => "changes_git_failed",
            Self::RevisionMoved => "revision_moved",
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
pub type ProjectFilePath = String;
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFile {
    pub path: ProjectFilePath,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesListParams {
    pub project_id: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesListResult {
    pub items: Vec<ProjectFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesSearchParams {
    pub project_id: String,
    pub words: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFileMatch {
    pub path: ProjectFilePath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesSearchResult {
    pub items: Vec<ProjectFileMatch>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesReadParams {
    pub project_id: String,
    pub path: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesReadResult {
    pub state: String,
    pub size: u64,
    pub offset: u64,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesGetBranchParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFilesGetBranchResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsListBranchesParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsListBranchesResult {
    pub items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ProjectFileErrorCode {
    #[serde(rename = "project_not_found")]
    ProjectNotFound,
    #[serde(rename = "path_not_found")]
    PathNotFound,
    #[serde(rename = "not_a_folder")]
    NotAFolder,
    #[serde(rename = "not_a_repository")]
    NotARepository,
}
impl ProjectFileErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProjectNotFound => "project_not_found",
            Self::PathNotFound => "path_not_found",
            Self::NotAFolder => "not_a_folder",
            Self::NotARepository => "not_a_repository",
        }
    }
}
impl nessa_product_values::ErrorCode for ProjectFileErrorCode {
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
pub struct ChangesListParams {
    pub session_id: String,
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
    #[serde(deserialize_with = "Option::deserialize")]
    pub github: Option<String>,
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
pub struct ChangesListResult {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<ChangesRepository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<ChangedFile>>,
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
pub struct ChangesReadFileParams {
    pub session_id: String,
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
pub struct ChangesReadFileResult {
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
pub struct ChangesGetGuideParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PullGuidesGetParams {
    pub repository: String,
    pub number: u64,
    pub head: String,
    pub base: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PullGuidesGetResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<ChangeGuide>,
    pub current: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesGetGuideResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<ChangeGuide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<ChangesVersion>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesSetGuideParams {
    pub session_id: String,
    pub if_version: ChangesVersion,
    pub guide: ChangeGuide,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangesSetGuideResult {
    pub root: String,
    pub version: ChangesVersion,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentsBeginUploadResult {
    pub request_id: String,
    pub state: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub ticket: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub expires_at_ms: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub media_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentsWriteUploadParams {
    pub ticket: String,
    pub offset: u64,
    pub data: String,
    pub last: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentsWriteUploadResult {
    pub received: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub digest: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub media_type: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub size: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionUsageLimit {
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
pub struct SessionMessage {
    pub turn_id: String,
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
    pub artifact: Option<SessionArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<SessionViewPress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_words: Option<Vec<SessionPersonWords>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_app: Option<SessionMessageMcpApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub status: SessionMessageStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authentication_required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_work_failed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_limit: Option<SessionUsageLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget_exhausted: Option<SessionBudgetExhausted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_facts: Option<SessionTurnFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_target: Option<String>,
    pub parts: Vec<SessionPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<SessionPartPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SessionAgentPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<Vec<SessionAgentView>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_denials: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human_permission_wait_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<SessionPromptUsage>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPending {
    pub turn_id: String,
    pub text: String,
    pub attachments: Vec<ImageAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploads: Option<Vec<UploadedFileAttachment>>,
    pub files: Vec<LinkedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_app: Option<SessionMessageMcpApp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    pub mode: SessionPendingMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAgentSource {
    pub session_id: String,
    pub turn_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMessageMcpApp {
    pub turn_id: String,
    pub tool_id: String,
    pub server: String,
    pub tool: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPermissionOption {
    pub id: String,
    pub label: String,
    pub effect: SessionPermissionOptionEffect,
    pub remembers: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionPermissionOptionEffect {
    #[serde(rename = "allow")]
    Allow,
    #[serde(rename = "deny")]
    Deny,
}
impl SessionPermissionOptionEffect {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPermissionDeadline {
    pub wait_ms: u64,
    pub due_at_ms: u64,
    pub effect: SessionPermissionOptionEffect,
    pub reason: String,
    pub stops_turn: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPublishAsk {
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
pub struct SessionPermission {
    pub review_id: String,
    pub turn_id: String,
    pub permission_id: String,
    pub tool_id: String,
    pub title: String,
    pub options: Vec<SessionPermissionOption>,
    pub tool_name: String,
    pub origin: SessionPermissionOrigin,
    pub ask: SessionPermissionAsk,
    pub arguments_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<SessionPermissionDeadline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<SessionBrowserAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<SessionPublishAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<SessionPush>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPush {
    pub remote: String,
    pub branch: String,
    pub commits: Vec<SessionPushedCommit>,
    pub more: u64,
    pub forced: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPushedCommit {
    pub id: String,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionReviewEntry {
    pub review_id: String,
    pub origin: String,
    pub tool_name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionTool {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_task_id: Option<String>,
    pub turn_id: String,
    pub tool_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub details: String,
    pub input: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<SessionMcpTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_hooks: Option<NativeHooksChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<SessionToolChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes_cut: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<SessionToolStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_cut: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionToolStep {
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
pub struct SessionToolChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    pub after: String,
    pub cut: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMcpTool {
    pub server: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments_json: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CompanionLends {
    #[serde(rename = "everything")]
    Everything,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "nothing")]
    Nothing,
}
impl CompanionLends {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everything => "everything",
            Self::Reading => "reading",
            Self::Nothing => "nothing",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCompanion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String>,
    pub view: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    pub lends: CompanionLends,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_use: Option<SessionCompanionUse>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCompanionUse {
    pub number: u64,
    pub tool: String,
    pub sent: Vec<SessionCompanionUseNumber>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<Vec<SessionCompanionUseNumber>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCompanionUseNumber {
    pub name: String,
    pub value: i64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSetup {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    pub steps: Vec<SessionSetupStep>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSetupStep {
    pub step: String,
    pub started_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionView {
    pub session_id: String,
    pub revision: String,
    pub server_now_ms: u64,
    pub messages: Vec<SessionMessage>,
    pub pending: Vec<SessionPending>,
    pub permissions: Vec<SessionReviewEntry>,
    pub tools: Vec<SessionTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SessionAgentPlan>,
    pub capabilities: SessionCapabilities,
    pub lifecycle: SessionLifecycle,
    pub truncated: bool,
    pub earlier: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_view_error: Option<String>,
    pub queue_complete: bool,
    pub transcript_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<SessionRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Vec<SessionSetup>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companions: Option<Vec<SessionCompanion>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_views: Option<Vec<SessionAgentView>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer_clocks: Option<Vec<SessionTimerClock>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<SessionLease>,
    pub artifacts: Vec<SessionArtifact>,
    pub artifacts_total: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts_unread: Option<bool>,
    pub notes: Vec<SessionNote>,
    pub handoffs: Vec<SessionHandoff>,
    pub unreadable: Vec<SessionUnreadable>,
    pub unreadable_truncated: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    pub questions: Vec<SessionQuestionEntry>,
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
    pub agent: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_ask: Option<OwnerAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posts_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<SessionSandbox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<SessionPromptUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_denials: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsCreateParams {
    pub session_id: String,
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
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<SessionBase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_with: Option<SessionStart>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionStart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SavedVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<SavedVersion>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedVersion {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionBase {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub own_copy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCreateResult {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetIdentityParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionIdentity {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub root_session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub approval_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_turn_id: Option<String>,
    pub subagents: Vec<SessionChild>,
    pub truncated: bool,
    pub ownership_known: bool,
    pub guidance: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionChild {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
    pub open: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetTranscriptParams {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_tools: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSearchTranscriptParams {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    pub query: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentsReadParams {
    pub session_id: String,
    pub attachment_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachment {
    pub attachment_id: String,
    pub media_type: String,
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
    pub turn_id: Option<String>,
    pub said: String,
    pub reply: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<TranscriptTool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<TranscriptAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_words: Option<Vec<SessionPersonWords>>,
    pub clipped: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptPage {
    pub session_id: String,
    pub root_session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    pub omitted_turns: u64,
    pub items: Vec<TranscriptTurn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranscriptAttachmentRange {
    pub attachment_id: String,
    pub media_type: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetActiveTurnResult {
    pub session_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub turn_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPartPosition {
    pub part: u64,
    pub byte: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPoint {
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<SessionPartPosition>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetEarlierParams {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<SessionPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_turn: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<SessionPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_turn: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionEarlier {
    pub session_id: String,
    pub messages: Vec<SessionMessage>,
    pub tools: Vec<SessionTool>,
    pub handoffs: Vec<SessionHandoff>,
    pub more: bool,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListParams {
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
pub struct DecisionsExplainParams {
    pub ask_id: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsExplainResult {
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
pub struct DecisionsListSettledParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionLogRow {
    pub ask_id: String,
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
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
pub struct DecisionsListSettledResult {
    pub items: Vec<DecisionLogRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsGetOverviewParams {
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
    pub session_id: Option<String>,
    pub can_show_anyway: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsGetOverviewResult {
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
    pub revision: u64,
    pub action: String,
    pub actor: String,
    pub at_ms: u64,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleRecord {
    pub rule_id: String,
    pub project_id: String,
    pub text: String,
    pub state: String,
    pub revision: u64,
    pub source: ProjectRuleSource,
    pub updated_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<ProjectRuleHistoryEntry>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRuleProposal {
    pub proposal_id: String,
    pub project_id: String,
    pub text: String,
    pub proposer: String,
    pub source: ProjectRuleSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub base_revision: u64,
    pub stale: bool,
    pub created_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsListRulesParams {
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
pub struct ProjectsListRulesResult {
    pub project_id: String,
    pub items: Vec<ProjectRuleRecord>,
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
pub struct ProjectsChangeRuleParams {
    pub project_id: String,
    pub action: RuleChangeAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ProjectRuleSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsChangeRuleResult {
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
    pub revision: u64,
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
pub struct DecisionsSetHelperParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub change: DecisionHelperChange,
    pub if_revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsGetHelperParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsSetHelperResult {
    pub helper: DecisionHelperSettingsState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperNote {
    pub note_id: String,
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
    pub session_id: String,
    pub ask_id: String,
    pub question: String,
    pub why: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionHelperAnswered {
    pub session_id: String,
    pub ask_id: String,
    pub question: String,
    pub choice: String,
    pub reason: String,
    pub at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsGetHelperQueueParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsGetHelperQueueResult {
    pub screening: u64,
    pub returned: Vec<DecisionHelperReturn>,
    pub answered: Vec<DecisionHelperAnswered>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsShowAnywayParams {
    pub session_id: String,
    pub ask_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsShowAnywayResult {
    pub ask: OwnerAsk,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsDeleteHelperNoteParams {
    pub note_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsDeleteHelperNoteResult {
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
    pub session_id: String,
    pub ask_id: String,
    pub question: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuleChanged {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub revision: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListResult {
    pub items: Vec<SessionSummary>,
    pub complete: bool,
    pub server_now_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_session_ids: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionObserveCursor {
    pub incarnation: String,
    pub boundary: String,
    pub creation: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListAllParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<SessionObserveCursor>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListAllResult {
    pub items: Vec<SessionSummary>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<SessionObserveCursor>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionScreenReach {
    #[serde(rename = "point")]
    Point,
    #[serde(rename = "all")]
    All,
}
impl SessionScreenReach {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::All => "all",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionScreenBody {
    #[serde(rename = "drawing")]
    Drawing,
    #[serde(rename = "trips")]
    Trips,
    #[serde(rename = "question")]
    Question,
    #[serde(rename = "click")]
    Click,
}
impl SessionScreenBody {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Drawing => "drawing",
            Self::Trips => "trips",
            Self::Question => "question",
            Self::Click => "click",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionScreenShown {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<SessionScreenBody>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<ScreenSpot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marks: Option<Vec<ScreenMark>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionScreen {
    pub app: String,
    pub reach: SessionScreenReach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<SessionScreenShown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSendParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<SessionArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<SessionViewPress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<SessionScreen>,
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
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
    pub if_ask_id: Option<String>,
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
    pub if_selection: Option<SessionExpectedSelection>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnsRemoveParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnsStopParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionCommandOperation {
    #[serde(rename = "create")]
    Create,
    #[serde(rename = "submit")]
    Submit,
    #[serde(rename = "steer")]
    Steer,
    #[serde(rename = "stop")]
    Stop,
}
impl SessionCommandOperation {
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
pub enum SessionCommandStage {
    #[serde(rename = "accepted")]
    Accepted,
    #[serde(rename = "attempted")]
    Attempted,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "settled")]
    Settled,
}
impl SessionCommandStage {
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
pub enum SessionCommandOutcome {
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
impl SessionCommandOutcome {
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
pub struct SessionCommandReceipt {
    pub request_id: String,
    pub stage: SessionCommandStage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SessionCommandOutcome>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetReceiptParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<SessionBase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_with: Option<SessionStart>,
    pub session_id: String,
    pub of_request_id: String,
    pub operation: SessionCommandOperation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub if_ask_id: Option<String>,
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
    pub artifact: Option<SessionArtifactReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<SessionViewPress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetReceiptResult {
    pub found: bool,
    pub of_request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<SessionCommandStage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SessionCommandOutcome>,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSelectionErrorDetails {
    pub selection_outcome: SessionSelectionOutcome,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionSelectionOutcome {
    #[serde(rename = "notApplied")]
    NotApplied,
}
impl SessionSelectionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotApplied => "notApplied",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionPermissionSelectionState {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "consumed")]
    Consumed,
    #[serde(rename = "unknown")]
    Unknown,
}
impl SessionPermissionSelectionState {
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
pub struct SessionPermissionAnswerErrorDetails {
    pub selection_state: SessionPermissionSelectionState,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewsAnswerParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
    pub review_id: String,
    pub permission_id: String,
    pub option_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewsReadParams {
    pub session_id: String,
    pub review_id: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuestionsReadParams {
    pub session_id: String,
    pub question_set_id: String,
    pub offset: u64,
    pub max_bytes: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewsReadResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuestionsReadResult {
    pub offset: u64,
    pub total_bytes: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewsCancelParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
    pub review_id: String,
    pub permission_id: String,
    pub reason: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsCloseParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsArchiveParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetCompanionParams {
    pub session_id: String,
    pub request_id: String,
    pub view: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lends: Option<CompanionLends>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsRemoveCompanionParams {
    pub session_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String>,
    pub view: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimersPressParams {
    pub session_id: String,
    pub request_id: String,
    pub view_id: String,
    pub if_revision: u64,
    pub control: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsRenameParams {
    pub session_id: String,
    pub request_id: String,
    pub title: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListDecisionsParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsSetAutoPickParams {
    pub session_id: String,
    pub ask_id: String,
    pub paused: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DecisionsSetAutoPickResult {
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListDecisionsResult {
    pub items: Vec<OwnerDecision>,
    pub complete: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsDeleteParams {
    pub session_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete_artifacts: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionReceipt {
    pub turn_id: String,
    pub disposition: SessionDisposition,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsReorderTurnsParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_ids: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionReorderOutcome {
    #[serde(rename = "applied")]
    Applied,
    #[serde(rename = "unchanged")]
    Unchanged,
    #[serde(rename = "queue_changed")]
    QueueChanged,
    #[serde(rename = "priority_conflict")]
    PriorityConflict,
}
impl SessionReorderOutcome {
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
pub struct SessionsReorderTurnsResult {
    pub request_id: String,
    pub outcome: SessionReorderOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionLease {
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
pub struct SessionRuntime {
    pub model: String,
    pub provider: String,
    pub workspace: String,
    pub agent: String,
    pub model_name: String,
    pub context_window_tokens: u64,
    pub reasoning: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionNoticeKind {
    #[serde(rename = "review")]
    Review,
    #[serde(rename = "hook")]
    Hook,
    #[serde(rename = "deadline")]
    Deadline,
    #[serde(rename = "question")]
    Question,
}
impl SessionNoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Hook => "hook",
            Self::Deadline => "deadline",
            Self::Question => "question",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSkippedAsk {
    pub tool_id: String,
    pub tool_name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAnsweredAsk {
    pub message: String,
    pub questions: Vec<SessionAsked>,
    pub choices: Vec<SessionQuestionChoice>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPart {
    pub offset: u64,
    pub kind: String,
    pub text: String,
    pub tool_id: String,
    pub notice_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice_kind: Option<SessionNoticeKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SessionSkippedAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<SessionAnsweredAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionPermissionAsk {
    #[serde(rename = "tool")]
    Tool,
    #[serde(rename = "message")]
    Message,
}
impl SessionPermissionAsk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Message => "message",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionBrowserAsk {
    pub tool: SessionBrowserTool,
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
    pub steps: Option<Vec<SessionBrowserStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<SessionBrowserTab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs_omitted: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionBrowserTab {
    pub title: String,
    pub site: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionBrowserTool {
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
impl SessionBrowserTool {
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
pub struct SessionBrowserStep {
    pub kind: SessionBrowserStepKind,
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
pub enum SessionBrowserStepKind {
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
impl SessionBrowserStepKind {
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
pub enum SessionPermissionOriginKind {
    #[serde(rename = "harness")]
    Harness,
    #[serde(rename = "mcpApp")]
    McpApp,
}
impl SessionPermissionOriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Harness => "harness",
            Self::McpApp => "mcpApp",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPermissionOrigin {
    pub kind: SessionPermissionOriginKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAnswerOption {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAsked {
    pub key: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    pub multi_select: bool,
    pub free_text: bool,
    pub required: bool,
    pub options: Vec<SessionAnswerOption>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionQuestion {
    pub question_set_id: String,
    pub turn_id: String,
    pub question_id: String,
    pub message: String,
    pub questions: Vec<SessionAsked>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionQuestionChoice {
    pub key: String,
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_words: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuestionsAnswerParams {
    pub session_id: String,
    pub request_id: String,
    pub turn_id: String,
    pub question_set_id: String,
    pub question_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<SessionQuestionChoice>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetApprovalModeParams {
    pub session_id: String,
    pub request_id: String,
    pub mode: ApprovalMode,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetApprovalModeResult {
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
pub struct SessionsGetRecordsHeadParams {
    pub session_id: String,
    pub access_epoch: String,
    pub receiver_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetRecordsHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListRecordsParams {
    pub session_id: String,
    pub access_epoch: String,
    pub request: RecordPageRequest,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListRecordsResult {
    pub request: RecordPageRequest,
    pub items: Vec<RecordWireRecord>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RecordReadErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_signed_in")]
    NotSignedIn,
    #[serde(rename = "not_allowed")]
    NotAllowed,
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
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "busy")]
    Busy,
    #[serde(rename = "read_timeout")]
    ReadTimeout,
    #[serde(rename = "source_preparing")]
    SourcePreparing,
}
impl RecordReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSignedIn => "not_signed_in",
            Self::NotAllowed => "not_allowed",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::HistoryPruned => "history_pruned",
            Self::RecordTooLarge => "record_too_large",
            Self::TooLarge => "too_large",
            Self::Busy => "busy",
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
    pub after: Option<CatalogueEntryKey>,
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
pub struct SessionsGetCatalogHeadParams {
    pub receiver_id: String,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetCatalogHeadResult {
    pub scope: RecordScope,
    pub head: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListCatalogParams {
    pub request: CatalogueManifestRequest,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListCatalogResult {
    pub request: CatalogueManifestRequest,
    pub items: Vec<CatalogueDescriptor>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetCatalogEntryParams {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub max_payload_bytes: u64,
    pub access_epoch: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetCatalogEntryResult {
    pub pass: CataloguePass,
    pub descriptor: CatalogueDescriptor,
    pub entry: CatalogueDescriptor,
    pub payload: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum CatalogueReadErrorCode {
    #[serde(rename = "invalid_request")]
    InvalidRequest,
    #[serde(rename = "not_signed_in")]
    NotSignedIn,
    #[serde(rename = "not_allowed")]
    NotAllowed,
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
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "busy")]
    Busy,
}
impl CatalogueReadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotSignedIn => "not_signed_in",
            Self::NotAllowed => "not_allowed",
            Self::WrongOwner => "wrong_owner",
            Self::WrongReceiver => "wrong_receiver",
            Self::StaleEpoch => "stale_epoch",
            Self::Unverifiable => "unverifiable",
            Self::IdentityChanged => "identity_changed",
            Self::SourceUnavailable => "source_unavailable",
            Self::OversizedEntry => "oversized_entry",
            Self::ReadTimeout => "read_timeout",
            Self::TooLarge => "too_large",
            Self::Busy => "busy",
        }
    }
}
impl nessa_product_values::ErrorCode for CatalogueReadErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsFollowViewParams {
    pub follow_id: FollowId,
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsFollowListParams {
    pub follow_id: FollowId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnsFollowViewParams {
    pub follow_id: FollowId,
    pub session_id: String,
    pub turn_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TurnState {
    #[serde(rename = "working")]
    Working,
    #[serde(rename = "waiting_for_person")]
    WaitingForPerson,
    #[serde(rename = "ended")]
    Ended,
}
impl TurnState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::WaitingForPerson => "waiting_for_person",
            Self::Ended => "ended",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum TurnOutcome {
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "output_limit")]
    OutputLimit,
    #[serde(rename = "request_limit")]
    RequestLimit,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "cancelled")]
    Cancelled,
    #[serde(rename = "failed")]
    Failed,
}
impl TurnOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::OutputLimit => "output_limit",
            Self::RequestLimit => "request_limit",
            Self::Refused => "refused",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnFollowed {
    pub state: TurnState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<TurnOutcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionViewFollowed {
    pub cursor: SessionViewCursor,
    pub view: SessionView,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRow {
    pub session_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub title: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub preview: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<OwnerAsk>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionLive {
    pub session_id: String,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_since_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<SessionPlanProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<SessionQuestionEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rings: Option<Vec<SessionRing>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsLive {
    pub part: u64,
    pub of: u64,
    pub server_now_ms: u64,
    pub sessions: Vec<SessionLive>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsShared {
    pub part: u64,
    pub of: u64,
    pub complete: bool,
    pub sessions: Vec<SessionSummary>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsListFollowed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<SessionRow>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<SessionsLive>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SessionsShared>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionMessageDelivery {
    #[serde(rename = "record_only")]
    RecordOnly,
    #[serde(rename = "next_turn")]
    NextTurn,
}
impl SessionMessageDelivery {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RecordOnly => "record_only",
            Self::NextTurn => "next_turn",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionMessageState {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "assigned")]
    Assigned,
    #[serde(rename = "retired")]
    Retired,
}
impl SessionMessageState {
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
pub enum SessionMessageRetiredReason {
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "permission_lost")]
    PermissionLost,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
impl SessionMessageRetiredReason {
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
pub struct SessionAgentPlan {
    pub version: String,
    pub turn_id: String,
    pub steps: Vec<SessionPlanStep>,
    pub running: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPlanStep {
    pub text: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionViewPress {
    pub view_id: String,
    pub version: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionViewAction {
    pub id: String,
    pub label: String,
    pub answer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sends: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMessageDraft {
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub text: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionKeyAsk {
    pub name: String,
    pub service: String,
    pub why: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAgentView {
    pub view_id: String,
    pub version: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<SessionMessageDraft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer: Option<SessionTimerFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock: Option<SessionViewClock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<SessionKeyAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<SessionPageAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<SessionPullAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<SessionFigureFacts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather: Option<SessionWeather>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flight: Option<SessionFlight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<Vec<SessionViewAction>>,
    pub fallback: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPullAsk {
    pub repository: String,
    pub number: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionFigureFacts {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWeather {
    pub place: String,
    pub unit: String,
    pub hours: Vec<SessionWeatherHour>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWeatherHour {
    pub at: String,
    pub temperature: i64,
    pub sky: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionFlight {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    pub number: String,
    pub from: SessionAirport,
    pub to: SessionAirport,
    pub departs: String,
    pub lands: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<String>,
    pub status: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAirport {
    pub code: String,
    pub city: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPageAsk {
    pub artifact_id: ArtifactId,
    pub title: String,
    pub height: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<SessionPageFile>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPageFile {
    pub name: String,
    pub version: ArtifactVersion,
    pub digest: String,
    pub size: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionTimerFacts {
    pub label: String,
    pub seconds: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionViewClock {
    pub state: String,
    pub revision: u64,
    pub length_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_until_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionTimerClock {
    pub view_id: String,
    pub clock: SessionViewClock,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRing {
    pub view_id: String,
    pub label: String,
    pub due_at_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionUnreadable {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_turn_id: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionNote {
    pub message_id: String,
    pub text: String,
    pub accepted_at_ms: u64,
    pub delivery: SessionMessageDelivery,
    pub delivery_state: SessionMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<SessionMessageRetiredReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_turn_id: Option<String>,
    pub author: SessionNoteAuthor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionNoteAuthorKind {
    #[serde(rename = "owner")]
    Owner,
    #[serde(rename = "grant")]
    Grant,
    #[serde(rename = "agent")]
    Agent,
}
impl SessionNoteAuthorKind {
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
pub struct SessionNoteAuthor {
    pub kind: SessionNoteAuthorKind,
    pub surface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentSource>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionHandoff {
    pub handoff_id: String,
    pub kind: String,
    pub at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<SessionHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<SessionHandoffAgent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<Vec<SessionCarriedTurn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_turns: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionHandoffAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCarriedTurn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<SessionAgentSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsAddNoteParams {
    pub session_id: String,
    pub request_id: String,
    pub text: String,
    pub delivery: SessionMessageDelivery,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionMessageReceipt {
    pub request_id: String,
    pub message_id: String,
    pub accepted_at_ms: u64,
    pub delivery_state: SessionMessageState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<SessionMessageRetiredReason>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetNoteParams {
    pub session_id: String,
    pub of_request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetNoteResult {
    pub found: bool,
    pub of_request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_state: Option<SessionMessageState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_reason: Option<SessionMessageRetiredReason>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PermissionRuleReach {
    #[serde(rename = "tool")]
    Tool,
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "changes")]
    Changes,
    #[serde(rename = "site")]
    Site,
}
impl PermissionRuleReach {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Command => "command",
            Self::Reading => "reading",
            Self::Changes => "changes",
            Self::Site => "site",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRule {
    pub rule_id: String,
    pub revision: String,
    pub workspace: String,
    pub source: String,
    pub tool: String,
    pub reach: PermissionRuleReach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub effect: PermissionRuleEffect,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRulesListParams {
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRulesListResult {
    pub request_id: String,
    pub items: Vec<PermissionRule>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRulesRevokeParams {
    pub request_id: String,
    pub rule_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionRulesRevokeResult {
    pub request_id: String,
    pub applied: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PermissionReviewNotice {
    pub session_id: String,
    pub turn_id: String,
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
pub enum SessionEventKind {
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
impl SessionEventKind {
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
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionEvent {
    pub id: String,
    pub kind: SessionEventKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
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
pub struct SessionsFollowParams {
    pub follow_id: FollowId,
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<FollowPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<SessionEventKind>>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetModelParams {
    pub session_id: String,
    pub request_id: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsStartFreshParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetSetupParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsAnswerSetupParams {
    pub session_id: String,
    pub request_id: String,
    pub commands: Vec<String>,
    pub allows: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsRetrySetupParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsCloseSetupParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionWorktreeSetupState {
    #[serde(rename = "asks")]
    Asks,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
}
impl SessionWorktreeSetupState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asks => "asks",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionWorktreeSetupCause {
    #[serde(rename = "tool_missing")]
    ToolMissing,
    #[serde(rename = "lock_file_old")]
    LockFileOld,
    #[serde(rename = "no_network")]
    NoNetwork,
    #[serde(rename = "disk_full")]
    DiskFull,
    #[serde(rename = "took_too_long")]
    TookTooLong,
    #[serde(rename = "nessa_stopped")]
    NessaStopped,
    #[serde(rename = "unknown")]
    Unknown,
}
impl SessionWorktreeSetupCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ToolMissing => "tool_missing",
            Self::LockFileOld => "lock_file_old",
            Self::NoNetwork => "no_network",
            Self::DiskFull => "disk_full",
            Self::TookTooLong => "took_too_long",
            Self::NessaStopped => "nessa_stopped",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWorktreeSetup {
    pub state: SessionWorktreeSetupState,
    pub commands: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<SessionWorktreeSetupCause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetSetupResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<SessionWorktreeSetup>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionWorktreeSetupOutcome {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "nothing_to_ask")]
    NothingToAsk,
    #[serde(rename = "other_commands")]
    OtherCommands,
    #[serde(rename = "not_failed")]
    NotFailed,
    #[serde(rename = "turned_off")]
    TurnedOff,
}
impl SessionWorktreeSetupOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NothingToAsk => "nothing_to_ask",
            Self::OtherCommands => "other_commands",
            Self::NotFailed => "not_failed",
            Self::TurnedOff => "turned_off",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetupResult {
    pub request_id: String,
    pub outcome: SessionWorktreeSetupOutcome,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetWorkParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsAddWorkParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsUndoWorkParams {
    pub session_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWorkStanding {
    pub into: String,
    pub can_add: bool,
    pub can_undo: bool,
    pub combining: bool,
    pub unsolved: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetWorkResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<SessionWorkStanding>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SessionWorkOutcome {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "nothing_new")]
    NothingNew,
    #[serde(rename = "nothing_to_undo")]
    NothingToUndo,
    #[serde(rename = "no_worktree")]
    NoWorktree,
    #[serde(rename = "other_repository")]
    OtherRepository,
    #[serde(rename = "worktree_unfinished")]
    WorktreeUnfinished,
    #[serde(rename = "worktree_unreadable")]
    WorktreeUnreadable,
    #[serde(rename = "worktree_on_other_branch")]
    WorktreeOnOtherBranch,
    #[serde(rename = "conflict")]
    Conflict,
    #[serde(rename = "combining")]
    Combining,
    #[serde(rename = "open_edits")]
    OpenEdits,
    #[serde(rename = "branch_gone")]
    BranchGone,
    #[serde(rename = "branch_in_use")]
    BranchInUse,
    #[serde(rename = "branch_moving")]
    BranchMoving,
    #[serde(rename = "project_unfinished")]
    ProjectUnfinished,
    #[serde(rename = "being_set_up")]
    BeingSetUp,
}
impl SessionWorkOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::NothingNew => "nothing_new",
            Self::NothingToUndo => "nothing_to_undo",
            Self::NoWorktree => "no_worktree",
            Self::OtherRepository => "other_repository",
            Self::WorktreeUnfinished => "worktree_unfinished",
            Self::WorktreeUnreadable => "worktree_unreadable",
            Self::WorktreeOnOtherBranch => "worktree_on_other_branch",
            Self::Conflict => "conflict",
            Self::Combining => "combining",
            Self::OpenEdits => "open_edits",
            Self::BranchGone => "branch_gone",
            Self::BranchInUse => "branch_in_use",
            Self::BranchMoving => "branch_moving",
            Self::ProjectUnfinished => "project_unfinished",
            Self::BeingSetUp => "being_set_up",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsWorkResult {
    pub request_id: String,
    pub outcome: SessionWorkOutcome,
    pub files: Vec<String>,
    pub truncated: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetAgentParams {
    pub session_id: String,
    pub request_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsForkParams {
    pub session_id: String,
    pub request_id: String,
    pub source_session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetModelResult {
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
pub struct Project {
    pub owner: WorkOwner,
    pub project_id: String,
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
    pub coordinator_session_id: Option<String>,
    pub coordinator_on: bool,
    pub own_branches: bool,
    pub place: ProjectPlace,
    #[serde(deserialize_with = "Option::deserialize")]
    pub twin_of: Option<ProjectTwinOf>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectTwin {
    pub r#box: String,
    pub project: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectPlace {
    pub revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home_box: Option<String>,
    pub twins: Vec<ProjectTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectTwinOf {
    pub gateway: String,
    pub project: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsCreateParams {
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
    pub twin_of: Option<ProjectTwinOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<WorkOwner>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsCreateResult {
    pub project: Project,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issues: Option<IssueSourceView>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetCoordinatorParams {
    pub request_id: String,
    pub project_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetCoordinatorResult {
    pub project: Project,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetOwnBranchesParams {
    pub request_id: String,
    pub project_id: String,
    pub on: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetOwnBranchesResult {
    pub project: Project,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetDefaultsParams {
    pub request_id: String,
    pub project_id: String,
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetDefaultsResult {
    pub project: Project,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetHomeParams {
    pub request_id: String,
    pub project_id: String,
    pub if_revision: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub home: Option<ProjectTwin>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsSetHomeResult {
    pub project: Project,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsPackFolderParams {
    pub request_id: String,
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectFolderPack {
    pub size: u64,
    pub digest: String,
    pub history: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsPackFolderResult {
    pub pack: ProjectFolderPack,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsReadFolderPackParams {
    pub project_id: String,
    pub digest: String,
    pub offset: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsReadFolderPackResult {
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsGetIconParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectIcon {
    pub media_type: String,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsGetIconResult {
    #[serde(deserialize_with = "Option::deserialize")]
    pub icon: Option<ProjectIcon>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsWriteFolderPackParams {
    pub request_id: String,
    pub project_id: String,
    pub digest: String,
    pub size: u64,
    pub offset: u64,
    pub data: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsWriteFolderPackResult {
    pub received: u64,
    pub seeded: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsListResult {
    pub items: Vec<Project>,
    pub complete: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetWebhookCursorParams {
    pub session_id: String,
    pub credential_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_source_head: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsResetWebhookCursorParams {
    pub session_id: String,
    pub credential_id: String,
    pub request_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsGetWebhookCursorResult {
    pub scope: RecordScope,
    pub position: String,
    pub reset_required: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_source_head: Option<SessionsGetRecordsHeadResult>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsResetWebhookCursorResult {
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
pub struct VoiceSetKeyParams {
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
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<VoiceCallPlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_tools: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallLeaseParams {
    pub grant_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceRenewCallResult {
    pub expires_at_ms: u64,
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
    #[serde(rename = "read_session")]
    ReadSession,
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
    #[serde(rename = "end_call")]
    EndCall,
    #[serde(rename = "open_browser_tab")]
    OpenBrowserTab,
    #[serde(rename = "open_place")]
    OpenPlace,
}
impl VoiceToolName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SendToAgent => "send_to_agent",
            Self::StopAgent => "stop_agent",
            Self::ReadSession => "read_session",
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
            Self::EndCall => "end_call",
            Self::OpenBrowserTab => "open_browser_tab",
            Self::OpenPlace => "open_place",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoicePlace {
    #[serde(rename = "tasks")]
    Tasks,
    #[serde(rename = "projects")]
    Projects,
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "devices")]
    Devices,
    #[serde(rename = "settings")]
    Settings,
}
impl VoicePlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tasks => "tasks",
            Self::Projects => "projects",
            Self::Library => "library",
            Self::Devices => "devices",
            Self::Settings => "settings",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceReadTool {
    #[serde(rename = "read_session")]
    ReadSession,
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
            Self::ReadSession => "read_session",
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
pub struct VoiceCallToolParams {
    pub grant_id: String,
    pub ask_id: String,
    pub tool: VoiceReadTool,
    pub arguments: VoiceReadArguments,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceCallToolResult {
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
    pub expires_at_ms: u64,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_expires_at_ms: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum VoiceErrorCode {
    #[serde(rename = "not_supported")]
    NotSupported,
    #[serde(rename = "voice_key_missing")]
    VoiceKeyMissing,
    #[serde(rename = "voice_key_rejected")]
    VoiceKeyRejected,
    #[serde(rename = "voice_unreachable")]
    VoiceUnreachable,
    #[serde(rename = "unavailable")]
    Unavailable,
    #[serde(rename = "audit_unavailable")]
    AuditUnavailable,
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
            Self::NotSupported => "not_supported",
            Self::VoiceKeyMissing => "voice_key_missing",
            Self::VoiceKeyRejected => "voice_key_rejected",
            Self::VoiceUnreachable => "voice_unreachable",
            Self::Unavailable => "unavailable",
            Self::AuditUnavailable => "audit_unavailable",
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
    #[serde(rename = "session")]
    Session,
}
impl ReplyStyleRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coordinator => "coordinator",
            Self::Session => "session",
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
    pub session: Option<ReplyStyleChoice>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStylesGetParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_id: Option<String>,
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
pub struct ReplyStylesSetParams {
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_id: Option<String>,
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
    pub project_id: Option<String>,
    pub nessa: ReplyStyleRoles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ReplyStyleRoles>,
    pub effective: ReplyStyleEffective,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyStyleEffective {
    pub coordinator: ReplyStyleChoice,
    pub session: ReplyStyleChoice,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WorkStep {
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "plan_review")]
    PlanReview,
    #[serde(rename = "work")]
    Work,
    #[serde(rename = "work_review")]
    WorkReview,
    #[serde(rename = "docs")]
    Docs,
}
impl WorkStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::PlanReview => "plan_review",
            Self::Work => "work",
            Self::WorkReview => "work_review",
            Self::Docs => "docs",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepPick {
    pub agent: String,
    pub model: String,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub effort: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgentsGetParams {
    pub project_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgentsSetParams {
    pub request_id: String,
    pub project_id: String,
    pub steps: Vec<WorkStep>,
    #[serde(
        default,
        deserialize_with = "nessa_product_values::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub pick: Option<StepPick>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgent {
    pub step: WorkStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<StepPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked: Option<StepPick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<StepPick>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepAgents {
    pub project_id: String,
    pub steps: Vec<StepAgent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionBudgetExhausted {
    pub scope: String,
    pub period: BudgetPeriod,
    pub period_end_ms: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsResetSandboxParams {
    pub session_id: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_lease: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsResetSandboxResult {
    pub request_id: String,
    pub sandbox: SessionSandbox,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSandbox {
    pub state: String,
    pub generation: u64,
    pub since_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_budget_ms: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetProfileParams {
    pub session_id: String,
    pub request_id: String,
    pub profile_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_unbound: Option<bool>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionTurnFacts {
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
pub struct SessionExpectedSelection {
    pub agent: String,
    pub model: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionsSetAgentResult {
    pub request_id: String,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_mode: Option<ApprovalMode>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPromptUsage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_used_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_size_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_amount: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_currency: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardStandingState {
    #[serde(rename = "working")]
    Working,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "ready")]
    Ready,
    #[serde(rename = "needs_ok")]
    NeedsOk,
    #[serde(rename = "needs_answer")]
    NeedsAnswer,
    #[serde(rename = "stuck")]
    Stuck,
}
impl ScorecardStandingState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Stopped => "stopped",
            Self::Ready => "ready",
            Self::NeedsOk => "needs_ok",
            Self::NeedsAnswer => "needs_answer",
            Self::Stuck => "stuck",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardStanding {
    pub state: ScorecardStandingState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_pushed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still_failing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_times: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardTestsState {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failing")]
    Failing,
    #[serde(rename = "not_run")]
    NotRun,
}
impl ScorecardTestsState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failing => "failing",
            Self::NotRun => "not_run",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardTestsStand {
    pub state: ScorecardTestsState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardChanges {
    pub additions: u64,
    pub deletions: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardRulesSummary {
    pub corrected: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardLongestWait {
    pub ms: u64,
    pub on: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardTimeSpent {
    pub total_ms: u64,
    pub waited_on_you_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest_wait: Option<ScorecardLongestWait>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardGetOverviewParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardOverview {
    pub standing: ScorecardStanding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<ScorecardTestsStand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<ScorecardChanges>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<ScorecardRulesSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steers: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_micros: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<ScorecardTimeSpent>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSpot {
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolGroupKind {
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "search")]
    Search,
    #[serde(rename = "other")]
    Other,
}
impl ScorecardToolGroupKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Edit => "edit",
            Self::Read => "read",
            Self::Search => "search",
            Self::Other => "other",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolFailure {
    #[serde(rename = "exit_code")]
    ExitCode,
    #[serde(rename = "timed_out")]
    TimedOut,
    #[serde(rename = "refused_by_rule")]
    RefusedByRule,
    #[serde(rename = "connection")]
    Connection,
    #[serde(rename = "agent_error")]
    AgentError,
}
impl ScorecardToolFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ExitCode => "exit_code",
            Self::TimedOut => "timed_out",
            Self::RefusedByRule => "refused_by_rule",
            Self::Connection => "connection",
            Self::AgentError => "agent_error",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolRunState {
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "not_run")]
    NotRun,
}
impl ScorecardToolRunState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::NotRun => "not_run",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolNotRunBy {
    #[serde(rename = "you")]
    You,
    #[serde(rename = "stop")]
    Stop,
}
impl ScorecardToolNotRunBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Stop => "stop",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolRunEnd {
    pub state: ScorecardToolRunState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<ScorecardToolFailure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ScorecardToolNotRunBy>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolRun {
    pub id: String,
    pub turn: u64,
    pub turn_text: String,
    pub spot: ScorecardSpot,
    pub end: ScorecardToolRunEnd,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolGroup {
    pub key: String,
    pub kind: ScorecardToolGroupKind,
    pub target: String,
    pub runs: u64,
    pub failures: u64,
    pub is_failing: bool,
    pub latest: ScorecardToolRun,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolSectionId {
    #[serde(rename = "failing")]
    Failing,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "look")]
    Look,
    #[serde(rename = "other")]
    Other,
}
impl ScorecardToolSectionId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failing => "failing",
            Self::Failed => "failed",
            Self::Command => "command",
            Self::Edit => "edit",
            Self::Look => "look",
            Self::Other => "other",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolGroupPart {
    pub items: Vec<ScorecardToolGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolSection {
    pub id: ScorecardToolSectionId,
    pub count: u64,
    pub groups: ScorecardToolGroupPart,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardToolShow {
    #[serde(rename = "everything")]
    Everything,
    #[serde(rename = "look")]
    Look,
    #[serde(rename = "edit")]
    Edit,
    #[serde(rename = "command")]
    Command,
    #[serde(rename = "failed")]
    Failed,
}
impl ScorecardToolShow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everything => "everything",
            Self::Look => "look",
            Self::Edit => "edit",
            Self::Command => "command",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardToolAsk {
    pub find: String,
    pub show: ScorecardToolShow,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListToolsParams {
    pub session_id: String,
    pub ask: ScorecardToolAsk,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListToolsResult {
    pub items: Vec<ScorecardToolSection>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreToolsParams {
    pub session_id: String,
    pub ask: ScorecardToolAsk,
    pub section: ScorecardToolSectionId,
    pub after: String,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreToolsResult {
    pub items: Vec<ScorecardToolGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListRunsParams {
    pub session_id: String,
    pub group_key: String,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListRunsResult {
    pub items: Vec<ScorecardToolRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreRunsParams {
    pub session_id: String,
    pub group_key: String,
    pub after: String,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreRunsResult {
    pub items: Vec<ScorecardToolRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardRuleState {
    #[serde(rename = "corrected")]
    Corrected,
    #[serde(rename = "followed")]
    Followed,
    #[serde(rename = "not_used")]
    NotUsed,
    #[serde(rename = "told")]
    Told,
}
impl ScorecardRuleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Corrected => "corrected",
            Self::Followed => "followed",
            Self::NotUsed => "not_used",
            Self::Told => "told",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardRuleUse {
    pub id: String,
    pub turn: u64,
    pub note: String,
    pub spot: ScorecardSpot,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardRule {
    pub id: String,
    pub rev: u64,
    pub text: String,
    pub state: ScorecardRuleState,
    pub uses: Vec<ScorecardRuleUse>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListRulesParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListRulesResult {
    pub items: Vec<ScorecardRule>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardSteerKind {
    #[serde(rename = "steered")]
    Steered,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "other_answer")]
    OtherAnswer,
    #[serde(rename = "changed_plan")]
    ChangedPlan,
    #[serde(rename = "undone")]
    Undone,
}
impl ScorecardSteerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Steered => "steered",
            Self::Stopped => "stopped",
            Self::Refused => "refused",
            Self::OtherAnswer => "other_answer",
            Self::ChangedPlan => "changed_plan",
            Self::Undone => "undone",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardSteerKindFilter {
    #[serde(rename = "any")]
    Any,
    #[serde(rename = "steered")]
    Steered,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "other_answer")]
    OtherAnswer,
    #[serde(rename = "changed_plan")]
    ChangedPlan,
    #[serde(rename = "undone")]
    Undone,
}
impl ScorecardSteerKindFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Steered => "steered",
            Self::Stopped => "stopped",
            Self::Refused => "refused",
            Self::OtherAnswer => "other_answer",
            Self::ChangedPlan => "changed_plan",
            Self::Undone => "undone",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardSteerOriginKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "grant")]
    Grant,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "workflow")]
    Workflow,
    #[serde(rename = "event")]
    Event,
    #[serde(rename = "decision_helper")]
    DecisionHelper,
    #[serde(rename = "auto_pick")]
    AutoPick,
    #[serde(rename = "app")]
    App,
    #[serde(rename = "plugin")]
    Plugin,
    #[serde(rename = "nudge")]
    Nudge,
    #[serde(rename = "internal")]
    Internal,
}
impl ScorecardSteerOriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Grant => "grant",
            Self::Agent => "agent",
            Self::Workflow => "workflow",
            Self::Event => "event",
            Self::DecisionHelper => "decision_helper",
            Self::AutoPick => "auto_pick",
            Self::App => "app",
            Self::Plugin => "plugin",
            Self::Nudge => "nudge",
            Self::Internal => "internal",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardSteerOriginFilter {
    #[serde(rename = "any")]
    Any,
    #[serde(rename = "human")]
    Human,
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "grant")]
    Grant,
    #[serde(rename = "agent")]
    Agent,
    #[serde(rename = "workflow")]
    Workflow,
    #[serde(rename = "event")]
    Event,
    #[serde(rename = "decision_helper")]
    DecisionHelper,
    #[serde(rename = "auto_pick")]
    AutoPick,
    #[serde(rename = "app")]
    App,
    #[serde(rename = "plugin")]
    Plugin,
    #[serde(rename = "nudge")]
    Nudge,
    #[serde(rename = "internal")]
    Internal,
}
impl ScorecardSteerOriginFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Human => "human",
            Self::Person => "person",
            Self::Grant => "grant",
            Self::Agent => "agent",
            Self::Workflow => "workflow",
            Self::Event => "event",
            Self::DecisionHelper => "decision_helper",
            Self::AutoPick => "auto_pick",
            Self::App => "app",
            Self::Plugin => "plugin",
            Self::Nudge => "nudge",
            Self::Internal => "internal",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSteerOrigin {
    pub kind: ScorecardSteerOriginKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSteer {
    pub id: String,
    pub kind: ScorecardSteerKind,
    pub origin: ScorecardSteerOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    pub at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_at_ms: Option<u64>,
    pub session_title: String,
    pub before: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ScorecardSteerPlace {
    #[serde(rename = "session")]
    Session,
    #[serde(rename = "project")]
    Project,
    #[serde(rename = "everywhere")]
    Everywhere,
}
impl ScorecardSteerPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Project => "project",
            Self::Everywhere => "everywhere",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSteerAsk {
    pub place: ScorecardSteerPlace,
    pub kind: ScorecardSteerKindFilter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u64>,
    pub is_unsent_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<ScorecardSteerOriginFilter>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListSteersParams {
    pub session_id: String,
    pub ask: ScorecardSteerAsk,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListSteersResult {
    pub items: Vec<ScorecardSteer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreSteersParams {
    pub session_id: String,
    pub ask: ScorecardSteerAsk,
    pub after: String,
    pub limit: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardListMoreSteersResult {
    pub items: Vec<ScorecardSteer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSendSteersParams {
    pub session_id: String,
    pub request_id: String,
    pub steer_ids: Vec<String>,
    pub prompt: String,
    pub agent_id: String,
    pub place: ScorecardSteerPlace,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScorecardSendSteersResult {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsMarkSteersEvaluatedParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub request_id: String,
    pub steer_ids: Vec<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectsMarkSteersEvaluatedResult {
    pub marked: u64,
}
