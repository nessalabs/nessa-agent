mod chat_ports;
mod companions;
mod creating;
mod ending;
mod lent_tools;
mod moving;
mod publishing;
pub(super) mod reading;
mod records;
mod reviewing;
mod sending;
mod sharing;
pub(super) mod tools;
mod wiring;
use self::records::SelectionHeld;
use super::background_tasks::BackgroundTarget;
use super::metadata_target::load_conversation;
use super::session_key::conversation_session;
use super::AskedOf;
use super::{
    app_reviews::{AppReviews, ReviewAnswerer, Taken},
    drive_tools::{AdmittedPolicies, DriveTools},
    environment::{confirmed_despite, AgentEnd, LiveLease},
    live_changes::LiveChanges,
    mcp_apps::{McpAppError, McpAppInitiator, McpAppRef},
    placement::Environments,
    provider_sessions::ProviderSessionErasers,
    retries::{Claim, DeletionRetries, Waiting},
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, ConversationAttachments, ConversationCreationAudit,
    ConversationDeletionAudit, ConversationError, ConversationFileLinkAudit, ConversationListing,
    ConversationModeAudit, ConversationModeRequest, ConversationModeRequestState,
    ConversationRepository, ConversationSummaries, ConversationTurnOriginAudit, DeletionFailures,
    ListedConversation, OwnerAccess, PairedAccess, PairedParty, Reader, RuntimeReadiness,
    StopFailure, StopFault, SubmittedMessage,
};
use crate::application::ConversationAgentSwitch;
use crate::domain::{Conversation, ConversationDeletion, ToolSource};
pub use chat_ports::{APP_ARTIFACT_READS, OWNER_ARTIFACT_READ, SHARE_READ};
use creating::opening_resources::OpeningResources;
pub use creating::owned_threads::CREATE_STEP;
pub use creating::reply_styles::{PinnedStart, ReplyStyleStore};
pub use creating::step_agents::{StartableAgents, StepAgentStore};
use futures_util::FutureExt;
pub use moving::arriving::Arrival;
pub use moving::channels::{
    AgentBrief, AgentPlace, ChannelError, ChannelFolders, ChannelListing, ChannelStore,
    CopyRefusal, FolderPack, FolderRefusal, HomeBoxHold, HomeBoxes, PlaceWrite, PlacedChannel,
    SeedChunk, SeedState,
};
pub use moving::group_owners::{
    ChannelWork, ChannelWorkStore, ChannelWorkStores, OwnerTransferred, TransferredWork,
};
pub use moving::leaving::NotLeft;
use nessa_agent_domain::agent_execution::permissions::{PendingQuestion, PendingReview};
use nessa_agent_domain::agent_execution::{
    executions::{AgentSource, ExecutionId, Initiation, Initiator, InvocationStage},
    leases::{LeaseCleanup, LeaseEndCause, SandboxProfiles},
    prompts::{McpAppSource, MessageSender},
};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_engine::handles::{
    Agent, Applied, EvidenceFault, Permission, Phase, ProviderFault, Question, Review, StartFault,
};
use nessa_agent_ports::agent_execution::{
    commands::CreationTaskFault,
    executions::{ExecutionAudit, ExecutionUpdate},
    permissions::{ActionContext, PermissionRules},
    providers::{AgentProvider, ApprovalMode as ProviderApprovalMode, ProviderIdentity},
    sessions::{InvocationRecord, MessageCommitClock, SessionSnapshot, SessionStorage},
};
use nessa_auth_ports::{
    application::{owner_moves::OwnerMoves, ports::Clock},
    domain::{AppNamespace, AuthContext, GroupId, OrganizationId, Owner, OwnerRef, PrincipalId},
};
use nessa_conversation_core::ConversationId;
use nessa_product_values::limits::MAX_MCP_MESSAGE_BYTES;
use nessa_projection::{
    agent_review, question_entry, review_entry, McpToolUis, NoMcpToolUis, Projection,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::{
    ConversationAgentExit, ConversationAttachmentEvidenceFailure,
    ConversationAttachmentEvidenceFailureCode, ConversationDisposition, ConversationLifecycle,
    ConversationLifecyclePhase, ConversationListEntry, ConversationObservationCursor,
    ConversationQuestionEntry, ConversationReviewEntry, ConversationReviewKind,
    ConversationStartupFailure, ConversationStartupFailureCode, ListedPlan, SubmissionReceipt,
};
use nessa_types::agents::AgentId;
use nessa_types::app_identity::ExtensionAppId;
pub use publishing::artifacts::{AppArtifactSave, ArtifactRevise, MAX_APP_ARTIFACT_BYTES};
pub use reading::changes::{ChangesFailure, ConversationChanges};
pub use reading::list_feed::{
    AwaitedReview, ChangePage, ListChange, ListChanges, ListScope, OpenRow,
};
pub use reading::project_folder::ProjectFolder;
pub use reading::project_view::{
    ProjectThread, ProjectThreads, ProjectThreadsAsked, MAX_PROJECT_THREADS,
};
pub use reviewing::decision_helper::{
    DecisionScreenInput, DecisionScreenOutcome, HelperNotesEditInput, HelperProposeRuleInput,
    DECISION_SCREEN_TOOL, HELPER_LIST_PROJECT_ARTIFACTS_TOOL, HELPER_NOTES_EDIT_TOOL,
    HELPER_PROPOSE_RULE_TOOL, HELPER_READ_CHAT_TOOL, HELPER_READ_PROJECT_ARTIFACT_TOOL,
    HELPER_READ_PROJECT_CONTEXT_TOOL, MAX_CHAT_READ_TURNS,
};
pub use reviewing::decision_log::{
    cut_decision_reason, fold_overview, is_against_recommendation, DecisionAgentGuess,
    DecisionDayBucket, DecisionExplainOutcome, DecisionLogEntry, DecisionLogPageResult,
    DecisionOverview, DecisionOverviewTotals, DecisionProjectSummary, DecisionRecentActor,
    DecisionRecentRow, DecisionRuleQuestionView, ProjectOverviewMeta, MAX_DECISION_TAUGHT_BYTES,
    MAX_LOG_LIMIT, MAX_OVERVIEW_PROJECTS, MAX_OVERVIEW_RECENT, OVERVIEW_DAYS,
};
#[cfg(test)]
pub(crate) use reviewing::decision_log::{
    MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS,
};
pub use reviewing::project_rules::{
    format_stale_rule_basis, rule_told_to_agent, DecisionExplainedEvent, DecisionHelperHook,
    ProjectRuleProposalView, ProjectRulesRead, RuleChangeNotice, RuleChangeOutcome,
    RuleChangeRequest, RuleConfirmedEvent, PROJECT_RULES_TOOL, RULE_QUESTION_CONFIRM_LABEL,
    RULE_QUESTION_DECLINE_LABEL, RULE_QUESTION_ONCE_LABEL,
};
pub use reviewing::voice_reads::{DecisionForCall, VoiceRead, VoiceReadAnswer, VoiceReadFailure};
pub use sending::host_notes::{HostNoteError, HostNoteGate, HostNoteVerdicts};
pub use sending::mutation::SubmittedCommand;
pub use sending::plans::PlanWriteError;
pub use sending::project_notices::{PersonMessage, ProjectNoticeStore, WaitingNotice};
pub use sending::scheduled_messages::FENCE_LEASE_MS;
pub use sending::scheduled_messages::{
    Continuation, HistoryGeneration, PlanToken, PreferenceCommandOutcome, PreferenceCommandReceipt,
    PreferenceReading, PreferenceUpdate, ReconcileRetry, RecordedPreference, ScheduleActor,
    ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SelectionChange, SelectionRequest, UnsettledEnable, UsageLimitSnapshot,
};
pub use sending::submission_settlement::SubmissionSettled;
#[cfg(any(test, feature = "test-support"))]
pub use sending::thread_reports::{report_outcomes_for_test, report_text_for_test};
pub use sending::thread_reports::{
    AwaitedTurn, PendingReport, ReportRegistration, ThreadReport, ThreadReportStore, ThreadTurn,
};
pub use sending::turn_origins::{
    ChainEnd, Device, TurnChain, TurnOrigin, TurnReading, EVENT_SURFACE_PREFIX, MAX_EARLIER_TURNS,
    MAX_TURN_HOPS, WORKFLOW_SURFACE_PREFIX,
};
pub use sending::turn_outcomes::TurnOutcomeWrite;
pub use sending::turn_standing::TurnStanding;
pub use sharing::principals::{PrincipalActivity, PrincipalAdmission, PrincipalUsage, Unfenced};
pub use sharing::resource_shares::{LinkOrgError, SharedWork};
pub use sharing::shared_chats::{SharedChats, MAX_SHARED_CHATS};
pub use sharing::shared_use::{CommandStanding, SharedRefusal, SharedUse};
pub use sharing::team_registry::{
    ConversationProfiles, ListedConnector, ListedProfile, ProfileTarget, RegistryApplied,
    RegistryCaller, TeamRegistryError,
};
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    mem,
    panic::AssertUnwindSafe,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};
pub use tools::agent_tools::{
    AccessRequestOutcome, ThreadStart, ACCESS_ABOVE_CALLER, ASK_OWNER_TOOL, CHANGE_BOOKMARKS_TOOL,
    EDIT_ARTIFACT_TOOL, LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, LIST_THREADS_TOOL,
    PLACE_REFUSED, POST_MESSAGE_TOOL, PUBLISH_FILE_TOOL, READ_ARTIFACT_TOOL, READ_BOOKMARKS_TOOL,
    READ_CHANGES_TOOL, READ_TURN_TOOL, REPLY_TO_ARTIFACT_COMMENT_TOOL, REQUEST_ACCESS_TOOL,
    SET_CHANGE_GUIDE_TOOL, UPDATE_PLAN_TOOL,
};
pub use tools::directory_tools::{
    DirectoryToolAnswer, DirectoryToolRequest, FolderGrantError, MAX_DIRECTORY_LIST_ENTRIES,
    MAX_DIRECTORY_READ_BYTES, MAX_DIRECTORY_WRITE_BYTES,
};
pub use tools::linked_folders::FolderUser;
pub use tools::project_messages::{MOST_TURNS_WITHOUT_PERSON, OWN_WORDS_ONLY, WAITS_FOR_PERSON};
pub use tools::terminals::{ConversationFolder, TerminalOrigin, TerminalPlace};
pub use tools::workspace_windows::{
    PaneConversation, WindowControlError, WindowControlled, WindowReading, WindowTarget,
    WINDOW_ANSWER_TIMEOUT,
};
pub use wiring::{
    BackgroundTasksWiring, BrowserActsWiring, BrowserReadsWiring, ChannelsWiring, ChatPartsBuilt,
    ChatPartsWiring, ConversationWiring, DirectoryAccessWiring, OwnershipWiring, SharedUseWiring,
    UnfinishedTurnsWiring,
};

use tokio::{
    sync::{watch, Mutex, Notify, OnceCell, OwnedMutexGuard, OwnedRwLockWriteGuard, RwLock},
    task::JoinHandle,
};

fn provider_approval_mode(mode: ConversationApprovalMode) -> ProviderApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ProviderApprovalMode::Ask,
        ConversationApprovalMode::Auto => ProviderApprovalMode::Auto,
        ConversationApprovalMode::Full => ProviderApprovalMode::Full,
    }
}

pub const MAX_LISTED_CONVERSATIONS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationDeletionBudgets {
    pub stop: Duration,
    pub history_lease: Duration,
}

const DELETION_ATTEMPTS: u32 = 3;
const RETIRING_AT_ONCE: usize = 64;
const DELETION_RETRY_DELAY: Duration = Duration::from_secs(1);

const MAX_AGENTS_ASKED_AT_ONCE: usize = 2;
const COMMITTED_HISTORY_READS: usize = 8;

/// Explicit initiator identity for audit evidence when acting on behalf of a conversation's owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerAuditInitiator {
    Person(PrincipalId),
    Group(GroupId),
    System,
}

impl OwnerAuditInitiator {
    pub fn of(record: &Conversation) -> Self {
        match record.owner().subject() {
            OwnerRef::Person(owner) => Self::Person(owner.clone()),
            OwnerRef::Group(group) => Self::Group(group.clone()),
        }
    }

    pub fn audit_principal(&self) -> Result<PrincipalId, ConversationError> {
        match self {
            Self::Person(person) => Ok(person.clone()),
            Self::Group(group) => PrincipalId::new(format!("group:{}", group.as_str()))
                .map_err(|_| ConversationError::InvalidInput),
            Self::System => {
                PrincipalId::new("system").map_err(|_| ConversationError::InvalidInput)
            }
        }
    }

    pub fn initiation_label(&self) -> &'static str {
        match self {
            Self::Person(_) => "owner",
            Self::Group(_) => "group",
            Self::System => "system",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationCaller {
    pub organization_id: OrganizationId,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub action_id: String,
    pub person: Option<PrincipalId>,
}
impl ConversationCaller {
    pub fn answerer(&self) -> &PrincipalId {
        self.person.as_ref().unwrap_or(&self.principal_id)
    }

    pub fn owner(&self) -> Owner {
        Owner::person(self.organization_id.clone(), self.principal_id.clone())
    }

    pub fn owner_of(
        record: &Conversation,
        surface: impl Into<String>,
        action: impl Into<String>,
    ) -> Result<Self, ConversationError> {
        let principal_id = OwnerAuditInitiator::of(record).audit_principal()?;
        Ok(Self {
            organization_id: record.organization().clone(),
            principal_id,
            surface_id: surface.into(),
            action_id: action.into(),
            person: None,
        })
    }

    pub fn actor(&self) -> Result<ActionContext, ConversationError> {
        Conversation::check_creator_context(&self.surface_id, &self.action_id)
            .map_err(|_| ConversationError::InvalidInput)?;
        ActionContext::new(
            self.principal_id.as_str(),
            &self.surface_id,
            &self.action_id,
        )
        .map_err(|_| ConversationError::InvalidInput)
    }

    fn acting_for(&self, initiator: &Initiator) -> Result<ActionContext, ConversationError> {
        let actor = self.actor()?;
        match initiator {
            Initiator::Shared(person) => {
                ActionContext::new(person.person(), &self.surface_id, &self.action_id)
                    .map_err(|_| ConversationError::InvalidInput)
            }
            _ => Ok(actor),
        }
    }
}
#[derive(Clone, Copy)]
pub enum RequestedAgent {
    Known(AgentId),
    Unknown,
}

#[derive(Default)]
pub struct RequestedConversation {
    pub agent: Option<RequestedAgent>,
    pub model: Option<String>,
    pub approval_mode: Option<ConversationApprovalMode>,
    pub effort: Option<EffortLevel>,
    pub environment: Option<String>,
    pub channel: Option<crate::domain::ChannelId>,
    pub begun_by: Option<PrincipalId>,
    pub fork: bool,
    pub side_of: Option<ConversationId>,
    pub base: Option<crate::application::Base>,
}

#[derive(Clone, Copy)]
pub struct ConversationLimits {
    pub max_conversations: usize,
    pub max_input_bytes: usize,
    pub park_after: Option<Duration>,
}
impl ConversationLimits {
    pub(super) fn past_input_bound(&self, text: &str) -> bool {
        text.len() > self.max_input_bytes
    }
}
impl Default for ConversationLimits {
    fn default() -> Self {
        Self {
            max_conversations: 32,
            max_input_bytes: 8192,
            park_after: None,
        }
    }
}

pub(super) fn blank_text(text: &str) -> bool {
    text.trim().is_empty()
}

#[derive(Clone)]
pub struct ConversationAgent {
    pub workspace: Option<String>,
    pub provider: Arc<dyn AgentProvider>,
    pub execution_audit: Arc<dyn ExecutionAudit>,
    pub reserved_output_tokens: u32,
    pub readiness: Option<Arc<dyn RuntimeReadiness>>,
    pub sandbox: SandboxProfiles,
}

pub type ConversationAgentFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<ConversationAgent>, ConversationError>> + Send + 'a>>;

pub trait ConversationAgentSource: Send + Sync {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_>;
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a>;
    fn resolve_in<'a>(
        &'a self,
        _agent: AgentId,
        _model: &'a str,
        _mode: ConversationApprovalMode,
        _place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn resolve_briefed<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        brief: &'a AgentBrief,
    ) -> ConversationAgentFuture<'a> {
        match &brief.place {
            None => self.resolve_for(agent, model, mode),
            Some(place) => self.resolve_in(agent, model, mode, place),
        }
    }
    fn offers(&self, _agent: AgentId) -> bool {
        false
    }
    fn admit_model<'a>(
        &'a self,
        _agent: AgentId,
        _model: &'a str,
        _brief: &'a AgentBrief,
    ) -> super::ConversationFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
    fn unresolved(&self, _agent: AgentId) -> ConversationError {
        ConversationError::AgentNotConfigured
    }
}

#[derive(Clone)]
struct FixedConversationAgentSource {
    agents: HashMap<AgentId, ConversationAgent>,
}

impl ConversationAgentSource for FixedConversationAgentSource {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        let configured = self.agents.get(&agent).cloned();
        Box::pin(async move { Ok(configured) })
    }
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        let configured = self.agents.get(&agent).cloned();
        Box::pin(async move {
            let Some(configured) = configured else {
                return Ok(None);
            };
            if configured.provider.identity().model_id() != model {
                return Err(ConversationError::ModelUnavailable);
            }
            if mode != ConversationApprovalMode::Ask {
                return Err(ConversationError::ApprovalModeUnavailable);
            }
            Ok(Some(configured))
        })
    }
}

#[derive(Clone)]
pub struct ConversationAgents {
    configured: HashSet<AgentId>,
    default_agent: AgentId,
    source: Arc<dyn ConversationAgentSource>,
}
impl ConversationAgents {
    pub fn new(
        agents: HashMap<AgentId, ConversationAgent>,
        default_agent: AgentId,
    ) -> Result<Self, ConversationError> {
        if !agents.contains_key(&default_agent)
            || agents
                .values()
                .any(|agent| agent.reserved_output_tokens == 0)
        {
            return Err(ConversationError::InvalidInput);
        }
        let configured = agents.keys().copied().collect();
        Ok(Self {
            configured,
            default_agent,
            source: Arc::new(FixedConversationAgentSource { agents }),
        })
    }

    pub fn from_source(
        configured: HashSet<AgentId>,
        default_agent: AgentId,
        source: Arc<dyn ConversationAgentSource>,
    ) -> Result<Self, ConversationError> {
        if !configured.contains(&default_agent) || configured.is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        Ok(Self {
            configured,
            default_agent,
            source,
        })
    }

    fn select(&self, requested: Option<AgentId>) -> Result<AgentId, ConversationError> {
        let agent = requested.unwrap_or(self.default_agent);
        self.offers(agent)
            .then_some(agent)
            .ok_or_else(|| self.source.unresolved(agent))
    }

    pub(crate) fn offers(&self, agent: AgentId) -> bool {
        self.configured.contains(&agent) || self.source.offers(agent)
    }

    async fn resolve(&self, agent: AgentId) -> Result<ConversationAgent, ConversationError> {
        let configured = self
            .source
            .resolve(agent)
            .await?
            .ok_or_else(|| self.source.unresolved(agent))?;
        if configured.reserved_output_tokens == 0 {
            return Err(ConversationError::InvalidInput);
        }
        Ok(configured)
    }
    async fn resolve_model(
        &self,
        agent: AgentId,
        model: &str,
        brief: &AgentBrief,
    ) -> Result<ConversationAgent, ConversationError> {
        self.resolve_for(agent, model, ConversationApprovalMode::Ask, brief)
            .await
    }
    async fn resolve_for(
        &self,
        agent: AgentId,
        model: &str,
        mode: ConversationApprovalMode,
        brief: &AgentBrief,
    ) -> Result<ConversationAgent, ConversationError> {
        if !self.offers(agent) {
            return Err(self.source.unresolved(agent));
        }
        let resolved = self
            .source
            .resolve_briefed(agent, model, mode, brief)
            .await?;
        let configured = resolved.ok_or_else(|| self.source.unresolved(agent))?;
        if configured.reserved_output_tokens == 0 {
            return Err(ConversationError::InvalidInput);
        }
        Ok(configured)
    }
    async fn admit_model(
        &self,
        agent: AgentId,
        model: &str,
        brief: &AgentBrief,
    ) -> Result<(), ConversationError> {
        self.source.admit_model(agent, model, brief).await
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadOpening {
    Open,
    LiveOnly,
}
#[derive(Debug)]
enum Halt {
    Retired,
    Failed(ConversationError),
    Again(ConversationError),
}
impl From<ConversationError> for Halt {
    fn from(error: ConversationError) -> Self {
        Self::Failed(error)
    }
}
impl From<Halt> for ConversationError {
    fn from(halt: Halt) -> Self {
        match halt {
            Halt::Retired => Self::Unavailable,
            Halt::Failed(error) | Halt::Again(error) => error,
        }
    }
}
#[derive(Debug)]
pub(super) enum SubmitFailure {
    Retired,
    NotAsked(ConversationError),
    Asked(ConversationError),
    TaskFailed { asked: bool },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    NotTaken,
    Unknown,
    Taken,
}
impl Reach {
    fn of_asked(error: &ConversationError) -> Self {
        match error {
            ConversationError::Unresolved => Self::Unknown,
            ConversationError::Send(error) if error.applied() == Applied::Unknown => Self::Unknown,
            ConversationError::AdmissionEvidence(_) => Self::Taken,
            ConversationError::RevokedAfterSave | ConversationError::UnavailableAfterSave => {
                Self::Taken
            }
            _ => Self::NotTaken,
        }
    }
}
impl SubmitFailure {
    pub(super) fn reach(&self) -> Reach {
        match self {
            Self::Retired | Self::NotAsked(_) | Self::TaskFailed { asked: false } => {
                Reach::NotTaken
            }
            Self::TaskFailed { asked: true } => Reach::Unknown,
            Self::Asked(error) => Reach::of_asked(error),
        }
    }
    pub(super) fn is_ask_changed(&self) -> bool {
        matches!(self, Self::NotAsked(ConversationError::AskChanged))
    }
    fn into_error(self) -> ConversationError {
        match self {
            Self::NotAsked(error) | Self::Asked(error) => error,
            Self::Retired | Self::TaskFailed { .. } => ConversationError::Unavailable,
        }
    }
}
#[derive(Clone, Copy)]
pub enum SubmissionMode {
    Queue,
    Steer,
}
pub(super) struct Unadmitted {
    telemetry: nessa_telemetry::Telemetry,
    conversation: String,
    execution: String,
    clock: Arc<dyn Clock>,
    open: bool,
    hand_off: SpanHandOff,
}
impl Unadmitted {
    pub(super) fn opened(
        telemetry: nessa_telemetry::Telemetry,
        conversation: String,
        execution: String,
        clock: Arc<dyn Clock>,
        hand_off: SpanHandOff,
    ) -> Self {
        hand_off.taken_over();
        Self {
            telemetry,
            conversation,
            execution,
            clock,
            open: true,
            hand_off,
        }
    }
    pub(super) fn answered(mut self, delivery: Result<(), &ConversationError>, again: bool) {
        let after = span_after(delivery, again);
        self.hand_off.answered(&after);
        self.open = after == SpanAfter::Refused;
    }
}
#[derive(Clone, Default)]
pub(super) struct SpanHandOff(Arc<AtomicBool>);
impl SpanHandOff {
    pub(super) fn taken_over(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
    fn answered(&self, after: &SpanAfter) {
        self.0
            .store(*after == SpanAfter::OfferedAgain, Ordering::SeqCst);
    }
    pub(super) fn finish(
        &self,
        telemetry: &nessa_telemetry::Telemetry,
        conversation: &str,
        execution: &str,
        clock: &dyn Clock,
    ) {
        if self.0.swap(false, Ordering::SeqCst) {
            telemetry.emit_with(|| {
                super::turn_telemetry::turn_refused(
                    conversation,
                    execution,
                    clock.unix_milliseconds(),
                )
            });
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SpanAfter {
    Open,
    OfferedAgain,
    Refused,
}
pub(super) fn span_after(delivery: Result<(), &ConversationError>, again: bool) -> SpanAfter {
    match delivery {
        Ok(()) => SpanAfter::Open,
        Err(_) if again => SpanAfter::OfferedAgain,
        Err(error) if Reach::of_asked(error) != Reach::NotTaken => SpanAfter::Open,
        Err(_) => SpanAfter::Refused,
    }
}
impl Drop for Unadmitted {
    fn drop(&mut self) {
        if !self.open {
            return;
        }
        self.telemetry.emit_with(|| {
            super::turn_telemetry::turn_refused(
                &self.conversation,
                &self.execution,
                self.clock.unix_milliseconds(),
            )
        });
    }
}
#[derive(Clone)]
pub(super) enum Writer {
    Person(Initiation, bool),
    Plugin(ExtensionAppId),
    Agent(AgentSource),
    Relayed {
        source: AgentSource,
        _admission: Arc<OwnedMutexGuard<()>>,
    },
    Internal,
    Nudge(Initiation),
    App {
        sender: McpAppSource,
        apps: Arc<AppReviews>,
        epoch: u64,
        mount: McpAppRef,
    },
}
impl Writer {
    fn is_app(&self) -> bool {
        matches!(self, Self::App { .. })
    }
    fn opens_nothing(&self) -> bool {
        matches!(self, Self::App { .. } | Self::Nudge(_))
    }
    fn is_person(&self) -> bool {
        matches!(self, Self::Person(_, _))
    }
    fn is_owner(&self) -> bool {
        matches!(self, Self::Person(initiation, _) if *initiation == Initiation::owner())
    }
    fn is_internal(&self) -> bool {
        matches!(self, Self::Internal | Self::Nudge(_))
    }
    fn initiation(&self) -> Initiation {
        match self {
            Self::Person(initiation, _) => initiation.clone(),
            Self::Agent(source) | Self::Relayed { source, .. } => Initiation::agent(source.clone()),
            Self::App { .. } | Self::Internal | Self::Plugin(_) => Initiation::owner(),
            Self::Nudge(initiation) => initiation.clone(),
        }
    }
    fn offers_remember(&self) -> bool {
        match self {
            Self::Person(_, offered) => *offered,
            Self::Agent(_) | Self::Plugin(_) => false,
            Self::Internal | Self::Nudge(_) => false,
            Self::App { .. } => true,
            Self::Relayed { .. } => false,
        }
    }
    fn sender(&self) -> MessageSender {
        match self {
            Self::Person(_, _) => MessageSender::Person,
            Self::Agent(source) | Self::Relayed { source, .. } => {
                MessageSender::Agent(source.clone())
            }
            Self::Internal | Self::Nudge(_) => MessageSender::Internal,
            Self::Plugin(plugin) => MessageSender::Plugin(plugin.clone()),
            Self::App { sender, .. } => MessageSender::App(sender.clone()),
        }
    }
    fn still_admitted(&self, live: &LiveConversation) -> Result<(), ConversationError> {
        let Self::App { apps, epoch, .. } = self else {
            return Ok(());
        };
        let reopened = !Arc::ptr_eq(&live.app_reviews, apps) || live.app_epoch != *epoch;
        if reopened || self.opening_ended() {
            return Err(ConversationError::McpApp(McpAppError::Cancelled));
        }
        Ok(())
    }
    fn opening_ended(&self) -> bool {
        match self {
            Self::Agent(_) | Self::Plugin(_) => false,
            Self::Person(_, _) | Self::Relayed { .. } | Self::Internal | Self::Nudge(_) => false,
            Self::App {
                apps, epoch, mount, ..
            } => apps.admit(*epoch, mount).is_err(),
        }
    }
}
type Carried = Arc<std::sync::Mutex<Option<(std::sync::Weak<LiveConversation>, Taken)>>>;
struct LiveConversation {
    background_target: Option<BackgroundTarget>,
    agent: Agent,
    lease: Arc<LiveLease>,
    model_budget: Mutex<ModelBudget>,
    projection: Mutex<Projection>,
    watched: Mutex<HashSet<String>>,
    attachment_owner: Mutex<AttachmentOwner>,
    attachment_failure: Arc<OnceLock<(StartFault, bool)>>,
    app_reviews: Arc<AppReviews>,
    app_epoch: u64,
    tool_source: Option<ToolSource>,
    admitted_policies: Arc<AdmittedPolicies>,
    unsettled_raise: reviewing::raised_access::UnsettledRaise,
    opened_agent: AgentId,
    push_reads: reviewing::pushes::PushReads,
}
struct ModelBudget {
    identity: ProviderIdentity,
    reserved_output_tokens: u32,
}
enum AttachmentOwner {
    Running(JoinHandle<()>),
    Finished(Result<(), CreationTaskFault>),
}
impl LiveConversation {
    fn ended_by_itself(&self) -> bool {
        let state = self.agent.state();
        state.phase() == Phase::NeedsClose && state.start_fault().is_none()
    }
    fn opened_reviews(&self) -> Vec<Review> {
        self.agent.reviews().opened().unwrap_or_default()
    }
    fn permissions(&self) -> Vec<Permission> {
        let opened = self.opened_reviews().into_iter();
        opened
            .filter_map(|review| match review {
                Review::Permission(permission) => Some(permission),
                _ => None,
            })
            .collect()
    }
    fn questions(&self) -> Vec<Question> {
        let opened = self.opened_reviews().into_iter();
        opened
            .filter_map(|review| match review {
                Review::Question(question) => Some(question),
                _ => None,
            })
            .collect()
    }
    fn permission(&self, shown: impl Fn(&PendingReview) -> bool) -> Option<Permission> {
        let mut asked = self.permissions().into_iter();
        asked.find(|asked| asked.waits().is_some_and(&shown))
    }
    fn question(&self, shown: impl Fn(&PendingQuestion) -> bool) -> Option<Question> {
        let mut asked = self.questions().into_iter();
        asked.find(|asked| asked.waits().is_some_and(&shown))
    }
    fn diagnostic_persisted(&self) -> bool {
        self.attachment_failure
            .get()
            .is_none_or(|(_, persisted)| *persisted)
    }

    async fn join_attachment_owner(&self) -> Result<(), CreationTaskFault> {
        let mut owner = self.attachment_owner.lock().await;
        let result = match &mut *owner {
            AttachmentOwner::Running(handle) => {
                handle.await.map_err(CreationTaskFault::from_join_error)
            }
            AttachmentOwner::Finished(result) => return *result,
        };
        *owner = AttachmentOwner::Finished(result);
        if let Err(fault) = result {
            tracing::error!(?fault, "conversation attachment owner failed");
        }
        result
    }
}
struct OpeningFailure {
    pending_diagnostic: Option<Box<ConversationAgentSwitch>>,
    cause: ConversationError,
    holds: bool,
}
struct Slot {
    acquisition: Arc<OpeningResources>,
    value: OnceCell<Result<Arc<LiveConversation>, OpeningFailure>>,
    ready: Notify,
    started: AtomicBool,
    stopping: AtomicBool,
    touched: AtomicU64,
    closing: AtomicBool,
    closing_changes: tokio::sync::Mutex<()>,
    asking_again: AtomicBool,
    offered: std::sync::Mutex<Option<nessa_mcp_servers::application::TeamSession>>,
}
impl Slot {
    fn failed_opening_released(&self) -> bool {
        matches!(self.value.get(), Some(Err(failure)) if failure.pending_diagnostic.is_none())
            && self.acquisition.can_retire()
    }

    fn resource_cleanup(&self) -> Option<LeaseCleanup> {
        self.value
            .get()
            .and_then(|live| live.as_ref().ok())
            .and_then(|live| live.lease.cleanup())
    }

    fn new(now_ms: u64) -> Self {
        Self {
            acquisition: Arc::new(OpeningResources::default()),
            value: OnceCell::new(),
            ready: Notify::new(),
            started: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            touched: AtomicU64::new(now_ms),
            closing: AtomicBool::new(false),
            closing_changes: tokio::sync::Mutex::new(()),
            asking_again: AtomicBool::new(false),
            offered: std::sync::Mutex::new(None),
        }
    }
    fn touch(&self, now_ms: u64) {
        self.touched.fetch_max(now_ms, Ordering::SeqCst);
    }
    fn untouched_for(&self, now_ms: u64) -> Duration {
        Duration::from_millis(now_ms.saturating_sub(self.touched.load(Ordering::SeqCst)))
    }
}
struct Inner {
    input_files: Option<Arc<super::InputFileDelivery>>,
    workspace: Option<String>,
    agents: ConversationAgents,
    storage: Arc<dyn SessionStorage>,
    metadata: Arc<dyn ConversationRepository>,
    mode_audit: Arc<dyn ConversationModeAudit>,
    file_link_audit: Arc<dyn ConversationFileLinkAudit>,
    attachments: Option<Arc<dyn ConversationAttachments>>,
    summaries: Arc<dyn ConversationSummaries>,
    listing: Arc<dyn ConversationListing>,
    records: records::ConversationRecords,
    deletion_budgets: ConversationDeletionBudgets,
    environment: Environments,
    clock: Arc<dyn Clock>,
    ownership: Option<creating::owned_threads::Ownership>,

    telemetry: Option<nessa_telemetry::Telemetry>,
    owner_moves: OwnerMoves,
    helper_creation: tokio::sync::Mutex<()>,
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    limits: ConversationLimits,
    conversations: Mutex<HashMap<ConversationId, Arc<Slot>>>,
    retirement: OnceLock<ActionContext>,
    admission: Arc<RwLock<()>>,
    stops: watch::Sender<u64>,
    retired: watch::Sender<bool>,
    tool_uis: Arc<dyn McpToolUis>,
    live_changes: Arc<LiveChanges>,
    app_reviews_changed: watch::Sender<()>,
    drive: Option<Arc<DriveTools>>,
    directory: Option<Arc<super::DirectoryAccess>>,
    setup: Option<Arc<super::SetupSteps>>,
    companions: super::Companions,
    permission_rules: Option<Arc<dyn PermissionRules>>,
    creating: creating::CreatingState,
    sending: sending::SendingState,
    tools: tools::ToolsState,
    reviewing: reviewing::ReviewingState,
    sharing: sharing::SharingState,
    moving: moving::MovingState,
    ending: ending::EndingState,
    reading: reading::ReadingState,
    publishing: publishing::PublishingState,
    tasks: nessa_deployment::TermTasks,
}
pub trait OpenPreparation: Send + Sync {
    fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError>;
}

#[derive(Clone)]
pub struct ConversationService {
    inner: Arc<Inner>,
}

#[derive(Clone)]
pub(super) struct WeakService {
    inner: std::sync::Weak<Inner>,
}

impl WeakService {
    pub(super) fn upgrade(&self) -> Option<ConversationService> {
        Some(ConversationService {
            inner: self.inner.upgrade()?,
        })
    }

    pub(super) fn is_alive(&self) -> bool {
        self.inner.strong_count() > 0
    }
}

impl ConversationService {
    pub(super) fn downgrade(&self) -> WeakService {
        WeakService {
            inner: Arc::downgrade(&self.inner),
        }
    }

    pub(in crate::application::service) fn spawn_task<F>(&self, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.inner.tasks.spawn_future(future);
    }
}
fn supervised<T: Send + 'static>(
    operation: impl Future<Output = Result<T, ConversationError>> + Send + 'static,
) -> impl Future<Output = Result<T, ConversationError>> + Send {
    let ended = to_its_end(operation);
    async move { ended.await? }
}
fn to_its_end<T: Send + 'static>(
    operation: impl Future<Output = T> + Send + 'static,
) -> impl Future<Output = Result<T, ConversationError>> + Send {
    let task = nessa_telemetry::spawn(operation);
    async move { task.await.map_err(|_| ConversationError::Unavailable) }
}
async fn contain_mode_terminal<T>(effect: impl Future<Output = T>) -> Result<T, ()> {
    match AssertUnwindSafe(effect).catch_unwind().await {
        Ok(value) => Ok(value),
        Err(payload) => {
            mem::forget(payload);
            Err(())
        }
    }
}
fn pending_for(
    access: OwnerAccess<'_>,
    id: &ConversationId,
    record: &Conversation,
    request: ConversationModeRequest,
) -> Result<ConversationModeRequest, ConversationError> {
    if request.conversation_id != *id
        || request.organization_id != *record.organization()
        || request.prior != record.approval_mode()
        || request.state != ConversationModeRequestState::Pending
    {
        return Err(ConversationError::ApprovalModeUncertain);
    }
    initiator_may_act(
        access,
        record,
        &request.initiator_principal_id,
        ConversationError::ApprovalModeUncertain,
    )?;
    Ok(request)
}

fn initiator_may_act(
    access: OwnerAccess<'_>,
    record: &Conversation,
    initiator: &PrincipalId,
    uncertain: ConversationError,
) -> Result<(), ConversationError> {
    match access.admit_to(AccessAction::Act, record, record.organization(), initiator) {
        Ok(()) => Ok(()),
        Err(crate::domain::ConversationRefusal::Unavailable) => Err(ConversationError::Metadata),
        Err(
            crate::domain::ConversationRefusal::NotFound
            | crate::domain::ConversationRefusal::Deleted,
        ) => Err(uncertain),
    }
}
#[derive(Debug, PartialEq, Eq)]
struct OpeningFailureReport {
    message: &'static str,
    phase: Option<&'static str>,
    session: Option<&'static str>,
}
fn opening_failure_report(error: &StartFault) -> OpeningFailureReport {
    match error {
        StartFault::TookTooLong(step) => OpeningFailureReport {
            message: "agent startup exceeded its budget",
            phase: Some(step.as_str()),
            session: Some(step.context().as_str()),
        },
        _ => OpeningFailureReport {
            message: "conversation agent opening failed",
            phase: None,
            session: None,
        },
    }
}
fn report_opening_failure(id: &ConversationId, error: &StartFault) {
    let report = opening_failure_report(error);
    tracing::error!(
        conversation_id = %id,
        phase = report.phase,
        session = report.session,
        %error,
        "{}",
        report.message
    );
}
pub(super) fn startup_failure(fault: &StartFault, unreleased: bool) -> ConversationStartupFailure {
    use ConversationStartupFailureCode as Code;
    let exit = match fault {
        StartFault::Provider(ProviderFault::Exited(exit)) => Some(ConversationAgentExit {
            code: exit.code,
            signal: exit.signal,
        }),
        _ => None,
    };
    let code = match fault {
        StartFault::Unrecorded(EvidenceFault::Audit) => Code::Audit,
        StartFault::Unrecorded(_) | StartFault::Store(_) => Code::Storage,
        StartFault::NotOffered => Code::AgentUnavailable,
        StartFault::ContextNotRestored { .. } => Code::ContextNotRestored,
        StartFault::Provider(ProviderFault::Exited(_)) => Code::AgentExited,
        StartFault::Interrupted if unreleased => Code::Cleanup,
        _ => Code::Provider,
    };
    let message = match code {
        Code::Audit => "Required attachment audit was not acknowledged.".into(),
        Code::Provider => "The agent provider could not attach.".into(),
        Code::Storage => "Attachment state could not be saved.".into(),
        Code::Cleanup => "Attachment cleanup could not be confirmed.".into(),
        Code::AgentUnavailable => {
            "This gateway does not offer the conversation's agent right now.".into()
        }
        Code::ContextNotRestored => "The agent could not reopen this chat's saved session.".into(),
        Code::AgentExited => {
            let (code, signal) = exit.map_or((None, None), |exit| (exit.code, exit.signal));
            match (code, signal) {
                (Some(code), _) => format!("Agent stopped at start (exit code {code})"),
                (None, Some(signal)) => format!("Agent stopped at start (signal {signal})"),
                (None, None) => "Agent stopped at start".into(),
            }
        }
    };
    ConversationStartupFailure {
        code,
        exit,
        message,
    }
}
fn lifecycle_view(agent: &Agent) -> ConversationLifecycle {
    let state = agent.state();
    let held = state.may_hold_program();
    let unreleased = held && matches!(state.phase(), Phase::NeedsClose | Phase::Closed);
    let failure = state
        .start_fault()
        .map(|fault| startup_failure(fault, unreleased));
    let phase = match state.phase() {
        _ if failure.is_some() => ConversationLifecyclePhase::Failed,
        Phase::Starting => ConversationLifecyclePhase::Starting,
        Phase::Ready => ConversationLifecyclePhase::Attached,
        Phase::NeedsClose if held => ConversationLifecyclePhase::Attached,
        Phase::Recovering if state.running().is_some() => ConversationLifecyclePhase::Attached,
        _ => ConversationLifecyclePhase::Absent,
    };
    ConversationLifecycle {
        phase,
        failure,
        evidence_failure: state.unrecorded().map(|_| {
            let missing = StartFault::Unrecorded(EvidenceFault::Audit);
            ConversationAttachmentEvidenceFailure {
                code: ConversationAttachmentEvidenceFailureCode::Audit,
                message: startup_failure(&missing, unreleased).message,
            }
        }),
    }
}
pub struct ConversationDependencies {
    pub input_files: Option<Arc<super::InputFileDelivery>>,
    pub agents: ConversationAgents,
    pub storage: Arc<dyn SessionStorage>,
    pub message_commit_clock: Arc<dyn MessageCommitClock>,
    pub metadata: Arc<dyn ConversationRepository>,
    pub creation_audit: Arc<dyn ConversationCreationAudit>,
    pub mode_audit: Arc<dyn ConversationModeAudit>,
    pub file_link_audit: Arc<dyn ConversationFileLinkAudit>,
    pub turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
    pub deletion_audit: Arc<dyn ConversationDeletionAudit>,
    pub attachments: Option<Arc<dyn ConversationAttachments>>,
    pub summaries: Arc<dyn ConversationSummaries>,
    pub listing: Arc<dyn ConversationListing>,
    pub provider_sessions: ProviderSessionErasers,
    pub deletion_budgets: ConversationDeletionBudgets,
    pub environment: Environments,
    pub clock: Arc<dyn Clock>,
    pub access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
}
#[derive(Clone, Debug)]
pub struct QuestionChoiceInput {
    pub key: String,
    pub values: Vec<String>,
    pub own_words: Option<String>,
}

fn recorded_reviews(
    live: &LiveConversation,
    snapshot: Option<&SessionSnapshot>,
) -> Vec<Permission> {
    let mut reviews = live.permissions();
    if reviews.is_empty() {
        return reviews;
    }
    let mut recorded = HashMap::new();
    for record in snapshot.map_or(&[][..], |snapshot| &snapshot.invocations[..]) {
        for event in &record.events {
            if let ExecutionUpdate::PermissionRequested {
                id,
                tool_id,
                input,
                options,
                ..
            } = event.update()
            {
                recorded.insert(
                    (&record.request.execution_id, id),
                    (tool_id, input, options),
                );
            }
        }
    }
    reviews.retain(|asked| {
        asked.waits().is_some_and(|review| {
            recorded
                .get(&(&review.execution_id, &review.id))
                .is_some_and(|(tool, input, options)| {
                    **tool == review.tool_id
                        && **options == review.options
                        && input.name == review.content.tool_name()
                        && input.arguments_json == review.content.arguments_json()
                })
        })
    });
    reviews
}

fn shown_reviews(recorded: &[Permission]) -> impl Iterator<Item = &PendingReview> {
    recorded
        .iter()
        .filter_map(Permission::waits)
        .filter(|review| agent_review(review).is_some())
}

fn awaited_reviews(live: &LiveConversation, snapshot: &SessionSnapshot) -> Vec<AwaitedReview> {
    let of_agent = recorded_reviews(live, Some(snapshot));
    let of_agent = shown_reviews(&of_agent).map(|review| AwaitedReview {
        execution: review.execution_id.as_str().to_owned(),
        permission: review.id.as_str().to_owned(),
    });
    of_agent.chain(live.app_reviews.awaited()).collect()
}

fn agent_review_entries(
    live: &LiveConversation,
    snapshot: Option<&SessionSnapshot>,
) -> Vec<ConversationReviewEntry> {
    shown_reviews(&recorded_reviews(live, snapshot))
        .map(|review| {
            review_entry(
                &review.content.key(),
                ConversationReviewKind::Harness,
                review.content.tool_name(),
            )
        })
        .collect()
}

fn agent_question_entries(
    live: &LiveConversation,
    snapshot: Option<&SessionSnapshot>,
    shown: &dyn Fn(Option<&str>) -> bool,
) -> Vec<ConversationQuestionEntry> {
    question_entries(&live.questions(), snapshot, shown)
}

fn question_entries(
    questions: &[Question],
    snapshot: Option<&SessionSnapshot>,
    shown: &dyn Fn(Option<&str>) -> bool,
) -> Vec<ConversationQuestionEntry> {
    if questions.is_empty() {
        return Vec::new();
    }
    let mut recorded = HashMap::new();
    for record in snapshot.map_or(&[][..], |snapshot| &snapshot.invocations[..]) {
        for event in &record.events {
            if let ExecutionUpdate::QuestionAsked { id, question } = event.update() {
                recorded.insert(
                    (&record.request.execution_id, id),
                    (question, asked_of(record)),
                );
            }
        }
    }
    questions
        .iter()
        .filter_map(Question::waits)
        .filter(|pending| {
            recorded
                .get(&(&pending.execution_id, &pending.id))
                .is_some_and(|(asked, initiator)| **asked == *pending.question && shown(*initiator))
        })
        .map(|pending| question_entry(&pending.key(), pending.question.message()))
        .collect()
}

pub struct ExportAdmission {
    _guard: OwnedRwLockWriteGuard<()>,
    retired: watch::Receiver<bool>,
}

impl ExportAdmission {
    pub fn retirement_signaled(&self) -> bool {
        *self.retired.borrow()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportHoldFailure {
    Retired,
}

impl ConversationService {
    pub fn default_creation_approval_mode() -> ConversationApprovalMode {
        ConversationApprovalMode::Ask
    }

    pub fn new(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
    ) -> Result<Self, ConversationError> {
        Self::with_wiring(
            dependencies,
            limits,
            workspace,
            ConversationWiring::default(),
        )
    }

    pub fn with_wiring(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
        wiring: ConversationWiring,
    ) -> Result<Self, ConversationError> {
        let ConversationDependencies {
            input_files,
            agents,
            storage,
            message_commit_clock,
            metadata,
            creation_audit,
            mode_audit,
            file_link_audit,
            turn_origin_audit,
            deletion_audit,
            attachments,
            summaries,
            listing,
            provider_sessions,
            deletion_budgets,
            environment,
            clock,
            access_policy,
        } = dependencies;
        if workspace.as_ref().is_some_and(|value| value.len() > 4096)
            || limits.max_conversations == 0
            || limits.max_input_bytes == 0
            || limits.max_input_bytes > MAX_MCP_MESSAGE_BYTES
        {
            return Err(ConversationError::InvalidInput);
        }
        let ConversationWiring {
            tool_uis,
            mcp_apps,
            telemetry,
            drive_tools,
            directory_access,
            setup_steps,
            permission_rules,
            companion_views,
            lent_tools,
            before_open,
            reply_styles,
            step_agents,
            startable_agents,
            thread_reports,
            project_notices,
            background_tasks,
            scheduled_messages,
            credential_devices,
            sign_in_reports,
            usage_limit_preference_policy,
            commands,
            note_authors,
            note_gate,
            unfinished_turns,
            named_file_nudges,
            agent_tool_audit,
            window_control_audit,
            browser_reads,
            browser_acts,
            app_holdings,
            far_folders,
            voice_lease_authority,
            decision_helper_hook,
            connector_use_audit,
            team_profiles,
            resource_shares,
            org_links,
            issue_shares,
            shared_use,
            principal_admission,
            settings_audit,
            channels,
            home_boxes,
            group_closure,
            app_reaches,
            channel_work,
            fence_capture,
            changes,
            changes_audit,
            project_files,
            folder_files,
            ownership,
            chat_parts,
            agent_pages,
        } = wiring;
        let has_shared_use = shared_use.is_some();
        let (directory, directory_files) = match directory_access {
            Some(wiring) => (Some(wiring.access), Some(wiring.files)),
            None => (None, None),
        };
        let live_changes = setup_steps
            .as_ref()
            .map(|steps| steps.changes())
            .unwrap_or_default();
        let service = Self {
            inner: Arc::new_cyclic(|weak| {
                let ownership = ownership.map(|wiring| {
                    let factory = creating::owned_threads::owned_thread_factory(WeakService {
                        inner: weak.clone(),
                    });
                    creating::owned_threads::Ownership {
                        coordinator: (wiring.build)(factory),
                        cascade: wiring.cascade,
                        live_threads: wiring.live_threads,
                        unstarted: std::sync::Mutex::default(),
                    }
                });
                let (parts, built_agent_pages) = match chat_parts {
                    Some(wiring) => {
                        let facts: Arc<dyn nessa_chat_ports::ChatFacts> =
                            Arc::new(chat_ports::ChatFactsHost::new(weak.clone(), clock.clone()));
                        let built = (wiring.build)(facts);
                        (Some(built.parts), built.agent_pages)
                    }
                    None => (None, None),
                };
                let agent_pages = built_agent_pages.or(agent_pages);
                Inner {
                    workspace,
                    input_files,
                    agents,
                    storage,
                    metadata,
                    mode_audit,
                    file_link_audit,
                    attachments,
                    summaries,
                    listing,
                    records: Default::default(),
                    deletion_budgets,
                    environment,
                    clock,
                    ownership,
                    owner_moves: Default::default(),
                    telemetry,
                    helper_creation: tokio::sync::Mutex::new(()),
                    access_policy,
                    limits,
                    conversations: Mutex::new(HashMap::new()),
                    retirement: OnceLock::new(),
                    admission: Arc::new(RwLock::new(())),
                    stops: watch::channel(0).0,
                    retired: watch::channel(false).0,
                    tool_uis: tool_uis.unwrap_or_else(|| Arc::new(NoMcpToolUis)),
                    live_changes,
                    app_reviews_changed: watch::Sender::default(),
                    drive: drive_tools.map(Arc::new),
                    directory,
                    setup: setup_steps,
                    companions: super::Companions::new(companion_views, lent_tools),
                    permission_rules,
                    creating: creating::CreatingState::new(
                        message_commit_clock,
                        creation_audit,
                        before_open,
                        reply_styles,
                        step_agents,
                        startable_agents,
                    ),
                    sending: sending::SendingState::new(
                        turn_origin_audit,
                        thread_reports,
                        project_notices,
                        background_tasks,
                        scheduled_messages,
                        credential_devices,
                        sign_in_reports,
                        usage_limit_preference_policy,
                        commands,
                        note_authors,
                        note_gate,
                        unfinished_turns,
                        named_file_nudges,
                    ),
                    tools: tools::ToolsState::new(
                        mcp_apps,
                        agent_tool_audit,
                        window_control_audit,
                        browser_reads,
                        browser_acts,
                        directory_files,
                        app_holdings,
                        far_folders,
                    ),
                    reviewing: reviewing::ReviewingState::new(
                        voice_lease_authority,
                        decision_helper_hook,
                    ),
                    sharing: sharing::SharingState::new(
                        connector_use_audit,
                        team_profiles,
                        resource_shares,
                        org_links,
                        issue_shares,
                        shared_use,
                        principal_admission,
                    ),
                    moving: moving::MovingState::new(
                        settings_audit,
                        channels,
                        home_boxes,
                        group_closure,
                        app_reaches,
                        channel_work,
                    ),
                    ending: ending::EndingState::new(
                        deletion_audit,
                        provider_sessions,
                        fence_capture,
                    ),
                    reading: reading::ReadingState::new(changes, changes_audit, project_files),
                    publishing: publishing::PublishingState::new(parts, agent_pages, folder_files),
                    tasks: nessa_deployment::TermTasks::new(),
                }
            }),
        };
        if has_shared_use {
            service.start_shared_use_settler();
        }
        Ok(service)
    }

    pub async fn admits_viewer(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.check_view_access(id, caller).await
    }

    pub async fn admits_sender(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.admit_chat_of_link(AccessAction::Act, caller, id).await
    }

    async fn check_view_access(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.viewed(id, caller).await.map(drop)
    }

    async fn viewed(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Conversation, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        Ok(record)
    }

    pub(crate) fn telemetry(&self) -> nessa_telemetry::Telemetry {
        self.inner.telemetry.clone().unwrap_or_default()
    }

    pub fn admits_shared_list(
        &self,
        caller: &AuthContext,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        self.admits_shared(
            caller,
            AccessAction::List,
            AccessResource::Catalogue {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
        )
    }

    pub fn admits_shared_read(
        &self,
        caller: &AuthContext,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        self.admits_shared(
            caller,
            AccessAction::Read,
            AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
        )
    }

    fn admits_shared(
        &self,
        caller: &AuthContext,
        action: AccessAction,
        resource: AccessResource<'_>,
    ) -> Result<bool, ConversationError> {
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: caller.organization_id(),
                principal: caller.principal_id(),
                app_namespace: caller.app_namespace(),
            },
            action,
            resource,
            held: None,
            request: Default::default(),
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    fn access(&self) -> OwnerAccess<'_> {
        OwnerAccess::new(self.inner.access_policy.as_ref())
    }

    pub(super) fn ask_is_for(
        &self,
        record: &Conversation,
        asked_of: Option<&str>,
        caller: &ConversationCaller,
    ) -> bool {
        matches!(
            self.access().asked_of(record, asked_of, caller),
            Ok(Some(_))
        )
    }

    async fn live_asked_of(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        execution: &ExecutionId,
        caller: &ConversationCaller,
    ) -> Result<Option<AskedOf>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let snapshot = live.agent.session().snapshot().await;
        let initiator = snapshot.as_ref().and_then(|snapshot| {
            snapshot
                .invocations
                .iter()
                .find(|invocation| &invocation.request.execution_id == execution)
                .and_then(asked_of)
        });
        Ok(self.access().asked_of(&record, initiator, caller)?)
    }

    fn asks_for_list<'c>(
        &'c self,
        caller: &'c ConversationCaller,
    ) -> impl Fn(&Conversation, Option<&str>) -> bool + 'c {
        let decided = std::cell::RefCell::new(HashMap::new());
        move |record: &Conversation, asked_of: Option<&str>| {
            let key = (
                record.owner().clone(),
                record.app_namespace().clone(),
                record.deletion().is_some(),
                asked_of.map(str::to_owned),
            );
            if let Some(known) = decided.borrow().get(&key) {
                return *known;
            }
            let known = self.ask_is_for(record, asked_of, caller);
            decided.borrow_mut().insert(key, known);
            known
        }
    }
    fn admitted(
        &self,
        listed: Vec<ListedConversation>,
        caller: &ConversationCaller,
    ) -> Result<Vec<ListedConversation>, ConversationError> {
        let admitted = self
            .access()
            .admits_each(listed.iter().map(|row| &row.conversation), caller)?;
        Ok(listed
            .into_iter()
            .zip(admitted)
            .filter_map(|(row, admitted)| admitted.then_some(row))
            .collect())
    }

    fn admitted_for(
        &self,
        listed: Vec<ListedConversation>,
        caller: &ConversationCaller,
        reader: &Reader,
        owner: &PrincipalId,
        paired_policy: Option<&dyn ConversationAccessPolicyEvaluator>,
    ) -> Result<Vec<ListedConversation>, ConversationError> {
        let Reader::PairedDevice { receiver_id } = reader else {
            return self.admitted(listed, caller);
        };
        let access = PairedAccess::new(
            paired_policy.ok_or(ConversationError::Metadata)?,
            PairedParty {
                organization: &caller.organization_id,
                signed_in_as: &caller.principal_id,
                binding_owner: owner,
                receiver: receiver_id,
            },
        );
        let admitted = access
            .allows_each(
                AccessAction::Read,
                listed.iter().map(|row| (&row.conversation, row.held)),
            )
            .map_err(|_| ConversationError::Metadata)?;
        if admitted.iter().any(|admitted| !admitted) {
            return Err(ConversationError::Metadata);
        }
        Ok(listed)
    }

    async fn release_slot(&self, id: &ConversationId, slot: &Arc<Slot>) {
        let released = {
            let mut owners = self.inner.conversations.lock().await;
            let owned = owners.get(id).is_some_and(|known| Arc::ptr_eq(known, slot));
            if owned {
                owners.remove(id);
            }
            owned
        };
        if released {
            self.inner.live_changes.publish(id);
            if let Some(Ok(live)) = slot.value.get() {
                self.end_apps(id, live, &McpAppInitiator::System);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Reopen {
    Ended,
    ReachMoved,
}

#[derive(Clone, Copy)]
struct StopBy<'a> {
    actor: &'a ActionContext,
    ended_by: &'a McpAppInitiator,
    cause: LeaseEndCause,
    end: AgentEnd,
}

fn let_go(stopped: &Result<(), StopFault>, resources: Option<LeaseCleanup>) -> bool {
    match stopped {
        Ok(()) => true,
        Err(error) => confirmed_despite(error, resources).is_some(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfirmedClose {
    ReleaseSlot,
    HoldSlot,
    EraseHistory,
}

#[derive(Clone, Copy)]
enum Submissions {
    Admitted,
    Drained,
}

fn waiting_for(failures: &DeletionFailures) -> Option<Waiting> {
    if failures.no_agent_slot {
        return Some(Waiting::ForSlot);
    }
    let still_stopping = matches!(failures.stop, Some(StopFailure::OverBudget));
    (still_stopping || failures.history_leased_elsewhere).then_some(Waiting::ForRelease)
}

fn deleter(record: &Conversation) -> McpAppInitiator {
    record
        .deletion()
        .and_then(|deletion| deletion_actor(deletion).ok())
        .map_or(McpAppInitiator::System, |actor| initiator_of(&actor))
}

fn deletion_actor(deletion: &ConversationDeletion) -> Result<ActionContext, ConversationError> {
    ActionContext::new(
        deletion.initiator().as_str(),
        deletion.surface(),
        deletion.request(),
    )
    .map_err(|_| ConversationError::Metadata)
}

fn initiator_of(actor: &ActionContext) -> McpAppInitiator {
    match nessa_auth_ports::domain::PrincipalId::new(actor.principal_id()) {
        Ok(principal_id) if actor.principal_id() != "gateway" => McpAppInitiator::Person {
            principal_id,
            surface_id: actor.surface_id().to_owned(),
            request_id: actor.request_id().to_owned(),
        },
        _ => McpAppInitiator::System,
    }
}

fn answerer(caller: &ConversationCaller) -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: caller.principal_id.clone(),
        surface_id: caller.surface_id.clone(),
        request_id: caller.action_id.clone(),
        owner: false,
    }
}

#[derive(Debug)]
pub struct DeletionsLeft {
    pub unfinished: Vec<(ConversationId, ConversationError)>,
    pub unreadable: usize,
}

enum AskFailure {
    NoFreeSlot,
    Failed(ConversationError),
}

#[derive(Debug)]
enum RepositoryFailure {
    NotFound,
    AgentUnsupported,
    Metadata,
}
impl RepositoryFailure {
    fn from_load(error: ConversationError) -> Self {
        match error {
            ConversationError::AgentUnsupported => Self::AgentUnsupported,
            _ => Self::Metadata,
        }
    }
    fn from_write(error: ConversationError) -> Self {
        match error {
            ConversationError::NotFound => Self::NotFound,
            ConversationError::AgentUnsupported => Self::AgentUnsupported,
            _ => Self::Metadata,
        }
    }
}
impl From<RepositoryFailure> for ConversationError {
    fn from(failure: RepositoryFailure) -> Self {
        match failure {
            RepositoryFailure::NotFound => Self::NotFound,
            RepositoryFailure::AgentUnsupported => Self::AgentUnsupported,
            RepositoryFailure::Metadata => Self::Metadata,
        }
    }
}

#[derive(Debug)]
enum FenceFailure {
    InvalidInput,
    NotFound,
    ChoseOtherwise,
    Repository(RepositoryFailure),
}
impl From<RepositoryFailure> for FenceFailure {
    fn from(failure: RepositoryFailure) -> Self {
        Self::Repository(failure)
    }
}
impl From<FenceFailure> for ConversationError {
    fn from(failure: FenceFailure) -> Self {
        match failure {
            FenceFailure::InvalidInput => Self::InvalidInput,
            FenceFailure::NotFound => Self::NotFound,
            FenceFailure::ChoseOtherwise => Self::IdempotencyConflict,
            FenceFailure::Repository(failure) => failure.into(),
        }
    }
}

enum Fence {
    Written {
        record: Box<Conversation>,
        applied: bool,
        deleting: OwnedMutexGuard<()>,
    },
    FinishedByAnother {
        applied: bool,
    },
    LeftByAnother,
}

enum BackgroundTry {
    Finished,
    HeldElsewhere,
}

fn due_again_after(
    retries: &Arc<DeletionRetries>,
    id: &ConversationId,
    generation: u64,
    tries: u32,
) {
    let retries = retries.clone();
    let id = id.clone();
    drop(tokio::spawn(async move {
        nessa_timer::clock::sleep(DELETION_RETRY_DELAY * tries).await;
        retries.due_again(&id, generation);
    }));
}

async fn supervise<Worker: Future<Output = ()>>(
    retries: Arc<DeletionRetries>,
    retired: watch::Receiver<bool>,
    alive: impl Fn() -> bool,
    mut worker: impl FnMut() -> Worker,
) {
    loop {
        let ended = AssertUnwindSafe(worker()).catch_unwind().await;
        let Err(payload) = ended else {
            break;
        };
        mem::forget(payload);
        tracing::error!(
            "the worker carrying on unfinished deletions panicked; another starts shortly"
        );
        nessa_timer::clock::sleep(DELETION_RETRY_DELAY).await;
        if *retired.borrow() || !alive() {
            break;
        }
        retries.all_due();
    }
    retries.stopped();
}

fn carried(
    retries: &Arc<DeletionRetries>,
    claim: &Claim,
    answer: Result<BackgroundTry, ConversationError>,
) {
    let failures = match answer {
        Ok(BackgroundTry::Finished) => return retries.done(claim),
        Ok(BackgroundTry::HeldElsewhere) => {
            let tries = match claim.waiting {
                Waiting::ForRelease => claim.release_tries + 1,
                Waiting::ForSlot => 1,
            };
            return due_again_after(retries, &claim.id, claim.generation, tries);
        }
        Err(ConversationError::DeletionIncomplete(failures)) => failures,
        Err(error) => {
            tracing::warn!(conversation_id = %claim.id, %error, "a deletion is left for the next start");
            return retries.done(claim);
        }
    };
    let tries = match claim.waiting {
        Waiting::ForRelease => claim.release_tries + 1,
        Waiting::ForSlot => claim.release_tries,
    };
    match waiting_for(&failures) {
        Some(Waiting::ForSlot) => {
            return retries.requeue(claim, Waiting::ForSlot, claim.release_tries);
        }
        Some(Waiting::ForRelease) if tries < DELETION_ATTEMPTS => {
            retries.requeue(claim, Waiting::ForRelease, tries);
            return due_again_after(retries, &claim.id, claim.generation, tries + 1);
        }
        Some(Waiting::ForRelease) | None => {}
    }
    tracing::warn!(conversation_id = %claim.id, ?failures, "a deletion is left for the next start");
    retries.done(claim);
}

fn listed_ids(owned: &[ListedConversation]) -> Vec<ConversationId> {
    owned
        .iter()
        .map(|listed| listed.conversation.id().clone())
        .collect()
}

fn list_entries(
    owned: &[ListedConversation],
    turns: &HashMap<ConversationId, LiveTurn>,
    channels: &HashMap<ConversationId, crate::domain::ChannelId>,
    reader: &Reader,
    asks_for: &dyn Fn(&Conversation, Option<&str>) -> bool,
) -> Vec<ConversationListEntry> {
    let owners = !matches!(reader, Reader::PairedDevice { .. });
    owned
        .iter()
        .map(|listed| {
            let turn = turns
                .get(listed.conversation.id())
                .cloned()
                .unwrap_or_default();
            let questions = owners
                && !turn.questions.is_empty()
                && asks_for(&listed.conversation, turn.initiator.as_deref());
            let ask = listed
                .summary
                .ask()
                .filter(|ask| owners && asks_for(&listed.conversation, ask.asked_of.as_deref()));
            ConversationListEntry {
                conversation_id: listed.conversation.id().to_string(),
                title: listed
                    .summary
                    .title()
                    .map(|title| title.as_str().to_owned()),
                preview: listed
                    .summary
                    .preview()
                    .map(|preview| preview.as_str().to_owned()),
                created_at_ms: listed.conversation.creation().requested_at_ms(),
                updated_at_ms: listed.summary.updated_at_ms(),
                running: turn.running,
                running_since_ms: turn.running.then_some(turn.since_ms).flatten(),
                plan: turn.plan,
                questions: if questions {
                    turn.questions
                } else {
                    Vec::new()
                },
                archived: listed.summary.archived(),
                channel_id: channels
                    .get(listed.conversation.id())
                    .map(|channel| channel.as_str().to_owned()),
                ask: ask.cloned(),
            }
        })
        .collect()
}

#[derive(Clone, Default)]
struct LiveTurn {
    running: bool,
    since_ms: Option<u64>,
    ended_ms: Option<u64>,
    plan: Option<ListedPlan>,
    questions: Vec<ConversationQuestionEntry>,
    reviews: Vec<AwaitedReview>,
    initiator: Option<String>,
    of_a_guest: bool,
}

pub(super) fn settler_principal_for<'a>(
    sender: &MessageSender,
    actor: &'a ActionContext,
    initiator: &'a Initiator,
) -> Option<&'a str> {
    if matches!(sender, MessageSender::Plugin(_)) {
        return None;
    }
    Some(match initiator {
        Initiator::Shared(person) => person.person(),
        Initiator::Owner | Initiator::Grant(_) | Initiator::Agent(_) => actor.principal_id(),
    })
}

fn is_of_a_guest(record: &InvocationRecord) -> bool {
    matches!(record.initiation.initiator(), Initiator::Shared(_))
}

fn answers_any_review(caller: &ConversationCaller, of_a_guest: bool) -> bool {
    !of_a_guest && caller.person.is_none()
}

pub(super) fn asked_of(record: &InvocationRecord) -> Option<&str> {
    settler_principal_for(
        record.request.user_message.sender(),
        &record.actor,
        record.initiation.initiator(),
    )
}

fn offers_notes(known: bool, is_person: bool, mode: &SubmissionMode) -> bool {
    !known && is_person && matches!(mode, SubmissionMode::Queue)
}

fn awaits_uploaded_input(snapshot: Option<&SessionSnapshot>) -> bool {
    let Some(snapshot) = snapshot else {
        return true;
    };
    snapshot.invocations.iter().any(|record| {
        (!record.request.user_message.images().is_empty()
            || !record.request.user_message.uploads().is_empty())
            && record.result.is_none()
            && !record.scheduling.last().is_some_and(|event| {
                matches!(
                    event.stage,
                    InvocationStage::Cancelled
                        | InvocationStage::Injected
                        | InvocationStage::Settled
                )
            })
    })
}

pub use reading::activity::{Drain, GatewayActivity};
pub use reading::event_read::{
    event_error_code, project_events, validate_event_cursor, ConversationEventError, EventProgress,
    ThreadEvent,
};
pub use sending::resumption::{FailureBackoff, FailureRetry};

pub use tools::app_calls::{
    McpAppCall, McpAppContextUpdate, McpAppMessage, McpAppRead, McpAppResource, MAX_APP_CALLS,
    MAX_RESOURCE_META_BYTES,
};

#[cfg(any(test, feature = "test-support"))]
pub fn project_notice_delivery_id_for_test(
    watcher: &ConversationId,
    chat: &str,
    execution: &str,
) -> String {
    sending::project_notices::delivery_id(watcher, chat, execution)
}

#[cfg(any(test, feature = "test-support"))]
#[derive(Clone)]
pub enum TestWriter {
    Person(Initiation, bool),
    Plugin(ExtensionAppId),
    Agent(AgentSource),
    Relayed {
        source: AgentSource,
        _admission: Arc<OwnedMutexGuard<()>>,
    },
    Internal,
}

#[cfg(any(test, feature = "test-support"))]
impl ConversationService {
    pub async fn test_lock_conversations(&self) -> impl Drop + '_ {
        self.inner.conversations.lock().await
    }

    pub async fn test_owner_moves_moving(
        &self,
    ) -> nessa_auth_ports::application::owner_moves::OwnerMoving {
        self.inner.owner_moves.moving().await
    }

    pub fn test_metadata(&self) -> &dyn ConversationRepository {
        self.inner.metadata.as_ref()
    }

    pub fn test_summaries(&self) -> &dyn ConversationSummaries {
        self.inner.summaries.as_ref()
    }

    #[cfg(unix)]
    pub fn test_waiting_thread_reports(&self) -> usize {
        self.inner.sending.thread_reports.waiting()
    }

    pub async fn test_lock_summary_writes(&self, id: &ConversationId) -> OwnedMutexGuard<()> {
        self.inner.records.summary_writes().lock(id).await
    }

    pub fn test_clock_unix_milliseconds(&self) -> u64 {
        self.inner.clock.unix_milliseconds()
    }

    pub async fn test_submit_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: TestWriter,
    ) -> Result<SubmissionReceipt, ConversationError> {
        let writer = match writer {
            TestWriter::Person(initiation, remember) => Writer::Person(initiation, remember),
            TestWriter::Plugin(plugin) => Writer::Plugin(plugin),
            TestWriter::Agent(source) => Writer::Agent(source),
            TestWriter::Relayed { source, _admission } => Writer::Relayed { source, _admission },
            TestWriter::Internal => Writer::Internal,
        };
        self.submit_as(id, caller, execution_id, message, mode, writer)
            .await
            .map_err(SubmitFailure::into_error)
    }

    pub async fn test_resolve_agent(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Agent, ConversationError> {
        Ok(self.resolve(id, caller).await?.agent.clone())
    }

    pub async fn test_live_agent(&self, id: &ConversationId) -> Option<Agent> {
        self.live(id).await.map(|live| live.agent.clone())
    }

    pub async fn test_check_project_message(
        &self,
        source: &super::AgentToolSource,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        self.check_project_message(source, chat).await
    }

    pub async fn test_person_writes(&self, message: PersonMessage) -> Option<impl Drop> {
        self.person_writes(message).await
    }

    pub async fn test_live_app_reviews(
        &self,
        id: &ConversationId,
    ) -> Option<Arc<crate::application::app_reviews::AppReviews>> {
        self.live(id).await.map(|live| live.app_reviews.clone())
    }

    pub async fn test_live_app_epoch(&self, id: &ConversationId) -> Option<u64> {
        self.live(id).await.map(|live| live.app_epoch)
    }

    pub async fn test_fence(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifacts: nessa_artifacts::application::ChatArtifacts,
    ) -> Result<impl Send, ConversationError> {
        self.fence(id, caller, artifacts)
            .await
            .map_err(ConversationError::from)
    }

    pub async fn test_pick_due(&self) -> Duration {
        self.pick_due().await
    }

    pub async fn test_auto_pick(
        &self,
        waiting: &crate::application::WaitingAutoPick,
    ) -> Result<(), ConversationError> {
        self.auto_pick(waiting).await
    }

    pub async fn test_withdraw_asks_of(
        &self,
        id: &ConversationId,
        person: &str,
    ) -> Result<(), ConversationError> {
        self.withdraw_asks_of(id, person).await
    }

    pub async fn test_thread_admission(&self, id: &ConversationId) -> OwnedMutexGuard<()> {
        self.thread_admission(id).await
    }

    pub async fn test_record_summary(
        &self,
        id: &ConversationId,
        next: nessa_session_view::domain::ConversationSummary,
        settled_by_principal: Option<&str>,
    ) -> Result<(), ConversationError> {
        self.record_summary(id, next, settled_by_principal).await
    }

    pub fn test_lease_write(
        source: &crate::application::AgentToolSource,
    ) -> Option<nessa_agent_ports::agent_execution::sessions::LeaseWrite> {
        let caller = source.caller();
        let actor = nessa_agent_ports::agent_execution::permissions::ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .ok()?;
        Some(nessa_agent_ports::agent_execution::sessions::LeaseWrite {
            lease: source.lease_id().clone(),
            turn: Some(source.execution_id().clone()),
            actor,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/close_release.rs"]
mod close_release_tests;

#[cfg(test)]
#[path = "../../tests/conversation/offers_notes.rs"]
mod offers_notes_tests;

#[cfg(test)]
#[path = "../../tests/conversation/retirement.rs"]
mod retirement_tests;

#[cfg(test)]
#[path = "../../tests/conversation/drain.rs"]
mod drain_tests;

#[cfg(test)]
#[path = "../../tests/conversation/faulty_storage.rs"]
mod faulty_storage;

#[cfg(test)]
#[path = "../../tests/conversation/resumption.rs"]
mod resumption_tests;

#[cfg(test)]
#[path = "../../tests/conversation/desktop_stop.rs"]
mod desktop_stop_tests;

#[cfg(test)]
#[path = "../../tests/conversation/parking.rs"]
mod parking_tests;

#[cfg(test)]
#[path = "../../tests/conversation/handoffs.rs"]
mod handoff_tests;

#[cfg(test)]
#[path = "../../tests/conversation/stop_release.rs"]
mod stop_release_tests;

#[cfg(test)]
#[path = "../../tests/conversation/opening_diagnostics.rs"]
mod opening_diagnostics_tests;

#[cfg(test)]
#[path = "../../tests/conversation/principals.rs"]
mod principal_tests;

#[cfg(test)]
#[path = "../../tests/conversation/creation_metadata.rs"]
mod creation_metadata_tests;

#[cfg(test)]
#[path = "../../tests/conversation/approval_mode.rs"]
mod approval_mode_tests;

#[cfg(test)]
#[path = "../../tests/conversation/nudge_ids.rs"]
mod nudge_id_tests;

#[cfg(test)]
#[path = "../../tests/conversation/model_changes.rs"]
mod model_change_tests;

pub struct ObservationPage {
    pub cursor: Option<ConversationObservationCursor>,
    pub max_entries: usize,
}

#[cfg(test)]
mod owner_audit_tests {
    use super::*;
    use crate::domain::Creation;

    #[test]
    fn group_owned_conversation_does_not_fabricate_creator_as_human_actor() {
        let org = OrganizationId::new("org-1").unwrap();
        let creator = PrincipalId::new("alice").unwrap();
        let group = GroupId::new("eng-team").unwrap();
        let id = ConversationId::new("6a1c2d3e-0000-4000-8000-000000000042").unwrap();
        let creation = Creation::new(
            Owner::person(org.clone(), creator.clone()),
            creator.clone(),
            "desktop".to_string(),
            "req-1".to_string(),
            1_700_000_000_000,
        )
        .unwrap();
        let personal = Conversation::restore(
            id.clone(),
            Owner::person(org.clone(), creator.clone()),
            creation.clone(),
            None,
            ConversationModelId::new("default").unwrap(),
            ConversationApprovalMode::parse("ask").unwrap(),
        )
        .unwrap();
        let group_owned = personal.clone().transferred_to(Owner::new(
            org,
            OwnerRef::Group(group.clone()),
        ));

        assert_eq!(
            OwnerAuditInitiator::of(&personal),
            OwnerAuditInitiator::Person(creator.clone())
        );
        assert_eq!(
            OwnerAuditInitiator::of(&group_owned),
            OwnerAuditInitiator::Group(group.clone())
        );
        assert_eq!(OwnerAuditInitiator::of(&group_owned).initiation_label(), "group");
        assert_eq!(OwnerAuditInitiator::System.initiation_label(), "system");

        let group_caller = ConversationCaller::owner_of(&group_owned, "gateway", "resume_owed")
            .expect("group caller");
        assert_ne!(group_caller.principal_id, creator);
        assert_eq!(group_caller.principal_id.as_str(), "group:eng-team");
    }
}
