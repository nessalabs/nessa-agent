mod creating;
mod ending;
mod moving;
mod publishing;
pub(super) mod reading;
mod records;
mod reviewing;
mod sending;
mod sharing;
pub(super) mod tools;
use self::records::SelectionHeld;
use self::sending::mutation::SubmissionPermit;
use super::background_tasks::BackgroundTarget;
use super::metadata_target::{load_conversation, validate_target};
use super::session_key::conversation_session;
use super::source_permits::SourcePermits;
use super::AskedOf;
use super::{
    app_reviews::{AppReviews, ReviewAnswer, ReviewAnswerer, Taken},
    drive_tools::{checked_source, AdmittedPolicies, DriveToolHook, DriveTools},
    environment::{
        confirmed_despite, issue, open_lease, AgentEnd, LeaseIssueError, LeaseRequest, LiveLease,
    },
    live_changes::LiveChanges,
    mcp_apps::{McpAppError, McpAppInitiator, McpAppPorts, McpAppRef},
    placement::Environments,
    provider_sessions::{ProviderSessionErasers, ProviderSessionHandler},
    retries::{Claim, DeletionRetries, Waiting},
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    AgentToolAudit, AttachmentRelease, AttachmentReleaseCause, CatalogueHead,
    ConversationAccessPolicyEvaluator, ConversationAttachments, ConversationCreationAudit,
    ConversationDeletionAudit, ConversationDeletionAuditRecord, ConversationDeletionCause,
    ConversationError, ConversationFileLinkAudit, ConversationFileLinkAuditRecord,
    ConversationFileLinkCause, ConversationFileLinkState, ConversationListing,
    ConversationModeApplication, ConversationModeAudit, ConversationModeAuditPhase,
    ConversationModeRequest, ConversationModeRequestState, ConversationOwnershipState,
    ConversationRepository, ConversationSummaries, ConversationTurnOriginAudit,
    ConversationTurnOriginAuditRecord, DeletionFailures, ListedConversation, ObservationCursor,
    ObservedConversations, OwnerAccess, PairedAccess, PairedParty, Reader, RevisionHold,
    RuntimeReadiness, ShareGrants, StopFailure, SubmittedMessage, UnfinishedDeletions,
};
use crate::application::{AnswerAttempt, ConversationAgentSwitch, SwitchAuditPhase};
use crate::domain::{
    Conversation, ConversationDeletion, Creation, ProviderSessionErasure, ProviderSessionLink,
    ToolSource,
};
use creating::opening_resources::OpeningResources;
pub use creating::owned_threads::CREATE_STEP;
pub use creating::reply_styles::{PinnedStart, ReplyStyleStore};
use futures_util::{future::join_all, FutureExt};
pub use moving::channels::{
    AgentBrief, AgentPlace, ChannelError, ChannelFolders, ChannelListing, ChannelStore,
    CopyRefusal, DefaultChannel, FolderPack, FolderRefusal, HomeBoxHold, HomeBoxes, PlaceWrite,
    PlacedChannel, SeedChunk, SeedState,
};
pub use moving::group_owners::{
    ChannelWork, ChannelWorkStore, ChannelWorkStores, OwnerTransferred, TransferredWork,
};
use nessa_agent_domain::agent_execution::{
    executions::{
        AgentSource, ExecutionId, ExecutionOutcome, GrantInitiator, Initiation, Initiator,
        InvocationKind, InvocationStage, MessageKind,
    },
    leases::{
        AgentWork, EnvironmentRef, LeaseCleanup, LeaseEndCause, SandboxProfile, SandboxProfiles,
    },
    permissions::{
        CustomPermissionCancellationReason, PermissionCancellationReason, PermissionId,
        PermissionOptionId,
    },
    prompts::{
        ArtifactAsk, ImageReference, LinkedFile, McpAppSource, MessageSender, PromptText,
        UploadedFileReference, UserMessage,
    },
    questions::{QuestionChoice, QuestionId},
    sessions::{ExecutionSessionId, SessionId},
};
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};
use nessa_agent_engine::agent_execution::{
    agents::{
        AdmissionEvidence, AdmissionEvidenceFailure, Agent, AttachmentRequest, QueueAdmission,
        QueueRemoval, QueueReorder, SteeringDelivery, SteeringEvidence,
    },
    executions::Submitter,
    sessions::{LeaseCommit, SessionManager},
};
use nessa_agent_ports::agent_execution::commands::MutationPlan;
use nessa_agent_ports::agent_execution::{
    agents::{
        AgentError, AttachmentFailure, AttachmentFailureCode, AttachmentPhase, OwnedLifetime,
    },
    commands::{CreationStorage, CreationTaskFault},
    executions::{
        AdmissionNotice, AfterSaveCheck, AfterSaveRefusal, ExecutionAudit, ExecutionRequest,
        ExecutionUpdate,
    },
    permissions::{
        is_remember_option, ActionContext, ApprovalAttribution, ApprovalBasis, PermissionAnswer,
        PermissionCaller, PermissionCancellationRequest, PermissionRules, QuestionAnswer,
    },
    providers::{
        AgentProvider, ApprovalMode as ProviderApprovalMode, CloseOutcome, OperationCapabilities,
        ProviderIdentity, ProviderOperationStage, SessionConfigurationKind,
    },
    sessions::{
        CommittedCompleteness, CommittedFreshness, CommittedSession, InvocationRecord,
        MessageCommitClock, SessionSnapshot, SessionStorage, SessionStorageLease, StorageError,
    },
};
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{AppNamespace, AuthContext, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_projection::{
    agent_question, agent_review, bound_view, clipped, earlier_turns, question_entry, review_entry,
    CommittedCursor, IntoView, McpToolUis, NoMcpToolUis, Projection, MAX_TEXT,
};
use nessa_protocol::product_contract::generated::MAX_MCP_MESSAGE_BYTES;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary, ConversationTitle,
};
use nessa_session_view::fence_capture::FenceCapture;
use nessa_session_view::nudge;
use nessa_session_view::view::{
    ConversationAgentExit, ConversationApprovalModeChangeStatus,
    ConversationApprovalModeChangeView, ConversationAttachmentEvidenceFailure,
    ConversationAttachmentEvidenceFailureCode, ConversationBound, ConversationCapabilities,
    ConversationDisposition, ConversationEarlier, ConversationLifecycle,
    ConversationLifecyclePhase, ConversationList, ConversationListEntry, ConversationObservation,
    ConversationObservationCursor, ConversationPermission, ConversationQuestion,
    ConversationQuestionEntry, ConversationReorderOutcome, ConversationReviewEntry,
    ConversationReviewKind, ConversationRuntime, ConversationSelectionView,
    ConversationStartupFailure, ConversationStartupFailureCode, ConversationView, DecisionActor,
    ListedPlan, Settlement, SubmissionReceipt,
};
use nessa_types::agents::AgentId;
use nessa_types::app_identity::ExtensionAppId;
pub use publishing::artifact_comments::{
    ArtifactCommentsView, ArtifactRepliesView, CommentAnswer, CommentAsk, CommentReader,
    ShownThread,
};
pub use publishing::artifact_library::{
    LibraryAsk, LibraryCursor, LibraryPage, LibraryReach, LibraryRow, LibrarySort, LIBRARY_APPS,
    LIBRARY_FACETS, LIBRARY_KINDS_ARTIFACTS, LIBRARY_KINDS_CHATS, LIBRARY_SCAN_BUDGET,
    OWNER_ARTIFACT_READ, SHARE_READ,
};
pub use publishing::artifact_opened::OPENED_MARK_FORWARD_MS;
pub use publishing::artifact_readers::{ArtifactAdmission, ArtifactReach};
pub use publishing::artifact_reads::{ArtifactRow, ArtifactText, ArtifactsPage, ReadArtifactError};
pub use publishing::artifacts::{
    artifact_view, AppArtifactSave, ArtifactIndexEntry, ArtifactListing, ArtifactRevise,
    EditArtifactError, MAX_APP_ARTIFACT_BYTES,
};
pub use publishing::publish_file::{
    PublishFileError, PublishOver, PublishedFileAnswer, MAX_DOCUMENT_BYTES, PUBLISH_READ,
};
pub use reading::changes::{ChangesFailure, ConversationChanges};
pub use reading::list_feed::{ChangePage, ListChange, ListChanges, ListScope, LiveRows};
pub use reviewing::decision_helper::{
    DecisionScreenInput, DecisionScreenOutcome, HelperNotesEditInput, HelperProposeRuleInput,
    DECISION_SCREEN_TOOL, HELPER_LIST_PROJECT_ARTIFACTS_TOOL, HELPER_NOTES_EDIT_TOOL,
    HELPER_PROPOSE_RULE_TOOL, HELPER_READ_CHAT_TOOL, HELPER_READ_PROJECT_ARTIFACT_TOOL,
    HELPER_READ_PROJECT_CONTEXT_TOOL, MAX_CHAT_READ_TURNS,
};
pub use reviewing::decision_log::{
    cut_decision_reason, decision_change_records, fold_overview, is_against_recommendation,
    DecisionAgentGuess, DecisionDayBucket, DecisionExplainOutcome, DecisionLogEntry,
    DecisionLogPageResult, DecisionOverview, DecisionOverviewTotals, DecisionProjectSummary,
    DecisionRecentActor, DecisionRecentRow, DecisionRuleQuestionView, ProjectOverviewMeta,
    MAX_DECISION_TAUGHT_BYTES, MAX_LOG_LIMIT, MAX_OVERVIEW_PROJECTS, MAX_OVERVIEW_RECENT,
    OVERVIEW_DAYS,
};
#[cfg(test)]
pub(crate) use reviewing::decision_log::{
    MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS,
};
pub use reviewing::project_rules::{
    format_stale_rule_basis, DecisionExplainedEvent, DecisionHelperHook, ProjectRuleProposalView,
    ProjectRulesRead, RuleChangeNotice, RuleChangeOutcome, RuleChangeRequest, RuleConfirmedEvent,
    PROJECT_RULES_TOOL, RULE_QUESTION_CONFIRM_LABEL, RULE_QUESTION_DECLINE_LABEL,
    RULE_QUESTION_ONCE_LABEL,
};
pub use reviewing::voice_reads::{DecisionForCall, VoiceRead, VoiceReadAnswer, VoiceReadFailure};
pub use sending::host_notes::{HostNoteError, HostNoteGate, HostNoteVerdicts};
pub use sending::mutation::SubmittedCommand;
pub use sending::plans::PlanWriteError;
pub use sending::scheduled_messages::FENCE_LEASE_MS;
pub use sending::scheduled_messages::{
    HistoryGeneration, PlanToken, PreferenceCommandOutcome, PreferenceCommandReceipt,
    PreferenceReading, PreferenceUpdate, ReconcileRetry, RecordedPreference, ScheduleActor,
    ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SelectionChange, SelectionRequest, UnsettledEnable, UsageLimitSnapshot,
};
pub use sending::submission_settlement::SubmissionSettled;
#[cfg(test)]
pub use sending::thread_reports::{report_outcomes_for_test, report_text_for_test};
pub use sending::thread_reports::{
    AwaitedTurn, PendingReport, ReportRegistration, ThreadReport, ThreadReportStore, ThreadTurn,
};
pub use sending::turn_origins::{
    ChainEnd, Device, TurnChain, TurnOrigin, TurnReading, EVENT_SURFACE_PREFIX, MAX_EARLIER_TURNS,
    MAX_TURN_HOPS,
};
pub use sending::turn_outcomes::TurnOutcomeWrite;
pub use sharing::principals::{PrincipalActivity, PrincipalAdmission, PrincipalUsage};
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
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, OnceLock, Weak,
    },
    time::Duration,
};
pub use tools::agent_tools::{
    AccessRequestOutcome, ACCESS_ABOVE_CALLER, ASK_OWNER_TOOL, EDIT_ARTIFACT_TOOL,
    LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, PUBLISH_FILE_TOOL, READ_ARTIFACT_TOOL,
    READ_CHANGES_TOOL, READ_TURN_TOOL, REPLY_TO_ARTIFACT_COMMENT_TOOL, REQUEST_ACCESS_TOOL,
    SET_CHANGE_GUIDE_TOOL, UPDATE_PLAN_TOOL,
};
pub use tools::directory_tools::{
    DirectoryToolAnswer, DirectoryToolRequest, MAX_DIRECTORY_LIST_ENTRIES,
    MAX_DIRECTORY_READ_BYTES, MAX_DIRECTORY_WRITE_BYTES,
};
pub use tools::terminals::{ConversationFolder, TerminalOrigin, TerminalPlace};
pub use tools::workspace_windows::{
    PaneConversation, WindowControlError, WindowControlled, WindowReading, WindowTarget,
    WINDOW_ANSWER_TIMEOUT,
};

use tokio::{
    sync::{
        oneshot, watch, Mutex, Notify, OnceCell, OwnedMutexGuard, OwnedRwLockWriteGuard,
        OwnedSemaphorePermit, RwLock, RwLockReadGuard, Semaphore,
    },
    task::JoinHandle,
};
use uuid::Uuid;

fn provider_approval_mode(mode: ConversationApprovalMode) -> ProviderApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ProviderApprovalMode::Ask,
        ConversationApprovalMode::Auto => ProviderApprovalMode::Auto,
        ConversationApprovalMode::Full => ProviderApprovalMode::Full,
    }
}

/// Most conversations one list returns, applied after the caller's ownership
/// has been checked so that nobody else's conversations take a place in it.
pub const MAX_LISTED_CONVERSATIONS: usize = 500;

/// What a delete spends before it asks the agent about its own record, set by
/// composition from the one budgets table the client derives its wait from
/// (`protocol/defaults/agent-startup-budgets.json`, `deletion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversationDeletionBudgets {
    /// How long stopping a conversation's live agent may take before the stop
    /// is reported unconfirmed. Every stop of one owner takes it — a delete's,
    /// and each owner's in retirement — so there is one bound for stopping.
    /// It bounds how long a delete waits, not how long an agent may take to
    /// stop: a delete's stop still unconfirmed after it is carried on
    /// in-process until it is (`waiting_for`).
    pub stop: Duration,
    /// How long a delete, or an opening, asks again for the lease on a
    /// conversation's saved history before it reports the history still held.
    /// A stopped agent's last handles let go of their lease as the tasks
    /// holding them finish, which is soon after the stop but not at it
    /// (`a_read_right_after_a_persons_close_is_not_busy`,
    /// `an_opening_stops_waiting_for_a_history_lease_at_its_bound`).
    pub history_lease: Duration,
}

/// How many times, when the gateway starts, it tries to finish a deletion
/// that did not finish, and how long it waits before each try after the
/// first, times the number of tries so far. Bounded, so a deletion that
/// cannot finish — its agent will not answer, its history is damaged — is
/// reported and left for the next start rather than retried forever.
const DELETION_ATTEMPTS: u32 = 3;
/// Most owners retirement starts stopping at once. Each stop's own writes take
/// a few milliseconds of the record store's one writer, so this many keep it
/// busy without leaving a stop waiting behind thousands of others' writes for
/// longer than its budget (`retirement_stops_a_bounded_number_of_owners_at_once`).
const RETIRING_AT_ONCE: usize = 64;
const DELETION_RETRY_DELAY: Duration = Duration::from_secs(1);

/// Most agents asked at once, across every delete on this gateway, about their
/// own record of a session. Each ask may launch an agent process; a delete
/// that finds them all taken is left unfinished with
/// [`DeletionFailures::no_agent_slot`] and finished by a later try, rather than
/// waiting beyond its own bound
/// (`agents_asked_at_once_never_exceed_the_bound_and_the_rest_are_left_unfinished`).
const MAX_AGENTS_ASKED_AT_ONCE: usize = 2;
const COMMITTED_HISTORY_READS: usize = 8;

/// Authenticated identity and stable logical action supplied by the gateway boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationCaller {
    pub organization_id: OrganizationId,
    pub principal_id: PrincipalId,
    pub surface_id: String,
    pub action_id: String,
    /// The person a share admitted, when this caller opens a chat as its
    /// owner for them: the one its questions are asked of and answered by.
    /// `None` for everyone who acts as themselves.
    pub person: Option<PrincipalId>,
}
impl ConversationCaller {
    /// Who answers a question as this caller: the person a share admitted,
    /// or else the caller.
    pub fn answerer(&self) -> &PrincipalId {
        self.person.as_ref().unwrap_or(&self.principal_id)
    }

    /// Who owns what this caller makes: the person themselves.
    pub fn owner(&self) -> Owner {
        Owner::person(self.organization_id.clone(), self.principal_id.clone())
    }

    /// The person who acts for `record`, through `surface` under `action`:
    /// how the gateway acts for a conversation when no request is in hand
    /// (resume, recovery, a scheduled send). That is the owner for a
    /// person's work, whoever made it, and the creator for a group's; the
    /// policy still decides each action on that person's closure, read then.
    pub fn owner_of(
        record: &Conversation,
        surface: impl Into<String>,
        action: impl Into<String>,
    ) -> Result<Self, ConversationError> {
        let principal_id = match record.owner().subject() {
            OwnerRef::Person(owner) => owner,
            OwnerRef::Group(_) => record.creation().creator(),
        };
        Ok(Self {
            organization_id: record.organization().clone(),
            principal_id: principal_id.clone(),
            surface_id: surface.into(),
            action_id: action.into(),
            person: None,
        })
    }

    /// The attribution every command on this service records, validated once.
    ///
    /// `ActionContext` bounds the length and refuses a blank, and permits
    /// control characters; `Conversation::check_creator_context` does not. Both
    /// rules are asked here rather than only where a conversation is
    /// constructed, because every one of these commands writes this surface and
    /// action into a durable record — `audit_mapping` carries the action as
    /// `requestId` — and what gets written down must not rewrite a terminal or
    /// split a log line whichever command wrote it. The conversation entity
    /// still asks the same question of its own fields, through the same
    /// function, so there is one rule and not two that have to agree.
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
}
/// What a creation said about the agent it wants.
///
/// Three cases rather than two, because a name this build has no adapter for is
/// not the same as no name at all and must not be turned into one. It is kept
/// as a case instead of being refused where the request is parsed, because a
/// creation for a conversation that already exists reopens it on the agent its
/// own record names and never looks at this at all: the panel sends its
/// remembered choice on every send, close, reorder and permission answer, so
/// refusing the name outright made a name from another build — or from a
/// rolled-back one — fail every one of those in every existing conversation,
/// with no way back but editing the host's settings by hand.
///
/// A misspelling is still not an installation fact, so it keeps its own
/// refusal. It is simply given at the point the name would have been used.
#[derive(Clone, Copy)]
pub enum RequestedAgent {
    Known(AgentId),
    Unknown,
}

/// Optional choices for a new conversation. A repeated conversation identity
/// always reopens its stored selection and ignores these hints.
#[derive(Default)]
pub struct RequestedConversation {
    pub agent: Option<RequestedAgent>,
    pub model: Option<String>,
    pub approval_mode: Option<ConversationApprovalMode>,
    /// Where it runs, as asked: `None` or `here`. Kept as asked: any other
    /// name is refused, since every conversation runs on this gateway
    /// (ADR 1417).
    pub environment: Option<String>,
    /// The channel it is in for its whole life; `None` is the default one.
    pub channel: Option<crate::domain::ChannelId>,
    /// Whether it is a fork. A fork runs here, as its source does, and
    /// names no `environment`; it asks for its source's `channel` too.
    pub fork: bool,
}

/// Server-selected admission limits. Clients cannot choose provider budgets or owner capacity.
///
/// What is here is the same for every agent. The output budget a submission
/// reserves is not: it is the ceiling that agent was configured with, so it
/// travels with the agent, in [`ConversationAgent`].
#[derive(Clone, Copy)]
pub struct ConversationLimits {
    pub max_conversations: usize,
    pub max_input_bytes: usize,
    /// How long an idle agent nobody watches keeps running before it is
    /// parked (`service/parking.rs`); `None` never parks one.
    pub park_after: Option<Duration>,
}
impl ConversationLimits {
    /// Whether `text` is past what one message may say: the one bound a
    /// person's message (in `submit_as`) and an app's (refused early, on
    /// record, in `app_message`) are both held to.
    pub(super) fn past_input_bound(&self, text: &str) -> bool {
        text.len() > self.max_input_bytes
    }
}
/// A small service's limits. The gateway does not use these: it passes
/// `limits.liveConversations` from its configuration.
impl Default for ConversationLimits {
    fn default() -> Self {
        Self {
            max_conversations: 32,
            max_input_bytes: 8192,
            park_after: None,
        }
    }
}

/// Whether a message's text says nothing: blank text is no text. The one
/// reading `submit_as` takes of a person's message, and `app_message` of an
/// app's, which is text only and so refused early when it says nothing.
pub(super) fn blank_text(text: &str) -> bool {
    text.trim().is_empty()
}

/// One agent this server can run conversations on.
///
/// Composition builds one of these per configured agent and the service keeps
/// them all: a conversation is reopened on the agent it was created on, so the
/// agent nobody has selected is still the agent yesterday's conversations need.
#[derive(Clone)]
pub struct ConversationAgent {
    /// Canonical local workspace selected with this exact provider generation.
    /// The execution environment's reported workspace takes precedence remotely.
    pub workspace: Option<String>,
    /// What opens an execution session for it.
    pub provider: Arc<dyn AgentProvider>,
    /// The same durable audit sink injected into the provider and prepared Agent.
    pub execution_audit: Arc<dyn ExecutionAudit>,
    /// The output budget every submission to this agent reserves.
    pub reserved_output_tokens: u32,
    /// Joins this agent's one-time runtime preparation before its provider is
    /// opened on a request path. Per agent rather than one for the server,
    /// because the first-execution scan being paid for belongs to the runtime
    /// this provider launches; a conversation on one agent gains nothing by
    /// waiting for another agent's binary to be scanned. `None` means nothing
    /// prepares this runtime, so the first conversation on it pays the scan
    /// itself — an explicit no-op rather than a wrapper that returns at once.
    pub readiness: Option<Arc<dyn RuntimeReadiness>>,
    /// The sandbox profiles this agent's binding can set up. A lease asks for
    /// one of them; the environment admits it only if it can enforce it too.
    pub sandbox: SandboxProfiles,
}

/// One asynchronous current-generation agent lookup.
pub type ConversationAgentFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<ConversationAgent>, ConversationError>> + Send + 'a>>;

/// Resolves the current provider generation for one cold conversation slot.
///
/// Implementations return an owned configuration so no registry guard crosses
/// storage or provider effects. Existing live slots never call this port.
pub trait ConversationAgentSource: Send + Sync {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_>;
    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a>;
    /// As [`Self::resolve_for`], for a conversation in a stored channel: its
    /// agent is started in `place.folder` and told `place.instructions`. A
    /// source that cannot start an agent anywhere but its own workspace
    /// answers `Unavailable`, and the conversation is opened nowhere.
    fn resolve_in<'a>(
        &'a self,
        _agent: AgentId,
        _model: &'a str,
        _mode: ConversationApprovalMode,
        _place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    /// As [`Self::resolve_for`] or [`Self::resolve_in`], by `brief.place`,
    /// with `brief.style` added to what the agent is told. A source whose
    /// agents take no instructions of Nessa's ignores the style.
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

/// Every agent this server can start, and the one a caller who names none gets.
///
/// One value rather than two parameters, because the two are only valid
/// together: a default that is not among the configured agents would accept a
/// creation this server can never open. Checked here, so that no code holding a
/// [`ConversationAgents`] has to consider the pairing invalid.
#[derive(Clone)]
pub struct ConversationAgents {
    configured: HashSet<AgentId>,
    default_agent: AgentId,
    source: Arc<dyn ConversationAgentSource>,
}
impl ConversationAgents {
    /// # Errors
    /// Returns [`ConversationError::InvalidInput`] when `default_agent` is not
    /// among `agents`, or when any agent reserves no output at all.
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

    /// Construct a current-generation source with its pure configured set and default.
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
    /// Construct a valid target factory for a live model control. Ask is a
    /// provisional catalogue preset, not a native permission-setting command;
    /// the model acknowledgement owns the selected preset.
    async fn resolve_model(
        &self,
        agent: AgentId,
        model: &str,
        brief: &AgentBrief,
    ) -> Result<ConversationAgent, ConversationError> {
        self.resolve_for(agent, model, ConversationApprovalMode::Ask, brief)
            .await
    }
    /// The provider generation for `agent` on `model` under `mode`, started
    /// where the conversation's channel says (`brief.place`), or in the
    /// gateway's workspace for the default channel, and told `brief.style`.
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
/// Whether a read opens a conversation that has no agent live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadOpening {
    /// Open it, as `conversation.read` does: the view then says what the
    /// agent can do.
    Open,
    /// Read only what is live: a conversation nothing has open is folded
    /// from its committed records, read-only, its lifecycle `absent`. A view
    /// subscription reads this way, so following a conversation never
    /// starts its agent again after a close or a stop (row S26).
    LiveOnly,
}
/// Why a command did not get going: the gateway retiring, which refuses
/// every command, or anything else, by its error. Answered
/// [`ConversationError::Unavailable`] when retiring; told apart for a
/// submission, whose app's message is then refused as M10
/// (`docs/design/mcp-app-calls.md`).
#[derive(Debug)]
enum Halt {
    Retired,
    Failed(ConversationError),
    /// Refused by an agent between a failed turn and its recovery, with
    /// nothing taken: offered again, the message finds the agent recovered,
    /// or stuck and the conversation opened again.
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
/// How a submission failed, by how far it got.
#[derive(Debug)]
pub(super) enum SubmitFailure {
    /// The gateway was retiring before the agent was asked to take it:
    /// nothing reached it.
    Retired,
    /// Refused before the agent was asked to take it: nothing reached it.
    NotAsked(ConversationError),
    /// The agent was asked to take it, and this is what came of it: refused,
    /// not settled, or taken without its evidence.
    Asked(ConversationError),
    /// Its own task failed; `asked`, whether the agent had been asked to
    /// take it by then.
    TaskFailed { asked: bool },
}
/// Whether the agent has a submission that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// It does not: refused, or failed, before it was asked, or refused by
    /// the agent.
    NotTaken,
    /// Nobody knows: the agent could not settle it, or the submission's own
    /// task failed once the agent was asked.
    Unknown,
    /// It does, and what failed is the evidence of its taking it.
    Taken,
}
impl Reach {
    /// How far a submission got that failed with `error` once the agent was
    /// asked to take it: read by [`SubmitFailure::reach`], and by the
    /// submission's own task as the agent answers, for what it took.
    fn of_asked(error: &ConversationError) -> Self {
        match error {
            ConversationError::Agent(AgentError::SubmissionUnresolved) => Self::Unknown,
            ConversationError::AdmissionEvidence { .. } => Self::Taken,
            // Saved with the turn, then refused or left unchecked before
            // injection. The contexts went with that turn and are lost with
            // it (C13), not dropped unsent.
            ConversationError::RevokedAfterSave | ConversationError::UnavailableAfterSave => {
                Self::Taken
            }
            _ => Self::NotTaken,
        }
    }
}
impl SubmitFailure {
    /// The one reading of how far a failed submission got, for the contexts
    /// it took and for an app's record of its message.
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
    /// The answer, whatever it got to: a task that failed, or the gateway
    /// retiring, is [`ConversationError::Unavailable`].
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
/// A submitted turn's span, still open, that ends as refused when this is
/// dropped before the agent took the turn: on any early return or failure
/// between its origin being recorded and the agent's answer.
pub(super) struct Unadmitted {
    telemetry: nessa_telemetry::Telemetry,
    conversation: String,
    execution: String,
    clock: Arc<dyn Clock>,
    /// Still waiting on the agent's answer.
    open: bool,
    hand_off: SpanHandOff,
}
impl Unadmitted {
    /// This offer answers for the span of `execution` in `conversation`,
    /// whose start it has just told, from here.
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
    /// What the agent's answer means for the span: open for the execution
    /// audit, left for the next offer, or ended as refused.
    pub(super) fn answered(mut self, delivery: Result<(), &ConversationError>, again: bool) {
        let after = span_after(delivery, again);
        self.hand_off.answered(&after);
        self.open = after == SpanAfter::Refused;
    }
}
/// Who answers for a turn's span between the offers of one send
/// (`submit_supervised`). Each offer's [`Unadmitted`] answers for it while
/// it waits on the agent; an offer refused for now leaves it for the next
/// one; an offer that finds the agent already has the turn hands it to the
/// execution audit. Whatever is left once the last offer is done, nothing
/// was taken, and [`Self::finish`] ends it as refused, once.
///
/// ```text
/// offer ─opened─▶ guard ─answered(OfferedAgain)─▶ left open ─▶ next offer
///                   │                                 │ none takes it
///                   ├─answered(Open): audit's         └─▶ finish: refused
///                   └─answered(Refused)/drop: refused here
/// offer that finds the turn known ─taken_over─▶ audit's
/// ```
#[derive(Clone, Default)]
pub(super) struct SpanHandOff(Arc<AtomicBool>);
impl SpanHandOff {
    /// An offer took the span over: its own guard answers for it, or the
    /// agent already has the turn and its audit does.
    pub(super) fn taken_over(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
    fn answered(&self, after: &SpanAfter) {
        self.0
            .store(*after == SpanAfter::OfferedAgain, Ordering::SeqCst);
    }
    /// After the last offer: end the span as refused if one was left open
    /// and no later offer took it over, whatever that last offer ended as
    /// (refused for now at the deadline, refused before its span, its task
    /// failed).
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
/// What becomes of a submitted turn's span once the agent answered.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SpanAfter {
    /// The agent has the turn, or may: the execution audit tells the rest.
    Open,
    /// Refused for now and offered again: the next offer carries the span
    /// on, and `submit_supervised` ends it should no offer be taken.
    OfferedAgain,
    /// Refused with nothing taken.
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
/// Who writes a submission: the person, or an app of theirs, admitted in an
/// opening of the conversation for one mount.
#[derive(Clone)]
pub(super) enum Writer {
    /// The person, with who their turn is saved as started by: the owner, or
    /// the share grant that admitted it. The flag is whether this membership
    /// may use a remember choice. A grant turn is not offered one.
    Person(Initiation, bool),
    Plugin(ExtensionAppId),
    /// A message from another turn's agent, with gateway-verified origin.
    Agent(AgentSource),
    /// Retain report admission through its supervised queue write.
    ThreadReport {
        source: AgentSource,
        _admission: Arc<OwnedMutexGuard<()>>,
    },
    /// Durable tool outcome, delivered as ordinary model input and hidden from user-message presentation.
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
            Self::Agent(source) | Self::ThreadReport { source, .. } => {
                Initiation::agent(source.clone())
            }
            Self::App { .. } | Self::Internal | Self::Plugin(_) => Initiation::owner(),
            Self::Nudge(initiation) => initiation.clone(),
        }
    }
    /// Whether this message may be offered a remember choice. An app writes
    /// on the owner's surface, so it may. A person's turn may only when the
    /// membership that sent it can use one, and only an owner turn is armed.
    fn offers_remember(&self) -> bool {
        match self {
            Self::Person(_, offered) => *offered,
            Self::Agent(_) | Self::Plugin(_) => false,
            Self::Internal | Self::Nudge(_) => false,
            Self::App { .. } => true,
            Self::ThreadReport { .. } => false,
        }
    }
    fn sender(&self) -> MessageSender {
        match self {
            Self::Person(_, _) => MessageSender::Person,
            Self::Agent(source) | Self::ThreadReport { source, .. } => {
                MessageSender::Agent(source.clone())
            }
            Self::Internal | Self::Nudge(_) => MessageSender::Internal,
            Self::Plugin(plugin) => MessageSender::Plugin(plugin.clone()),
            Self::App { sender, .. } => MessageSender::App(sender.clone()),
        }
    }
    /// Whether an app's message may still go into `live`: its mount not
    /// released, the opening it was admitted in not ended, and that opening
    /// the live one. The person's always may.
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
    /// Whether an app's own apps say, now, that the opening its message was
    /// admitted in ended or its mount was released. Never the person's.
    fn opening_ended(&self) -> bool {
        match self {
            Self::Agent(_) | Self::Plugin(_) => false,
            Self::Person(_, _) | Self::ThreadReport { .. } | Self::Internal | Self::Nudge(_) => {
                false
            }
            Self::App {
                apps, epoch, mount, ..
            } => apps.admit(*epoch, mount).is_err(),
        }
    }
}
/// What one message's offers took from its apps, and the agent they were
/// offered to: kept from a refused offer for the next (`submit_admitted_as`).
/// The agent is named by a weak reference: holding it would keep an agent
/// that closed alive, its history leased, and the opening that replaces it
/// would wait on that lease.
type Carried = Arc<std::sync::Mutex<Option<(std::sync::Weak<LiveConversation>, Taken)>>>;
struct LiveConversation {
    background_target: Option<BackgroundTarget>,
    agent: Agent,
    /// The lease its agent runs under. Every close of the agent goes through
    /// it, so the lease's end is recorded with the close.
    lease: Arc<LiveLease>,
    /// One acknowledged model binding and its configured admission reservation.
    model_budget: Mutex<ModelBudget>,
    projection: Mutex<Projection>,
    watched: Mutex<HashSet<String>>,
    attachment_owner: Mutex<AttachmentOwner>,
    attachment_failure: Arc<OnceLock<(AgentError, bool)>>,
    /// Its MCP Apps' state — the conversation's, kept by the service — and
    /// the epoch of this opening of it.
    app_reviews: Arc<AppReviews>,
    app_epoch: u64,
    /// Who names its agent's tools, when every call that agent makes outside
    /// its Ask-mode floor is asked about; `None` for OpenCode, which admits
    /// no Drive turn.
    tool_source: Option<ToolSource>,
    /// The tool policies of the Drive turns admitted here.
    admitted_policies: Arc<AdmittedPolicies>,
    /// The reviews its last raise to Full could not answer
    /// (`raised_access.rs`), for a replay of that raise.
    unsettled_raise: reviewing::raised_access::UnsettledRaise,
    /// The agent this opening runs, which every turn it settles belongs to.
    opened_agent: AgentId,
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
    fn diagnostic_persisted(&self) -> bool {
        self.attachment_failure
            .get()
            .is_none_or(|(_, persisted)| *persisted)
    }

    // Holding this same owner through await makes a dropped join waiter safe:
    // its original handle stays Running, and every completed waiter sees the
    // retained result. Creation readiness consumes it; ordinary cleanup logs
    // an unexpected host fault and still confirms release through SDK close.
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
/// Preparation failure before a live conversation and attachment owner exist.
///
/// `holds` says whether preparation may still own storage or audit cleanup, or
/// whether a panic left ownership unknowable. A failure that acquired nothing
/// releases its capacity slot; retained ownership keeps the slot for cleanup.
/// Provider attachment failures occur after publication and stay on the SDK's
/// typed attachment lifecycle instead of becoming preparation failures here.
struct OpeningFailure {
    pending_diagnostic: Option<Box<ConversationAgentSwitch>>,
    cause: ConversationError,
    /// Whether what it launched may still be held. Stopping it cannot confirm
    /// otherwise, so a deletion stays unfinished while it does
    /// (`a_failed_opening_holding_what_it_launched_leaves_the_delete_unfinished`).
    holds: bool,
}
struct Slot {
    /// Completion and actual environment cleanup owner. Successful preparation
    /// transfers the lease; failed preparation retains it until release answers.
    acquisition: Arc<OpeningResources>,
    value: OnceCell<Result<Arc<LiveConversation>, OpeningFailure>>,
    ready: Notify,
    started: AtomicBool,
    /// Set when a stop of this owner begins — on the desktop path once it
    /// has the submission lock, before it awaits anything else — and never
    /// cleared: a slot is not reused. From then on a submission hands its
    /// agent no new message (`an_owner_marked_as_stopping_is_handed_no_message`).
    /// A person's close needs none: it holds the submission lock until its
    /// slot is let go.
    stopping: AtomicBool,
    /// When the conversation last showed it was in use: opened or asked for
    /// by a read or a message, or seen busy, followed or with an app call
    /// waiting by the parking sweep. An agent is parked only once this is
    /// `ConversationLimits::park_after` old, or, past the bound on live
    /// agents, the one with the oldest is parked first
    /// (`service/parking.rs`). Unix milliseconds from the service's clock.
    touched: AtomicU64,
    /// Its thread is closed (`close_thread`): it is parked as soon as it is
    /// idle, watched or not.
    ///
    /// Contract: the metadata store (`ConversationRepository::thread_closed`)
    /// is the close's one authority, and this is only its copy for the
    /// parking sweep. Every change writes the store first, then copies the
    /// store's mark as it then stands, under `closing_changes`
    /// (`ConversationService::refresh_closing`). Nothing sets this from a
    /// value it worked out itself, so a close, an opening and a new message
    /// that reopens the thread can interleave in any order and the last copy
    /// still matches the store.
    closing: AtomicBool,
    /// Held while `closing` is copied from the store: one copy at a time.
    closing_changes: tokio::sync::Mutex<()>,
    /// Set once this slot's kept stop waits to be asked again
    /// ([`ConversationService::stop_again_when_accounted`]): one wait a slot.
    asking_again: AtomicBool,
    /// What this slot's agent's latest provider open was offered, `Unknown`
    /// included; `None` until an open asked. Kept with the agent it
    /// describes, so it goes with that agent and no other agent's open
    /// writes it.
    offered: std::sync::Mutex<Option<crate::mcp_servers::application::TeamSession>>,
}
impl Slot {
    fn failed_opening_released(&self) -> bool {
        matches!(self.value.get(), Some(Err(failure)) if failure.pending_diagnostic.is_none())
            && self.acquisition.can_retire()
    }

    // Read the actual SDK/lease owner's resource receipt for this exact Slot,
    // independent of the close diagnostic and any replacement conversation.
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
    /// The conversation is in use at `now_ms`.
    fn touch(&self, now_ms: u64) {
        self.touched.fetch_max(now_ms, Ordering::SeqCst);
    }
    /// How long before `now_ms` the conversation was last in use. A clock
    /// that went back reads as just now.
    fn untouched_for(&self, now_ms: u64) -> Duration {
        Duration::from_millis(now_ms.saturating_sub(self.touched.load(Ordering::SeqCst)))
    }
}
struct Inner {
    input_file_slots: Arc<Semaphore>,
    input_files: Option<Arc<super::InputFileDelivery>>,
    workspace: Option<String>,
    /// Every agent this server can start, and which of them a creation that
    /// names none is made on.
    agents: ConversationAgents,
    storage: Arc<dyn SessionStorage>,
    message_commit_clock: Arc<dyn MessageCommitClock>,
    metadata: Arc<dyn ConversationRepository>,
    creation_audit: Arc<dyn ConversationCreationAudit>,
    mode_audit: Arc<dyn ConversationModeAudit>,
    file_link_audit: Arc<dyn ConversationFileLinkAudit>,
    turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
    deletion_audit: Arc<dyn ConversationDeletionAudit>,
    attachments: Option<Arc<dyn ConversationAttachments>>,
    summaries: Arc<dyn ConversationSummaries>,
    listing: Arc<dyn ConversationListing>,
    /// What this run keeps about each conversation apart from its live
    /// agent: its gates (summary writes, deletions, mode changes, creation
    /// commands, creation decisions)
    /// and what it is still owed, in one record behind one lock.
    records: records::ConversationRecords,
    /// Who is asked to delete an agent's own record of a provider session.
    provider_sessions: ProviderSessionErasers,
    deletion_budgets: ConversationDeletionBudgets,
    /// Where agents run; every opening is leased from it.
    environment: Environments,
    clock: Arc<dyn Clock>,
    /// Acknowledges a source turn's delegation decision before target work.
    agent_tool_audit: OnceLock<Arc<dyn AgentToolAudit>>,
    voice_lease: OnceLock<Arc<dyn super::VoiceLeaseAuthority>>,
    decision_helper_hook: OnceLock<Arc<dyn DecisionHelperHook>>,
    rule_changes: tokio::sync::broadcast::Sender<RuleChangeNotice>,
    connector_use_audit: OnceLock<Arc<dyn crate::application::ConnectorUseAudit>>,
    /// Records each change made from Settings before it is reported.
    /// Unbound refuses those changes.
    settings_audit: OnceLock<Arc<dyn super::SettingsAudit>>,
    /// Fetches restored history before a serving session is opened, so a send
    /// cannot create an empty stream that a later fetch then refuses to replace.
    before_open: OnceLock<Arc<dyn OpenPreparation>>,
    /// Physical source admission owners retain their slot after response loss.
    agent_tool_admissions: Arc<SourcePermits>,
    /// What each person's open desktop windows show, for their agents.
    workspace_windows: Arc<super::WorkspaceWindows>,
    /// Where each open conversation's agent works, for a Run in it.
    workplaces: tools::terminals::AgentWorkplaces,
    /// What changed in each conversation's repository; unbound, every
    /// changes call is refused as unavailable.
    changes: OnceLock<Arc<nessa_changes::application::ChangesService>>,
    /// Acknowledges each person's changes decision before it is served.
    /// Unbound refuses every changes command.
    changes_audit: OnceLock<Arc<dyn super::ChangesAudit>>,
    /// Where each window change is recorded; unbound, every change is refused.
    window_control_audit: OnceLock<Arc<dyn super::WindowControlAudit>>,
    browser_reads: OnceLock<tools::browser_reads::BrowserReadBinding>,
    agent_pages: OnceLock<Arc<dyn super::AgentPages>>,
    /// Agent sends waiting to report their thread's finished turn.
    thread_reports: sending::thread_reports::ThreadReports,
    ownership: OnceLock<creating::owned_threads::Ownership>,
    thread_admission: Arc<Mutex<()>>,
    ownership_preparations: Mutex<HashMap<SessionId, creating::owned_threads::PendingPreparation>>,

    background_tasks: OnceLock<Arc<sending::background_tasks::BackgroundTasks>>,
    /// Where channels, and which conversation is in which, are kept.
    channels: moving::channels::ChannelBinding,
    /// How agents talk; unbound, no agent is told a style.
    reply_styles: creating::reply_styles::ReplyStyleBinding,
    /// Held across a channel coordinator switch's read, audit and write.
    channel_switches: tokio::sync::Mutex<()>,
    /// One-shot continuations after a provider usage limit.
    scheduled_messages: OnceLock<Arc<dyn sending::scheduled_messages::ScheduledMessageStore>>,
    artifact_store: OnceLock<publishing::artifacts::BoundArtifacts>,
    live_docs: OnceLock<Arc<nessa_docs::application::LiveDocs>>,
    publishing: tokio::sync::Semaphore,
    /// Where telemetry goes. Unbound, or bound off, emits nothing.
    telemetry: OnceLock<nessa_telemetry::Telemetry>,
    /// What each credential was issued to, for telling which device sent a
    /// turn. Unbound reads every device as unknown.
    credential_devices: OnceLock<Arc<dyn nessa_auth::application::pairing::CredentialDeviceSource>>,
    browser_acts: OnceLock<Arc<tools::browser_act::BrowserActs>>,
    /// The one read of group membership, for lists of work a group owns.
    /// Unbound, a person reaches only their own.
    group_closure: OnceLock<Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>>,
    app_reaches: OnceLock<Arc<dyn nessa_auth::application::app_credential::AppReaches>>,
    team_profiles: OnceLock<crate::application::agent_profiles::TeamProfiles>,
    resource_shares: OnceLock<Arc<dyn crate::application::ResourceShares>>,
    org_links: OnceLock<Arc<dyn crate::application::OrgLinkStore>>,
    issue_shares: OnceLock<Arc<dyn crate::application::IssueShareAdmission>>,
    /// Every share write takes the write side; every check of a person a
    /// share lets use a chat takes the read side, with the registry's steady
    /// side first, and starts what it admits before letting go
    /// (`shared_use`).
    share_guard: Arc<tokio::sync::RwLock<()>>,
    /// The registry held still across such a check. Unbound, no group
    /// membership can change anyway.
    registry_fence: OnceLock<Arc<dyn nessa_auth::application::ports::RegistryFence>>,
    /// The share rows that reach a chat, for the end times its shared turns
    /// rest on. The policy reads them itself for every decision.
    share_rows: OnceLock<Arc<dyn nessa_auth::application::resource_shares::ShareRows>>,
    /// Woken when a shared turn starts or the registry moves, so the turns
    /// shares started are asked again (`shared_use::settle_shared_turns`).
    shared_turns: Arc<Notify>,
    /// Written for every change of owner, a channel's with all its
    /// conversations as one: two transfers never interleave, and a
    /// conversation made in a channel follows the owner the channel has once
    /// any transfer running has finished. Read by a write of work another
    /// store keeps under a channel's project (`owners_steady`), so a
    /// transfer's check of that work and its move are one step.
    owner_moves: OwnerMoves,
    /// Stores that keep work under a channel's project for its owner.
    channel_work: OnceLock<moving::group_owners::ChannelWorkStores>,
    /// Where each settled turn's sign-in outcome goes. Unbound reports nothing.
    sign_in_reports: OnceLock<Arc<dyn super::sign_in_reports::AgentSignInReports>>,
    /// Cedar for the gateway usage-limit preference. Unbound refuses the change.
    preference_policy:
        OnceLock<Arc<dyn super::usage_limit_policy::UsageLimitPreferencePolicyEvaluator>>,
    /// Wakes the continuation loop when a row is accepted or the preference changes.
    schedule_wakeup: Arc<Notify>,
    /// Wakes auto-pick when an ask is kept, paused or resumed, or an owner's
    /// decision settings change (`auto_picks.rs`).
    auto_pick_wakeup: Notify,
    screening_wakeup: Notify,
    owed_helper_turns_wakeup: Notify,
    helper_creation: tokio::sync::Mutex<()>,
    /// Asks auto-pick could not send, with when to try again and how many
    /// tries failed: kept here only, so a restart tries each at once.
    auto_pick_failures: std::sync::Mutex<HashMap<String, (u64, u32)>>,
    /// One open `decision` span per waiting ask (`decision_traces.rs`).
    decision_traces: reviewing::decision_traces::DecisionTraces,
    /// Settlement plans that did not commit. The schedule database holds the
    /// same debt when it accepted the write. This map is the copy written
    /// when that write failed, so this process still retries it. A crash
    /// drops it; the next start's catch-up plans every owner.
    reconcile_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    /// A submit or an outcome whose retry row did not commit. Keyed by
    /// execution id. The same backoff as a reconcile debt. A crash drops it;
    /// the submitting row is still due, and the next pass records the retry.
    submit_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    /// Decides every command's admission to a conversation.
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    limits: ConversationLimits,
    conversations: Mutex<HashMap<ConversationId, Arc<Slot>>>,
    /// Places held by creations between their capacity check and their slot:
    /// a creation writes its metadata and audit in between, so two creations
    /// of different conversations at the last place must not both pass the
    /// check and one then be refused after it was saved. Taken only under the
    /// `conversations` lock, and counted by every capacity check there.
    creating: AtomicUsize,
    retirement: OnceLock<ActionContext>,
    admission: Arc<RwLock<()>>,
    /// Releases the admission a drain holds closed (`server.drain`), while
    /// one does.
    drain: std::sync::Mutex<Option<oneshot::Sender<()>>>,
    // Counts stop passes, bumped the moment one is decided and before it waits
    // for anything. An opening parked waiting for the runtime has to learn about
    // teardown from something other than the lock it is blocking, and a count
    // rather than a flag means a transient stop can pass through without
    // leaving the gateway permanently fenced.
    stops: watch::Sender<u64>,
    // Set once, when the service is retired, and never reset. What a delete
    // waits on — a stop, the history's lease, an agent being asked — ends on
    // this and not on `stops`: a desktop quit's pass that stops agents without
    // stopping admission is no reason to give up a person's delete
    // (`a_desktop_stop_leaves_a_delete_asking_its_agent_alone`,
    // `a_shutdown_ends_a_delete_waiting_to_stop_or_to_lease_and_it_is_left_unfinished`).
    retired: watch::Sender<bool>,
    /// Deletions this run left unfinished for a reason that can change while
    /// it runs, carried on by it.
    retries: Arc<DeletionRetries>,
    /// Permits for asking agents about their own record of a session.
    agents_asked: Arc<Semaphore>,
    /// Where a view finds the UI an MCP call's tool declared.
    tool_uis: Arc<dyn McpToolUis>,
    /// What an MCP App's calls go through; `None` with no MCP servers.
    mcp_apps: Option<McpAppPorts>,
    /// Wakes view subscriptions when a live fact of a view changes; committed
    /// records wake them through the SDK's own watch.
    live_changes: Arc<LiveChanges>,
    /// MCP App calls running, across every caller: each holds one of these
    /// on its own task until that task ends, so a caller that goes and comes
    /// back cannot leave calls running past the bound.
    app_calls: Arc<Semaphore>,
    /// Principal command receipts. Composition binds the shared record runtime.
    /// Absent storage refuses command admission rather than skipping the receipt.
    commands: Arc<OnceLock<Arc<dyn CreationStorage>>>,
    /// The share grants a waiting note's author is checked against before a
    /// turn takes it. Composition binds the gateway's table; without one, a
    /// grant's note is never checked and waits, and an owner's is taken.
    note_authors: Arc<OnceLock<Arc<dyn super::ShareGrants>>>,
    /// The host's gate for the notes it marks (`host_notes`).
    note_gate: Arc<OnceLock<Arc<dyn HostNoteGate>>>,
    /// Where a conversation that may have unfinished turns is marked
    /// (`resumption`). Unbound, nothing is marked or resumed.
    unfinished_turns: OnceLock<Arc<dyn super::UnfinishedTurns>>,
    /// The marks as they were read once after this start, into `records`:
    /// by resumption, or by a principal's gate first if it is used sooner
    /// (`resumption::load_unfinished_marks`).
    loaded_marks: tokio::sync::OnceCell<sending::resumption::LoadedMarks>,
    /// How long a failure's retry waits (`resumption`), bound with the marks.
    failure_backoff: OnceLock<sending::resumption::FailureBackoff>,
    /// Woken when a failure retry is scheduled, so the retry loop waits for
    /// the new earliest one.
    retry_scheduled: tokio::sync::Notify,
    /// What checks a Drive grant's tools. Composition binds it; until then
    /// no Drive turn is admitted (`drive_policy_unenforceable`).
    drive: Arc<OnceLock<DriveTools>>,
    /// This computer's directory grants (`bind_directory_access`).
    directory: Arc<OnceLock<Arc<super::DirectoryAccess>>>,
    directory_files: OnceLock<Arc<dyn super::DirectoryFiles>>,
    folder_files: OnceLock<Arc<dyn super::FolderFiles>>,
    app_holdings: OnceLock<Arc<dyn super::AppHoldings>>,
    named_file_nudges: OnceLock<Arc<dyn super::NamedFileNudgeAudit>>,
    /// What getting each conversation's cloud machine ready is doing
    /// (`bind_setup_steps`); unbound, no view lists any.
    setup: OnceLock<Arc<super::SetupSteps>>,
    /// Remembered permission rules. Unbound, no turn is offered a remember
    /// choice and no review is answered by a rule.
    permission_rules: Arc<OnceLock<Arc<dyn PermissionRules>>>,
    /// The deletion inventory, asked after a tombstone commits. Unbound, a
    /// delete still fences and finishes; the inventory is unchanged.
    fence_capture: Arc<OnceLock<Arc<dyn FenceCapture>>>,
    /// Governed principals' gates: what each keeps and runs, and whether it
    /// is fenced (`principals`).
    principals: sharing::principals::Principals,
}
/// Fetches one conversation's restored history before its serving session exists.
pub trait OpenPreparation: Send + Sync {
    fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError>;
}

/// Owns Agents independently of authenticated socket lifetimes. Clones share all owners.
#[derive(Clone)]
pub struct ConversationService {
    inner: Arc<Inner>,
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
/// Terminal settlement contains both polling faults and external panic payloads.
/// Destructors are external code too: retain the caught payload rather than
/// letting its destruction escape settlement
/// (`terminal_panic_payload_ownership_preserves_settlement`).
async fn contain_mode_terminal<T>(effect: impl Future<Output = T>) -> Result<T, ()> {
    match AssertUnwindSafe(effect).catch_unwind().await {
        Ok(value) => Ok(value),
        Err(payload) => {
            mem::forget(payload);
            Err(())
        }
    }
}
/// Correlate a retained pending envelope with the loaded conversation, before
/// it can authorize cleanup or be joined into a publication.
/// `terminal_pending_query_is_correlated_before_cleanup_and_publication`.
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

/// A retained request is settled only for someone the policy lets act on the
/// conversation now, whoever owns it: a transfer keeps a mover's request, and a
/// row naming a stranger is refused as uncertain.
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
/// What a reader of the gateway log is told about a failed provider opening.
/// Kept apart from the tracing call so the wording has its own regression.
#[derive(Debug, PartialEq, Eq)]
struct OpeningFailureReport {
    /// Constant summary line.
    message: &'static str,
    /// Startup step that ran out of budget, when the failure names one.
    phase: Option<&'static str>,
    /// Whether that step was restoring saved context or opening a new one.
    /// None when the failure does not say which.
    session: Option<&'static str>,
}
// The opening gate covers both a first `session/new` and a `session/resume` of
// saved context. Only a startup deadline carries which of the two it was, so
// every other failure is reported as an opening failure rather than claimed to
// be a restoration: that claim sent readers looking for a snapshot that need
// not exist. The step and the context are separate facts — a restoration can
// run out of budget before `session/resume` is even sent — so both come from
// the error rather than one being inferred from the other.
fn opening_failure_report(error: &AgentError) -> OpeningFailureReport {
    match error {
        AgentError::StartupDeadline(step) => OpeningFailureReport {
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
fn report_opening_failure(id: &ConversationId, error: &AgentError) {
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
pub(super) fn attachment_failure_message(code: AttachmentFailureCode) -> String {
    match code {
        AttachmentFailureCode::Audit => "Required attachment audit was not acknowledged.".into(),
        AttachmentFailureCode::Provider => "The agent provider could not attach.".into(),
        AttachmentFailureCode::Storage => "Attachment state could not be saved.".into(),
        AttachmentFailureCode::Cleanup => "Attachment cleanup could not be confirmed.".into(),
        AttachmentFailureCode::AgentUnavailable => {
            "This gateway does not offer the conversation's agent right now.".into()
        }
        AttachmentFailureCode::ContextNotRestored => {
            "The agent could not reopen this chat's saved session.".into()
        }
        AttachmentFailureCode::AgentExited(exit) => match (exit.code, exit.signal) {
            (Some(code), _) => format!("Agent stopped at start (exit code {code})"),
            (None, Some(signal)) => {
                format!("Agent stopped at start (signal {signal})")
            }
            (None, None) => "Agent stopped at start".into(),
        },
    }
}
fn lifecycle_view(agent: &Agent) -> ConversationLifecycle {
    let status = agent.attachment_status();
    let phase = match status.phase() {
        AttachmentPhase::Absent => ConversationLifecyclePhase::Absent,
        AttachmentPhase::Waiting | AttachmentPhase::Starting => {
            ConversationLifecyclePhase::Starting
        }
        AttachmentPhase::Attached => ConversationLifecyclePhase::Attached,
        AttachmentPhase::Failed(_) => ConversationLifecyclePhase::Failed,
    };
    let failure_view = |failure: &AttachmentFailure| {
        let code = failure.code();
        ConversationStartupFailure {
            code: match code {
                AttachmentFailureCode::Audit => ConversationStartupFailureCode::Audit,
                AttachmentFailureCode::Provider => ConversationStartupFailureCode::Provider,
                AttachmentFailureCode::Storage => ConversationStartupFailureCode::Storage,
                AttachmentFailureCode::Cleanup => ConversationStartupFailureCode::Cleanup,
                AttachmentFailureCode::AgentUnavailable => {
                    ConversationStartupFailureCode::AgentUnavailable
                }
                AttachmentFailureCode::ContextNotRestored => {
                    ConversationStartupFailureCode::ContextNotRestored
                }
                AttachmentFailureCode::AgentExited(_) => {
                    ConversationStartupFailureCode::AgentExited
                }
            },
            exit: match code {
                AttachmentFailureCode::AgentExited(exit) => Some(ConversationAgentExit {
                    code: exit.code,
                    signal: exit.signal,
                }),
                _ => None,
            },
            message: attachment_failure_message(code),
        }
    };
    ConversationLifecycle {
        phase,
        failure: status.failure().map(failure_view),
        evidence_failure: status.evidence_failure().map(|_| {
            ConversationAttachmentEvidenceFailure {
                code: ConversationAttachmentEvidenceFailureCode::Audit,
                message: attachment_failure_message(AttachmentFailureCode::Audit),
            }
        }),
    }
}
/// Every port the service calls, constructed by composition and substituted in
/// tests. Grouped rather than passed one by one, so that adding one does not
/// add another positional argument at every call site.
pub struct ConversationDependencies {
    pub input_files: Option<Arc<super::InputFileDelivery>>,
    /// Every configured agent, and the one a caller that names none gets.
    pub agents: ConversationAgents,
    pub storage: Arc<dyn SessionStorage>,
    pub message_commit_clock: Arc<dyn MessageCommitClock>,
    pub metadata: Arc<dyn ConversationRepository>,
    pub creation_audit: Arc<dyn ConversationCreationAudit>,
    pub mode_audit: Arc<dyn ConversationModeAudit>,
    /// Records that a message pointed the agent at files on this machine.
    /// Not optional: a message may name a path on any gateway, so there is no
    /// configuration under which that grant goes unrecorded.
    pub file_link_audit: Arc<dyn ConversationFileLinkAudit>,
    /// Records where each submission came from, before it is admitted. Not
    /// optional, for the same reason as `file_link_audit`: every gateway
    /// takes messages.
    pub turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
    /// Records who deleted a conversation, before any of it is erased.
    pub deletion_audit: Arc<dyn ConversationDeletionAudit>,
    /// `None` when this gateway keeps no uploads: every image is then refused.
    pub attachments: Option<Arc<dyn ConversationAttachments>>,
    /// What a list of conversations shows about each one.
    pub summaries: Arc<dyn ConversationSummaries>,
    /// Which of one owner's conversations a list shows, read from ownership,
    /// tombstones and summaries without reading anybody else's.
    pub listing: Arc<dyn ConversationListing>,
    /// Each agent's way of deleting its own record of a provider session,
    /// asked when a conversation on that agent is deleted.
    pub provider_sessions: ProviderSessionErasers,
    /// How long a delete waits to stop the agent and to lease the history.
    pub deletion_budgets: ConversationDeletionBudgets,
    /// Where conversations' agents run, under a lease each: always here;
    /// a conversation an older build placed elsewhere is refused.
    pub environment: Environments,
    pub clock: Arc<dyn Clock>,
    /// Decides who may locate, act on and read a conversation: every
    /// command's admission asks it ([`OwnerAccess`]).
    pub access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
}
/// What a host chose for one of the agent's questions.
///
/// Named rather than a tuple because each part means something different to
/// the agent: which question this answers, what was chosen from what it
/// offered, and any words the answerer typed instead.
#[derive(Clone, Debug)]
pub struct QuestionChoiceInput {
    /// The question this answers.
    pub key: String,
    /// Option values chosen, which that question must have offered.
    pub values: Vec<String>,
    /// Words of the answerer's own, only where the question invited them.
    pub own_words: Option<String>,
}

/// The reviews `agent`'s live invocation waits on, oldest first, as a view
/// lists them. The live owner says which wait and what each shows; a review
/// is listed once its request is on record in `snapshot` exactly as it waits
/// (the SDK admits an answer only to a recorded request), and not if the
/// owner cannot show it as what it is ([`agent_review`]). An unreadable
/// owner lists none.
fn agent_review_entries(
    agent: &Agent,
    snapshot: Option<&SessionSnapshot>,
) -> Vec<ConversationReviewEntry> {
    let reviews = agent.pending_reviews().unwrap_or_default();
    if reviews.is_empty() {
        return Vec::new();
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
    reviews
        .iter()
        .filter(|review| {
            recorded
                .get(&(&review.execution_id, &review.id))
                .is_some_and(|(tool, input, options)| {
                    **tool == review.tool_id
                        && **options == review.options
                        && input.name == review.content.tool_name()
                        && input.arguments_json == review.content.arguments_json()
                })
        })
        .filter(|review| agent_review(review).is_some())
        .map(|review| {
            review_entry(
                &review.content.key(),
                ConversationReviewKind::Harness,
                review.content.tool_name(),
            )
        })
        .collect()
}

/// The questions `agent`'s live invocation waits on, oldest first, as a view
/// lists them. The live owner says which wait and what each asks; one is
/// listed once its ask is on record in `snapshot` exactly as it waits (the
/// SDK admits an answer only to a recorded ask). An unreadable owner lists
/// none.
fn agent_question_entries(
    agent: &Agent,
    snapshot: Option<&SessionSnapshot>,
    shown: &dyn Fn(Option<&str>) -> bool,
) -> Vec<ConversationQuestionEntry> {
    question_entries(
        &agent.pending_questions().unwrap_or_default(),
        snapshot,
        shown,
    )
}

fn question_entries(
    questions: &[nessa_agent_domain::agent_execution::permissions::PendingQuestion],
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
        .filter(|pending| {
            recorded
                .get(&(&pending.execution_id, &pending.id))
                .is_some_and(|(asked, initiator)| **asked == *pending.question && shown(*initiator))
        })
        .map(|pending| question_entry(&pending.key(), pending.question.message()))
        .collect()
}

/// The export cut's hold on admission. Dropping it lets the next command in.
pub struct ExportAdmission {
    _guard: OwnedRwLockWriteGuard<()>,
    retired: watch::Receiver<bool>,
}

impl ExportAdmission {
    /// Whether [`ConversationService::retire`] signaled while this hold
    /// still owns admission. Retirement is waiting on the same lock.
    pub fn retirement_signaled(&self) -> bool {
        *self.retired.borrow()
    }
}

/// Why an export hold was not granted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportHoldFailure {
    /// The gateway is retiring.
    Retired,
}

impl ConversationService {
    /// Canonical approval selection when creation supplies no override.
    pub fn default_creation_approval_mode() -> ConversationApprovalMode {
        ConversationApprovalMode::Ask
    }

    /// Own every configured agent, and the one a caller gets by default. No
    /// MCP call shows a UI: see [`Self::with_tool_uis`].
    pub fn new(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
    ) -> Result<Self, ConversationError> {
        Self::with_tool_uis(dependencies, limits, workspace, Arc::new(NoMcpToolUis))
    }
    /// As [`Self::new`], with each MCP call's UI looked up in `tool_uis` when
    /// a view is read. No MCP App is admitted: see [`Self::with_mcp_apps`].
    pub fn with_tool_uis(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
        tool_uis: Arc<dyn McpToolUis>,
    ) -> Result<Self, ConversationError> {
        Self::build(dependencies, limits, workspace, tool_uis, None)
    }
    /// As [`Self::with_tool_uis`], with MCP Apps' calls answered through
    /// `apps`.
    pub fn with_mcp_apps(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
        tool_uis: Arc<dyn McpToolUis>,
        apps: McpAppPorts,
    ) -> Result<Self, ConversationError> {
        Self::build(dependencies, limits, workspace, tool_uis, Some(apps))
    }
    fn build(
        dependencies: ConversationDependencies,
        limits: ConversationLimits,
        workspace: Option<String>,
        tool_uis: Arc<dyn McpToolUis>,
        mcp_apps: Option<McpAppPorts>,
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
        // The input bound is never larger than what the protocol carries of
        // a message, the person's or an app's (`MAX_MCP_MESSAGE_BYTES`, held
        // equal to `conversation.send`'s by the generator).
        if workspace.as_ref().is_some_and(|value| value.len() > 4096)
            || limits.max_conversations == 0
            || limits.max_input_bytes == 0
            || limits.max_input_bytes > MAX_MCP_MESSAGE_BYTES
        {
            return Err(ConversationError::InvalidInput);
        }
        Ok(Self {
            inner: Arc::new(Inner {
                input_file_slots: Arc::new(Semaphore::new(16)),
                workspace,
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
                records: Default::default(),
                provider_sessions,
                deletion_budgets,
                environment,
                clock,
                agent_tool_audit: OnceLock::new(),
                voice_lease: OnceLock::new(),
                decision_helper_hook: OnceLock::new(),
                rule_changes: tokio::sync::broadcast::channel(64).0,
                connector_use_audit: OnceLock::new(),
                before_open: OnceLock::new(),
                settings_audit: OnceLock::new(),
                agent_tool_admissions: Arc::new(SourcePermits::new(
                    super::MAX_AGENT_TOOL_ADMISSIONS,
                )),
                workspace_windows: super::WorkspaceWindows::new(),
                workplaces: Default::default(),
                changes: OnceLock::new(),
                changes_audit: OnceLock::new(),
                window_control_audit: OnceLock::new(),
                browser_reads: OnceLock::new(),
                agent_pages: OnceLock::new(),
                thread_reports: Default::default(),
                ownership: OnceLock::new(),
                thread_admission: Arc::new(Mutex::new(())),
                ownership_preparations: Mutex::new(HashMap::new()),
                background_tasks: OnceLock::new(),
                channels: Default::default(),
                reply_styles: Default::default(),
                channel_switches: tokio::sync::Mutex::new(()),
                scheduled_messages: OnceLock::new(),
                artifact_store: OnceLock::new(),
                live_docs: OnceLock::new(),
                publishing: tokio::sync::Semaphore::new(publishing::publish_file::MAX_PUBLISHES),
                credential_devices: OnceLock::new(),
                browser_acts: OnceLock::new(),
                group_closure: OnceLock::new(),
                app_reaches: OnceLock::new(),
                team_profiles: OnceLock::new(),
                resource_shares: OnceLock::new(),
                org_links: OnceLock::new(),
                issue_shares: OnceLock::new(),
                share_guard: Arc::new(tokio::sync::RwLock::new(())),
                registry_fence: OnceLock::new(),
                share_rows: OnceLock::new(),
                shared_turns: Arc::new(Notify::new()),
                owner_moves: Default::default(),
                channel_work: OnceLock::new(),
                telemetry: OnceLock::new(),
                preference_policy: OnceLock::new(),
                sign_in_reports: OnceLock::new(),
                schedule_wakeup: Arc::new(Notify::new()),
                auto_pick_wakeup: Notify::new(),
                screening_wakeup: Notify::new(),
                owed_helper_turns_wakeup: Notify::new(),
                helper_creation: tokio::sync::Mutex::new(()),
                auto_pick_failures: std::sync::Mutex::default(),
                decision_traces: reviewing::decision_traces::DecisionTraces::default(),
                reconcile_retry_owed: std::sync::Mutex::default(),
                submit_retry_owed: std::sync::Mutex::default(),
                access_policy,
                limits,
                conversations: Mutex::new(HashMap::new()),
                creating: AtomicUsize::new(0),
                retirement: OnceLock::new(),
                admission: Arc::new(RwLock::new(())),
                drain: std::sync::Mutex::new(None),
                stops: watch::channel(0).0,
                retired: watch::channel(false).0,
                agents_asked: Arc::new(Semaphore::new(MAX_AGENTS_ASKED_AT_ONCE)),
                retries: Arc::new(DeletionRetries::default()),
                tool_uis,
                mcp_apps,
                live_changes: Arc::default(),
                app_calls: Arc::new(Semaphore::new(tools::app_calls::MAX_APP_CALLS)),
                commands: Arc::new(OnceLock::new()),
                note_authors: Arc::new(OnceLock::new()),
                note_gate: Arc::new(OnceLock::new()),
                unfinished_turns: OnceLock::new(),
                loaded_marks: tokio::sync::OnceCell::new(),
                failure_backoff: OnceLock::new(),
                retry_scheduled: tokio::sync::Notify::new(),
                drive: Arc::new(OnceLock::new()),
                directory: Arc::new(OnceLock::new()),
                directory_files: OnceLock::new(),
                folder_files: OnceLock::new(),
                app_holdings: OnceLock::new(),
                named_file_nudges: OnceLock::new(),
                setup: OnceLock::new(),
                permission_rules: Arc::new(OnceLock::new()),
                fence_capture: Arc::new(OnceLock::new()),
                principals: sharing::principals::Principals::default(),
            }),
        })
    }

    /// Whether `caller` may see conversation `id`: the same check a read
    /// makes, without opening or folding anything. Issues use it before a
    /// conversation is put on one (nessa-agent#1540).
    pub async fn admits_viewer(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        self.check_view_access(id, caller).await
    }

    async fn check_view_access(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        Ok(())
    }

    /// Bind what tells each conversation's view how its cloud machine is
    /// being made ready; the same steps its machine's connector is given.
    /// A second bind is ignored.
    pub fn bind_setup_steps(&self, steps: Arc<super::SetupSteps>) {
        steps.publish_to(self.inner.live_changes.clone());
        let _ = self.inner.setup.set(steps);
    }

    /// Bind the remembered permission rules. A second bind is ignored.
    /// Unbound, reviews are asked and no remember choice is offered.
    pub fn bind_permission_rules(&self, rules: Arc<dyn PermissionRules>) {
        let _ = self.inner.permission_rules.set(rules);
    }

    /// Bind the deletion inventory recorded after a tombstone commits. A
    /// second bind is ignored. Unbound, a delete still fences and finishes.
    /// Send this service's telemetry through `telemetry`. A second bind is
    /// ignored. Unbound, nothing is emitted.
    pub fn bind_telemetry(&self, telemetry: nessa_telemetry::Telemetry) {
        let _ = self.inner.telemetry.set(telemetry);
    }
    /// Where this service's telemetry goes: off until bound.
    pub(crate) fn telemetry(&self) -> nessa_telemetry::Telemetry {
        self.inner.telemetry.get().cloned().unwrap_or_default()
    }

    /// Whether `caller` may list the catalogue `owner` holds. Cedar's
    /// `owner.list` is the decision. This is the built-in catalogue that
    /// holds the peer replicas.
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

    /// Whether `caller` may read a chat in `owner`'s catalogue. Cedar's
    /// `owner.read` checks the built-in catalogue's owner, organization and
    /// namespace for this replica.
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
                // A replica is not a local thread, so who created it is not
                // what this read asks.
                created_by: None,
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

    /// The access policy, as every command's admission asks it.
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

    /// The policy's yes for a question the live turn `execution` asked, its
    /// asker read from the session's record of that turn; `None` when it is
    /// not `caller`'s.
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
        let snapshot = live.agent.session_manager().snapshot().await;
        let initiator = snapshot.as_ref().and_then(|snapshot| {
            snapshot
                .invocations
                .iter()
                .find(|invocation| &invocation.request.execution_id == execution)
                .and_then(asked_of)
        });
        Ok(self.access().asked_of(&record, initiator, caller)?)
    }

    /// [`Self::ask_is_for`] over the rows of one list, each distinct
    /// question decided once.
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
            // Ended, however it ended: its apps too. Every stop ends them
            // first, by whoever stopped it; this is for any other way out,
            // and does nothing to apps already ended.
            if let Some(Ok(live)) = slot.value.get() {
                self.end_apps(id, live, &McpAppInitiator::System);
            }
        }
    }
}

/// Whether an agent's end lets its conversation's VM stop: parked idle
/// (which an agent that closed its thread is, at once), or closed with its
/// conversation. Not a suspend that opens it again at once (a handoff, an
/// agent reopened for a message), nor a lost connection or the gateway's
/// own stop, which the next opening picks up as it was.
/// Why a message closes its conversation's agent to open it again.
#[derive(Clone, Copy, Debug)]
enum Reopen {
    /// It stopped itself, or is stuck at a mode it lost.
    Ended,
    /// It was offered other MCP servers than the chat reaches now.
    ReachMoved,
}

/// Who stops an owner, by whom its apps are ended, and the cause its lease's
/// end records.
#[derive(Clone, Copy)]
struct StopBy<'a> {
    actor: &'a ActionContext,
    ended_by: &'a McpAppInitiator,
    cause: LeaseEndCause,
    /// Only the gateway's own retirement and a mode recovery, which opens the
    /// agent again at once, suspend; every other stop is final.
    end: AgentEnd,
}

/// Whether a stop let its agent go: it closed, or it confirmed the cleanup
/// and only saving the record of it failed.
fn let_go(stopped: &Result<(), AgentError>, resources: Option<LeaseCleanup>) -> bool {
    match stopped {
        Ok(()) => true,
        Err(error) => confirmed_despite(error, resources).is_some(),
    }
}

/// Whether a confirmed close releases its slot here.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfirmedClose {
    /// The slot goes once the close is confirmed.
    ReleaseSlot,
    /// The slot stays. The caller lets the uploads go, then releases it.
    HoldSlot,
    /// Acknowledged deletion intent hands the history writer into erasure.
    /// Ownership itself waits for the actual erased tombstone acknowledgement.
    EraseHistory,
}

/// Whether a pass of stops can meet a submission still being admitted.
#[derive(Clone, Copy)]
enum Submissions {
    /// Admission is open: each owner's stop is ordered with its submissions
    /// under the submission lock ([`ConversationService::stop_after_submissions`]).
    Admitted,
    /// Retirement fenced admission and waited for it: nothing is being
    /// admitted, or what still is after that wait is stopped regardless.
    Drained,
}

/// What a deletion left unfinished with `failures` is waiting for, when it is
/// something this run can see change: an agent slot; or a release — the
/// conversation's agent confirming a stop that ran past the stop budget, or
/// the history's lease let go. `None` for anything else, which only the next
/// start can finish. The one classification, for a person's delete, the
/// finish at start, and the worker alike.
///
/// A stop past its budget is carried on, not left for the next start: the
/// agent may take longer to stop than a delete waits — an ACP agent's close is
/// bounded by its own shutdown budgets, not by `stopMs` — and a delete the
/// person has already seen succeed must not wait for a restart to finish
/// (`a_delete_whose_agent_stops_after_the_stop_budget_is_finished_once_it_has`).
fn waiting_for(failures: &DeletionFailures) -> Option<Waiting> {
    if failures.no_agent_slot {
        return Some(Waiting::ForSlot);
    }
    let still_stopping = matches!(failures.stop, Some(StopFailure::OverBudget));
    (still_stopping || failures.history_leased_elsewhere).then_some(Waiting::ForRelease)
}

/// Who deleted `record`, by its tombstone: the one source for whom its
/// deletion ends its apps, withdraws their reviews, lets go of their tickets
/// and drops what they held, whoever finishes it. The system when it has
/// none that names a command.
fn deleter(record: &Conversation) -> McpAppInitiator {
    record
        .deletion()
        .and_then(|deletion| deletion_actor(deletion).ok())
        .map_or(McpAppInitiator::System, |actor| initiator_of(&actor))
}

/// The caller recorded on a deletion, as the command that decided it.
fn deletion_actor(deletion: &ConversationDeletion) -> Result<ActionContext, ConversationError> {
    ActionContext::new(
        deletion.initiator().as_str(),
        deletion.surface(),
        deletion.request(),
    )
    .map_err(|_| ConversationError::Metadata)
}

/// Who ended a conversation's apps, by the command `actor` took: the
/// gateway's own actor is the system, anyone else a person.
fn initiator_of(actor: &ActionContext) -> McpAppInitiator {
    match nessa_auth::domain::PrincipalId::new(actor.principal_id()) {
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

/// What [`ConversationService::finish_deletions`] could not finish.
#[derive(Debug)]
pub struct DeletionsLeft {
    /// Each deletion still unfinished after its tries, with its last typed
    /// failure.
    pub unfinished: Vec<(ConversationId, ConversationError)>,
    /// How many tombstones of unfinished deletions could not be read, so
    /// whose deletion is unfinished cannot be known.
    pub unreadable: usize,
}

/// Why the agent was not asked, or its ask failed.
enum AskFailure {
    /// Every agent slot on this gateway was taken.
    NoFreeSlot,
    /// Anything else: the agent's handler, or the ask itself, failed.
    Failed(ConversationError),
}

/// What a deletion keeps of a repository's failure where that failure is
/// its answer — the delete's fence, and a background try's read of the
/// record: only what [`ConversationRepository`]'s contract lets that call
/// answer. Every other error — one a substituted repository returns
/// included — is [`Self::Metadata`], so none there can be answered as a
/// deletion or taken for a reason to wait
/// (`a_repository_s_error_before_the_fence_is_never_answered_as_a_deletion`,
/// `a_repository_error_in_a_background_try_is_never_a_reason_to_wait`).
///
/// Past the fence, a repository's error is kept whole inside
/// [`DeletionFailures`], and only its own fields decide a wait
/// ([`waiting_for`];
/// `a_repository_error_past_the_fence_is_never_a_reason_to_wait`).
#[derive(Debug)]
enum RepositoryFailure {
    /// No record to delete.
    NotFound,
    /// A record from before records named their agent.
    AgentUnsupported,
    /// The record could not be read or written:
    /// [`ConversationError::Metadata`].
    Metadata,
}
impl RepositoryFailure {
    /// What [`ConversationRepository::load`]'s failure can say: a record
    /// from before agents were named, or storage failing. A missing record is
    /// no error there, so a `NotFound` from it is storage failing too.
    fn from_load(error: ConversationError) -> Self {
        match error {
            ConversationError::AgentUnsupported => Self::AgentUnsupported,
            _ => Self::Metadata,
        }
    }
    /// What [`ConversationRepository::record_deletion`]'s failure can say:
    /// no record to delete, a record from before agents were named, or
    /// storage failing.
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

/// Why a delete failed before its own tombstone write succeeded. Whether the
/// conversation is fenced is not known — a write that failed may still have
/// landed — so nothing here becomes `conversation_erasure_incomplete` or
/// `audit_unavailable`, the two answers that promise a deletion: of a
/// repository's error, only what [`RepositoryFailure`] keeps.
#[derive(Debug)]
enum FenceFailure {
    /// The request's own attribution or deletion could not be made.
    InvalidInput,
    /// No conversation of the caller's by that identity.
    NotFound,
    ChoseOtherwise,
    /// The repository failed.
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

/// How a delete stood once it was past [`ConversationService::fence`].
enum Fence {
    /// This delete wrote its tombstone, or carried the one there: the
    /// conversation as it now stands, whether this request is the deciding
    /// one, and the delete lock it holds to finish it.
    Written {
        record: Box<Conversation>,
        applied: bool,
        deleting: OwnedMutexGuard<()>,
    },
    /// Another attempt, which this delete waited for, finished it.
    FinishedByAnother { applied: bool },
    /// Another attempt, which this delete waited for, fenced it and did not
    /// finish.
    LeftByAnother,
}

/// What one background try came to, when it did not fail.
enum BackgroundTry {
    /// The deletion is finished.
    Finished,
    /// Another attempt holds it now, and is carrying it.
    HeldElsewhere,
}

/// Mark `id` due a try again after `tries` × [`DELETION_RETRY_DELAY`]: a
/// lease wait's own schedule, or one delay for a claim another attempt held.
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

/// [`supervise_carrying_on`]'s rule, apart from the worker it runs, so a
/// worker that panics can be tested
/// (`a_worker_that_panics_is_replaced_with_every_waiting_deletion_due`).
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

/// Record what `claim`'s try came to.
fn carried(
    retries: &Arc<DeletionRetries>,
    claim: &Claim,
    answer: Result<BackgroundTry, ConversationError>,
) {
    let failures = match answer {
        Ok(BackgroundTry::Finished) => return retries.done(claim),
        // Somebody else holds it — an attempt carrying it, or only a delete
        // reading the tombstone to answer — so this one is due again once
        // the holder has had time to let go, without spending a try: a lease
        // wait on its own schedule, a slot wait after one delay. Nothing else
        // may wake a slot wait, since no ask need be running
        // (`a_claim_found_held_is_tried_again_once_its_holder_lets_go`).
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
    // Only a try its release timer ran spends one of the release's tries: a
    // slot wait that turns to waiting for a release starts that wait where it
    // stood (`a_slot_wait_that_turns_to_a_release_wait_spends_no_release_try`).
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
    // An agent asks its owner: a device a conversation is shared with sees
    // the conversation, not the question
    // (`a_shared_reader_neither_sees_nor_answers_the_owners_ask`).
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

/// What a live agent's record says about its newest turn, all from one
/// snapshot read: whether it runs, since when, its plan's counts, and the
/// questions it waits on.
#[derive(Clone, Default)]
struct LiveTurn {
    running: bool,
    since_ms: Option<u64>,
    plan: Option<ListedPlan>,
    questions: Vec<ConversationQuestionEntry>,
    /// Who started that turn: whom its questions are for.
    initiator: Option<String>,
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

use ending::parking::ParkWhen;
pub use publishing::artifact_changes::{ArtifactChatRow, ArtifactChatsPage};
pub use publishing::library_places::{library_place, FoldersPage, LibraryChange, NewArtifact};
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
#[path = "../../tests/conversation/deletion.rs"]
mod deletion_tests;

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

#[cfg(test)]
#[path = "../../tests/conversation/shared_reads.rs"]
mod shared_reads_tests;

pub struct ObservationPage {
    pub cursor: Option<ConversationObservationCursor>,
    pub max_entries: usize,
}
