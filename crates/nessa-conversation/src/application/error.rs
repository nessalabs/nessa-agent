use super::StopFault;
use crate::domain::ConversationRefusal;
use nessa_agent_engine::handles::{
    EvidenceFault, InputRefusal, QueueError, RecoveryError, ReviewError, SendError, StartFault,
    StopError,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::{
    commands::{CreationFailure, CreationStorageError},
    sessions::StorageError,
};
use nessa_conversation_core::project_rules::RuleState;
use nessa_product_values::shapes::SessionErrorCode;
use std::{error::Error, fmt, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleBasisRefusal {
    pub rule_id: String,
    pub cited_rev: u64,
    pub current_state: Option<RuleState>,
    pub current_rev: Option<u64>,
    pub current_text: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryRefusal {
    FolderNotFound,
    FolderLoop,
    Full,
    OtherOwner,
    KindChanged,
}

#[derive(Clone, Debug)]
pub enum ConversationError {
    InvalidInput,
    ImagesUnsupported,
    AttachmentNotFound,
    ArtifactNotFound,
    MethodUnavailable,
    StaleVersion,
    ReplaceRequired,
    EditNotFound,
    EditAmbiguous,
    NotADocument,
    VersionCap,
    Quota,
    OutputsFull,
    Library(LibraryRefusal),
    CommentTargetGone,
    CommentsFull,
    CommentRateLimited,
    AttachmentRelease(Box<ConversationError>),
    AttachmentCleanup {
        storage_failures: usize,
        audit_failures: usize,
    },
    CloseIncomplete {
        agent: Box<ConversationError>,
        release: Box<ConversationError>,
    },
    NotFound,
    DeferredSourceUnavailable,
    DeferredSourceChanged,
    Deleted,
    ShareTargetNotPaired,
    CapabilitiesRefused {
        policies: Vec<String>,
    },
    ShareGrantChanged,
    OrgLinkStale,
    IdempotencyConflict,
    MessageQuotaExceeded,
    DrivePolicyUnenforceable,
    Revoked,
    RevokedAfterSave,
    UnavailableAfterSave,
    DeletionIncomplete(Box<DeletionFailures>),
    SavedStart(super::SavedStartProblem),
    AgentNotConfigured,
    ChannelNotFound,
    ProfileRequired,
    ProfileNotUsable,
    ModelAccountMissing,
    OwnerRequired,
    AgentUnsupported,
    AgentUnavailable,
    LeaseRefused(nessa_agent_domain::agent_execution::leases::LeaseRefusal),
    LeaseUnreadable,
    EnvironmentNotConfigured,
    PlacementUnreadable,
    ModelUnavailable,
    ModelNotOfferedByProvider,
    ApprovalModeUnavailable,
    RequestConflict,
    ChildCreationRefused(Box<ConversationError>),
    TurnRunning,
    SandboxResetDenied,
    RevisionChanged,
    AskChanged,
    ViewChanged,
    ScorecardMoved,
    AskNotSettled,
    ExplainWindowExpired,
    RuleNotFound,
    RuleStale,
    StaleRuleBasis(RuleBasisRefusal),
    RuleLimitReached,
    RuleQuestionNotAllowed,
    AskNotReturned,
    SelectionChanged,
    SelectionNotApplied {
        code: SessionErrorCode,
    },
    ModelChangeNotApplied,
    ModelChangeUncertain,
    ApprovalModeNotApplied,
    ApprovalModeUncertain,
    Capacity,
    ThreadLimit,
    PlaceRefused(super::PlaceRefused),
    BaseRefused(super::BaseRefused),
    AccessAboveCaller,
    WaitsForPerson,
    OwnWordsOnly,
    PrincipalLimitReached,
    PrincipalFenced,
    Unavailable,
    Metadata,
    CatalogueIdentityChanged,
    CatalogueInvalidRequest,
    Audit,
    AdmissionEvidence(EvidenceFault),
    Retirement(Vec<(String, StopFault)>),
    RetirementAdmission {
        cleanup_error: Option<Box<ConversationError>>,
    },
    AgentKept(StopFault),
    Closed,
    IdTaken,
    Unresolved,
    Refused(InputRefusal),
    Start(StartFault),
    Send(Arc<SendError>),
    Stop(StopError),
    Queue(QueueError),
    Recovery(Arc<RecoveryError>),
    PermissionAnswer(ReviewError),
    Review(ReviewError),
    Storage(StorageError),
    McpApp(super::mcp_apps::McpAppError),
    AfterItBegan(Box<ConversationError>),
}
impl ConversationError {
    pub fn not_started(error: &AgentError) -> Self {
        Self::Start(StartFault::from(error))
    }

    pub(crate) fn refuses_selection_here(&self) -> bool {
        matches!(
            self,
            Self::EnvironmentNotConfigured
                | Self::PlaceRefused(_)
                | Self::AgentNotConfigured
                | Self::AgentUnavailable
                | Self::ModelUnavailable
                | Self::ModelNotOfferedByProvider
                | Self::ApprovalModeUnavailable
        )
    }
}
impl fmt::Display for ConversationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "conversation service: {self:?}")
    }
}
impl Error for ConversationError {}
impl From<ConversationRefusal> for ConversationError {
    fn from(refusal: ConversationRefusal) -> Self {
        match refusal {
            ConversationRefusal::NotFound => Self::NotFound,
            ConversationRefusal::Deleted => Self::Deleted,
            ConversationRefusal::Unavailable => Self::Metadata,
        }
    }
}
impl From<SendError> for ConversationError {
    fn from(error: SendError) -> Self {
        match error {
            SendError::Closed | SendError::Recovering | SendError::NeedsClose => Self::Closed,
            SendError::HostRefused => Self::RevokedAfterSave,
            SendError::HostUnavailable => Self::UnavailableAfterSave,
            SendError::IdTaken => Self::IdTaken,
            SendError::Unresolved => Self::Unresolved,
            SendError::Refused(InputRefusal::AccessChanged) => Self::ApprovalModeNotApplied,
            SendError::Refused(InputRefusal::ViewChanged) => Self::ViewChanged,
            SendError::Refused(why) => Self::Refused(why),
            SendError::NotReady(why) => Self::Start(why),
            SendError::Unrecorded { missing, .. } => Self::AdmissionEvidence(missing),
            error => Self::Send(Arc::new(error)),
        }
    }
}
impl From<RecoveryError> for ConversationError {
    fn from(error: RecoveryError) -> Self {
        match error {
            RecoveryError::Closed => Self::Closed,
            RecoveryError::NotReady(why) => Self::Start(why),
            RecoveryError::Refused(InputRefusal::AccessChanged) => Self::ApprovalModeNotApplied,
            RecoveryError::Refused(why) => Self::Refused(why),
            error => Self::Recovery(Arc::new(error)),
        }
    }
}
impl From<StopError> for ConversationError {
    fn from(error: StopError) -> Self {
        match error {
            StopError::Closed => Self::Closed,
            error => Self::Stop(error),
        }
    }
}
impl From<QueueError> for ConversationError {
    fn from(error: QueueError) -> Self {
        match error {
            QueueError::Closed => Self::Closed,
            error => Self::Queue(error),
        }
    }
}
impl From<CreationFailure<ConversationError>> for ConversationError {
    fn from(failure: CreationFailure<ConversationError>) -> Self {
        match failure {
            CreationFailure::Target(error) => error,
            CreationFailure::Conflict => Self::IdTaken,
            CreationFailure::Interrupted(_) => Self::Unresolved,
            CreationFailure::Storage(CreationStorageError::Storage(error)) => Self::Storage(error),
            CreationFailure::Storage(_) | CreationFailure::TaskFault(_) => Self::Unavailable,
        }
    }
}
impl From<StorageError> for ConversationError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopFailure {
    OverBudget,
    Failed(StopFault),
}

#[derive(Clone, Debug, Default)]
pub struct DeletionFailures {
    pub background_tasks: Option<super::background_tasks::BackgroundTaskError>,
    pub services: Option<ConversationError>,
    pub stop: Option<StopFailure>,
    pub history: Option<ConversationError>,
    pub history_leased_elsewhere: bool,
    pub provider: Option<ConversationError>,
    pub no_agent_slot: bool,
    pub audit: Option<ConversationError>,
    pub attachments: Option<ConversationError>,
    pub summary: Option<ConversationError>,
    pub schedule: Option<ConversationError>,
    pub side_chats: Option<ConversationError>,
    pub artifacts: Option<ConversationError>,
    pub tombstone: Option<ConversationError>,
    pub interrupted: bool,
    pub another_attempt: bool,
}
impl DeletionFailures {
    pub fn is_empty(&self) -> bool {
        self.stop.is_none()
            && self.background_tasks.is_none()
            && self.services.is_none()
            && self.history.is_none()
            && !self.history_leased_elsewhere
            && self.provider.is_none()
            && !self.no_agent_slot
            && self.audit.is_none()
            && self.attachments.is_none()
            && self.summary.is_none()
            && self.schedule.is_none()
            && self.side_chats.is_none()
            && self.artifacts.is_none()
            && self.tombstone.is_none()
            && !self.interrupted
            && !self.another_attempt
    }
}
