mod agent_tools;
mod artifacts;
mod live_documents;
mod publish_page;
pub use artifacts::{
    artifact_view, AppArtifactSave, ArtifactIndexEntry, ArtifactListing, ArtifactRevise,
    EditArtifactError, MAX_APP_ARTIFACT_BYTES,
};
pub use host_notes::{HostNoteError, HostNoteGate, HostNoteVerdicts};
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::application::owner_moves::OwnerMoves;
mod auto_picks;
mod background_tasks;
pub(super) mod browser_act;
mod browser_card;
mod browser_reads;
mod changes;
mod channels;
mod creation;
mod decision_helper;
pub use decision_helper::{
    DecisionScreenInput, DecisionScreenOutcome, HelperNotesEditInput, HelperProposeRuleInput,
    DECISION_SCREEN_TOOL, HELPER_LIST_PROJECT_ARTIFACTS_TOOL, HELPER_NOTES_EDIT_TOOL,
    HELPER_PROPOSE_RULE_TOOL, HELPER_READ_CHAT_TOOL, HELPER_READ_PROJECT_ARTIFACT_TOOL,
    HELPER_READ_PROJECT_CONTEXT_TOOL, MAX_CHAT_READ_TURNS,
};
mod decision_log;
pub use decision_log::{
    cut_decision_reason, decision_change_records, fold_overview, is_against_recommendation,
    DecisionAgentGuess, DecisionDayBucket, DecisionExplainOutcome, DecisionLogEntry,
    DecisionLogPageResult, DecisionOverview, DecisionOverviewTotals, DecisionProjectSummary,
    DecisionRecentActor, DecisionRecentRow, DecisionRuleQuestionView, ProjectOverviewMeta,
    MAX_DECISION_TAUGHT_BYTES, MAX_LOG_LIMIT, MAX_OVERVIEW_PROJECTS, MAX_OVERVIEW_RECENT,
    OVERVIEW_DAYS,
};
#[cfg(test)]
pub(crate) use decision_log::{MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS};
mod decision_traces;
mod directory_tools;
mod folder_copies;
mod group_owners;
mod list_feed;
pub use group_owners::{
    ChannelWork, ChannelWorkStore, ChannelWorkStores, OwnerTransferred, TransferredWork,
};
pub use list_feed::{ChangePage, ListChange, ListChanges, ListScope, LiveRows};
pub use shared_chats::{SharedChats, MAX_SHARED_CHATS};
mod model_changes;
mod mutation;
mod opening_resources;
mod owned_threads;
use opening_resources::OpeningResources;
pub use owned_threads::CREATE_STEP;
mod named_file_nudge;
mod parent_stop;
mod plans;
mod principals;
mod project_rules;
mod publish_file;
pub use principals::{PrincipalActivity, PrincipalAdmission, PrincipalUsage};
pub use project_rules::{
    format_stale_rule_basis, DecisionExplainedEvent, DecisionHelperHook, ProjectRuleProposalView,
    ProjectRulesRead, RuleChangeNotice, RuleChangeOutcome, RuleChangeRequest, RuleConfirmedEvent,
    PROJECT_RULES_TOOL, RULE_QUESTION_CONFIRM_LABEL, RULE_QUESTION_DECLINE_LABEL,
    RULE_QUESTION_ONCE_LABEL,
};
mod artifact_comments;
mod artifact_readers;
pub use artifact_readers::{ArtifactAdmission, ArtifactReach};
mod artifact_reads;
pub use artifact_reads::{ArtifactRow, ArtifactText, ArtifactsPage, ReadArtifactError};
mod artifact_library;
mod artifact_opened;
pub use artifact_library::{
    LibraryAsk, LibraryCursor, LibraryPage, LibraryReach, LibraryRow, LibrarySort, LIBRARY_APPS,
    LIBRARY_FACETS, LIBRARY_KINDS_ARTIFACTS, LIBRARY_KINDS_CHATS, LIBRARY_SCAN_BUDGET,
    OWNER_ARTIFACT_READ, SHARE_READ,
};
pub use artifact_opened::OPENED_MARK_FORWARD_MS;
mod records;
mod reply_styles;
mod resource_shares;
mod running;
mod scheduled_messages;
mod settle;
mod settled_turns;
mod submission_settlement;
pub use artifact_comments::{
    ArtifactCommentsView, ArtifactRepliesView, CommentAnswer, CommentAsk, CommentReader,
    ShownThread,
};
pub use mutation::SubmittedCommand;
pub use submission_settlement::SubmissionSettled;
mod shared_chats;
mod shared_use;
pub use resource_shares::{LinkOrgError, SharedWork};
pub use shared_use::{CommandStanding, SharedRefusal, SharedUse};
mod sign_in;
mod team_connector_use;
mod team_profiles;
mod team_registry;
pub use team_registry::{
    ConversationProfiles, ListedConnector, ListedProfile, ProfileTarget, RegistryApplied,
    RegistryCaller, TeamRegistryError,
};
mod terminals;
mod thread_report_admission;
mod thread_reports;
mod turn_origins;
mod turn_outcomes;
pub use turn_outcomes::TurnOutcomeWrite;
mod voice_reads;
pub use voice_reads::{DecisionForCall, VoiceRead, VoiceReadAnswer, VoiceReadFailure};
mod workspace_windows;
use self::mutation::SubmissionPermit;
use self::records::SelectionHeld;
use super::background_tasks::BackgroundTarget;
use super::callers_run::CallersRun;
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
pub use agent_tools::{
    AccessRequestOutcome, ACCESS_ABOVE_CALLER, ASK_OWNER_TOOL, EDIT_ARTIFACT_TOOL,
    LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, PUBLISH_FILE_TOOL, READ_ARTIFACT_TOOL,
    READ_CHANGES_TOOL, READ_TURN_TOOL, REPLY_TO_ARTIFACT_COMMENT_TOOL, REQUEST_ACCESS_TOOL,
    SET_CHANGE_GUIDE_TOOL, UPDATE_PLAN_TOOL,
};
pub use changes::{ChangesFailure, ConversationChanges};
pub use channels::{
    AgentBrief, AgentPlace, ChannelError, ChannelFolders, ChannelListing, ChannelStore,
    CopyRefusal, DefaultChannel, FolderPack, FolderRefusal, HomeBoxHold, HomeBoxes, PlaceWrite,
    PlacedChannel, SeedChunk, SeedState,
};
pub use directory_tools::{
    DirectoryToolAnswer, DirectoryToolRequest, MAX_DIRECTORY_LIST_ENTRIES,
    MAX_DIRECTORY_READ_BYTES, MAX_DIRECTORY_WRITE_BYTES,
};
use futures_util::{future::join_all, FutureExt};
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
pub use plans::PlanWriteError;
pub use publish_file::{
    PublishFileError, PublishOver, PublishedFileAnswer, MAX_DOCUMENT_BYTES, PUBLISH_READ,
};
pub use reply_styles::{PinnedStart, ReplyStyleStore};
pub use scheduled_messages::FENCE_LEASE_MS;
pub use scheduled_messages::{
    HistoryGeneration, PlanToken, PreferenceCommandOutcome, PreferenceCommandReceipt,
    PreferenceReading, PreferenceUpdate, ReconcileRetry, RecordedPreference, ScheduleActor,
    ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SelectionChange, SelectionRequest, UnsettledEnable, UsageLimitSnapshot,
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
pub use terminals::{ConversationFolder, TerminalOrigin, TerminalPlace};
#[cfg(test)]
pub use thread_reports::{report_outcomes_for_test, report_text_for_test};
pub use thread_reports::{
    AwaitedTurn, PendingReport, ReportRegistration, ThreadReport, ThreadReportStore, ThreadTurn,
};
pub use turn_origins::{
    ChainEnd, Device, TurnChain, TurnOrigin, TurnReading, EVENT_SURFACE_PREFIX, MAX_EARLIER_TURNS,
    MAX_TURN_HOPS,
};
pub use workspace_windows::{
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
/// How long a stop keeps its place among [`RETIRING_AT_ONCE`]. One still
/// running after this is waiting on its agent, not the store, so it gives its
/// place to the next owner and carries on within its own budget: a crowd of
/// agents that will not stop cannot hold every other owner's stop back
/// (`agents_that_will_not_stop_do_not_hold_back_the_other_stops`).
const RETIRING_PLACE_HELD: Duration = Duration::from_secs(1);
const DELETION_RETRY_DELAY: Duration = Duration::from_secs(1);
const KEPT_SLOT_CHECK: Duration = Duration::from_secs(5);
const KEPT_SLOT_ASKS: usize = 5;
const KEPT_SLOT_ASK_AGAIN: Duration = Duration::from_secs(1);

/// One creation's place among the live conversations, held from its capacity
/// check until its slot is in the map (`Inner::creating`).
struct CreationPlace<'a>(&'a AtomicUsize);

impl<'a> CreationPlace<'a> {
    /// Take a place, or refuse when the live conversations and the other
    /// creations' places fill `max`. Called under the `conversations` lock.
    fn take(creating: &'a AtomicUsize, live: usize, max: usize) -> Result<Self, ConversationError> {
        if live + creating.load(Ordering::SeqCst) >= max {
            return Err(ConversationError::Capacity);
        }
        creating.fetch_add(1, Ordering::SeqCst);
        Ok(Self(creating))
    }
}

impl Drop for CreationPlace<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Most agents asked at once, across every delete on this gateway, about their
/// own record of a session. Each ask may launch an agent process; a delete
/// that finds them all taken is left unfinished with
/// [`DeletionFailures::no_agent_slot`] and finished by a later try, rather than
/// waiting beyond its own bound
/// (`agents_asked_at_once_never_exceed_the_bound_and_the_rest_are_left_unfinished`).
const MAX_AGENTS_ASKED_AT_ONCE: usize = 2;
/// How long a stopping gateway waits for every MCP App call to record its
/// last step.
const APP_CALLS_SETTLE: Duration = Duration::from_secs(10);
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
enum SubmissionDelivery {
    Queued(QueueAdmission),
    Injected { evidence: SteeringEvidence },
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
    unsettled_raise: raised_access::UnsettledRaise,
    /// The agent this opening runs, which every turn it settles belongs to.
    opened_agent: AgentId,
}
struct ModelBudget {
    identity: ProviderIdentity,
    reserved_output_tokens: u32,
}
/// Ends an opening of a conversation's machine as `end` when dropped, so a
/// task that stops early still ends it (`SetupSteps::end`).
struct SetupEnding {
    steps: Arc<super::SetupSteps>,
    id: ConversationId,
    opening: super::SetupOpening,
    end: super::SetupEnd,
}
impl Drop for SetupEnding {
    fn drop(&mut self) {
        self.steps.end(&self.id, self.opening, self.end);
    }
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
    workplaces: terminals::AgentWorkplaces,
    /// What changed in each conversation's repository; unbound, every
    /// changes call is refused as unavailable.
    changes: OnceLock<Arc<nessa_changes::application::ChangesService>>,
    /// Acknowledges each person's changes decision before it is served.
    /// Unbound refuses every changes command.
    changes_audit: OnceLock<Arc<dyn super::ChangesAudit>>,
    /// Where each window change is recorded; unbound, every change is refused.
    window_control_audit: OnceLock<Arc<dyn super::WindowControlAudit>>,
    browser_reads: OnceLock<browser_reads::BrowserReadBinding>,
    agent_pages: OnceLock<Arc<dyn super::AgentPages>>,
    /// Agent sends waiting to report their thread's finished turn.
    thread_reports: thread_reports::ThreadReports,
    ownership: OnceLock<owned_threads::Ownership>,
    thread_admission: Arc<Mutex<()>>,
    ownership_preparations: Mutex<HashMap<SessionId, owned_threads::PendingPreparation>>,

    background_tasks: OnceLock<Arc<background_tasks::BackgroundTasks>>,
    /// Where channels, and which conversation is in which, are kept.
    channels: channels::ChannelBinding,
    /// How agents talk; unbound, no agent is told a style.
    reply_styles: reply_styles::ReplyStyleBinding,
    /// Held across a channel coordinator switch's read, audit and write.
    channel_switches: tokio::sync::Mutex<()>,
    /// One-shot continuations after a provider usage limit.
    scheduled_messages: OnceLock<Arc<dyn scheduled_messages::ScheduledMessageStore>>,
    artifact_store: OnceLock<artifacts::BoundArtifacts>,
    live_docs: OnceLock<Arc<nessa_docs::application::LiveDocs>>,
    publishing: tokio::sync::Semaphore,
    /// Where telemetry goes. Unbound, or bound off, emits nothing.
    telemetry: OnceLock<nessa_telemetry::Telemetry>,
    /// What each credential was issued to, for telling which device sent a
    /// turn. Unbound reads every device as unknown.
    credential_devices: OnceLock<Arc<dyn nessa_auth::application::pairing::CredentialDeviceSource>>,
    browser_acts: OnceLock<Arc<browser_act::BrowserActs>>,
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
    channel_work: OnceLock<group_owners::ChannelWorkStores>,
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
    decision_traces: decision_traces::DecisionTraces,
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
    loaded_marks: tokio::sync::OnceCell<resumption::LoadedMarks>,
    /// How long a failure's retry waits (`resumption`), bound with the marks.
    failure_backoff: OnceLock<resumption::FailureBackoff>,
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
    principals: principals::Principals,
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
async fn answer_asked(
    id: &ConversationId,
    live: &LiveConversation,
    asked: &AskedOf,
    answer: QuestionAnswer,
) -> Result<(), ConversationError> {
    if asked.conversation() != id {
        return Err(ConversationError::NotFound);
    }
    live.agent
        .answer_question(answer)
        .await
        .map_err(|error| match error {
            AgentError::StalePermission => error.into(),
            _ => ConversationError::Unavailable,
        })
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
/// Whether `live`'s agent runs at its conversation's approval mode. Attached,
/// the mode is the one applied to that attachment. With none yet, or one
/// still opening, it is the mode the agent opens its attachment at
/// (`Agent::approval_mode`): a message sent just after the conversation
/// opened again is checked against that, not refused for being early.
async fn mode_holds(live: &LiveConversation) -> bool {
    let _ = live.join_attachment_owner().await;
    if !matches!(
        live.agent.attachment_status().phase(),
        AttachmentPhase::Attached
            | AttachmentPhase::Absent
            | AttachmentPhase::Waiting
            | AttachmentPhase::Starting
    ) {
        return false;
    }
    let committed = live
        .projection
        .lock()
        .await
        .view()
        .selection
        .as_ref()
        .map(|selection| selection.approval_mode);
    committed.is_some_and(|mode| live.agent.approval_mode() == Some(provider_approval_mode(mode)))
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
fn admission_evidence_error(failure: &AdmissionEvidenceFailure) -> ConversationError {
    ConversationError::AdmissionEvidence {
        audit: failure.audit().cloned(),
        storage: failure.storage().cloned(),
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

/// The range of `shown`'s UTF-8 JSON from `offset`, at most `max_bytes`,
/// and its whole length. `InvalidInput` for an offset past its end.
fn range_of(
    shown: &impl serde::Serialize,
    offset: u64,
    max_bytes: usize,
) -> Result<(Vec<u8>, u64), ConversationError> {
    let bytes = serde_json::to_vec(shown).map_err(|_| ConversationError::InvalidInput)?;
    let total = bytes.len() as u64;
    if offset > total || (offset == total && total != 0) {
        return Err(ConversationError::InvalidInput);
    }
    let start = offset as usize;
    let end = start.saturating_add(max_bytes).min(bytes.len());
    Ok((bytes[start..end].to_vec(), total))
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

    /// Install the fetch that runs before a serving session is opened.
    /// A second call is ignored; startup installs it once.
    pub fn set_open_preparation(&self, preparation: Arc<dyn OpenPreparation>) {
        let _ = self.inner.before_open.set(preparation);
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
                publishing: tokio::sync::Semaphore::new(publish_file::MAX_PUBLISHES),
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
                decision_traces: decision_traces::DecisionTraces::default(),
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
                app_calls: Arc::new(Semaphore::new(app_calls::MAX_APP_CALLS)),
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
                principals: principals::Principals::default(),
            }),
        })
    }
    /// Persist ownership before opening a provider. Repeating the same UUID never changes its owner.
    ///
    /// `agent` is the agent the conversation runs on for the rest of its life;
    /// `None` takes this server's configured default. It is only consulted for
    /// a conversation that does not exist yet: repeating a UUID reopens the
    /// conversation on record, on the agent it was created with, whatever this
    /// caller asked for.
    pub async fn create(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            service
                .create_admitted(id, caller, requested, false)
                .await
                .map(|_| ())
        })
        .await
    }
    // The caller retains this service's original admission guard through the
    // complete command, including receipt persistence after provider opening.
    async fn create_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        requested: RequestedConversation,
        new_only: bool,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        let service = self.clone();
        // Asked of every creation, not only the ones that build a
        // conversation, and before the record is loaded so neither branch
        // can record a caller nobody validated. A reopen writes this
        // caller's surface and action into its own audit record, so the
        // same context has to be fit to record on both branches.
        let actor = caller.actor()?;
        if service.inner.retirement.get().is_some() {
            return Err(ConversationError::Unavailable);
        }
        let requested_at_ms = service.inner.clock.unix_milliseconds();
        // Serialize create/reopen decisions without holding the live-owner map
        // across repository or audit I/O. Existing ownership is checked before
        // this request can reserve capacity or open a provider.
        let creation_guard = service.inner.records.creation().lock(&id).await;
        if let Some(record) = load_conversation(service.inner.metadata.as_ref(), &id).await? {
            // A deleted conversation is not created again under its
            // identity, whoever asks; only its owner is told why
            // (`a_deleted_conversation_refuses_every_command_on_it`).
            service.access().admit(&record, &caller).map_err(|cause| {
                if new_only {
                    ConversationError::ChildCreationRefused(Box::new(cause.into()))
                } else {
                    ConversationError::from(cause)
                }
            })?;
            if new_only {
                return Err(ConversationError::ChildCreationRefused(Box::new(
                    ConversationError::RequestConflict,
                )));
            }
            drop(creation_guard);
            // Acknowledge the original creation from its stored creator
            // evidence before attributing this reopen to its caller, and
            // before any provider opening. An unavailable audit sink
            // therefore refuses the reopen instead of leaving an opened
            // conversation with no record of who reopened it.
            service.reconcile_creation_audit(&record).await?;
            if caller.action_id != record.creation().action() {
                // Asked again, and the reopen written, under the creation
                // lock a delete writes its tombstone under: a delete that
                // finished since the check above leaves no reopen
                // recorded after its deletion
                // (`a_reopen_racing_a_delete_is_not_recorded_after_the_deletion`).
                let _creation = service.inner.records.creation().lock(&id).await;
                let current = load_conversation(service.inner.metadata.as_ref(), &id)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                service.access().admit(&current, &caller)?;
                service
                    .inner
                    .creation_audit
                    .record(super::ConversationCreationAuditRecord {
                        conversation_id: record.id().clone(),
                        owner: record.owner().clone(),
                        before: super::ConversationOwnershipState::Owned,
                        after: super::ConversationOwnershipState::Owned,
                        cause: super::ConversationCreationCause::IdempotentReopen,
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        correlation_id: caller.action_id.clone(),
                        requested_at_ms,
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
            }
            return service.resolve(&id, &caller).await;
        }
        // Only now does the agent this caller asked for matter. Checking it
        // before the record above would have refused to reopen somebody's
        // existing Claude conversation because the panel's remembered choice
        // names an agent this server is no longer configured for — a
        // conversation that does not need that agent at all. The same is
        // true of a name no adapter exists for, which is why that one is
        // carried this far instead of being refused where it was parsed.
        let channel = service
            .channel_for_creation(&caller, requested.channel.as_ref())
            .await?;
        // Every conversation runs here (ADR 1417). A person names a place
        // only outside a channel, and a fork names none; the only name
        // there is is `here`.
        if let Some(asked) = requested.environment.as_deref() {
            if requested.fork || (!new_only && channel.is_some()) {
                return Err(ConversationError::InvalidInput);
            }
            if asked != "here" {
                return Err(ConversationError::EnvironmentNotConfigured);
            }
        }
        // What the caller left out starts as its channel says. The channel's
        // model is its agent's, so it is the default only on that agent.
        let defaults = channel.as_ref().map(|channel| channel.defaults());
        let agent_request = match requested.agent {
            Some(RequestedAgent::Known(agent)) => Some(agent),
            Some(RequestedAgent::Unknown) => return Err(ConversationError::InvalidInput),
            None => defaults.map(|defaults| defaults.agent),
        };
        let agent = service.inner.agents.select(agent_request)?;
        let approval_mode = Self::starting_mode(requested.approval_mode, channel.as_ref());
        let model = requested.model.clone().or_else(|| {
            defaults
                .filter(|defaults| defaults.agent == agent)
                .map(|defaults| defaults.model.as_str().to_owned())
        });
        // Only the model it would start on is asked here: the prompt it is
        // told is built when it opens.
        let place = AgentBrief {
            place: channel.as_ref().map(AgentPlace::of),
            job: None,
            style: None,
            account: None,
            initiator: caller.actor().ok(),
            conversation: Some(id.clone()),
            is_decision_helper: false,
        };
        let configured = match model.as_deref() {
            Some(model) => {
                service
                    .inner
                    .agents
                    .resolve_for(agent, model, approval_mode, &place)
                    .await?
            }
            None => {
                let default = service.inner.agents.resolve(agent).await?;
                if approval_mode == ConversationApprovalMode::Ask && place.place.is_none() {
                    default
                } else {
                    service
                        .inner
                        .agents
                        .resolve_for(
                            agent,
                            default.provider.identity().model_id(),
                            approval_mode,
                            &place,
                        )
                        .await?
                }
            }
        };
        let selected_model = configured.provider.identity();
        let proposed_under = |owner: Owner| {
            Ok::<_, ConversationError>(Conversation::new(
                id.clone(),
                Creation::new(
                    owner,
                    caller.principal_id.clone(),
                    caller.surface_id.clone(),
                    caller.action_id.clone(),
                    requested_at_ms,
                )
                .map_err(|_| ConversationError::InvalidInput)?,
                agent,
                ConversationModelId::new(selected_model.model_id())
                    .map_err(|_| ConversationError::InvalidInput)?,
                approval_mode,
            ))
        };
        // Past the cap, an idle agent is let go to make room; only when
        // every live agent is at work is the creation refused.
        let place = loop {
            let owners = service.inner.conversations.lock().await;
            if service.inner.retirement.get().is_some() {
                return Err(ConversationError::Unavailable);
            }
            if owners.contains_key(&id) {
                break None;
            }
            match CreationPlace::take(
                &service.inner.creating,
                owners.len(),
                service.inner.limits.max_conversations,
            ) {
                Ok(place) => break Some(place),
                Err(ConversationError::Capacity) => {
                    drop(owners);
                    if !service.make_room(&id).await {
                        return Err(ConversationError::Capacity);
                    }
                }
                Err(error) => return Err(error),
            }
        };
        // A governed principal's new conversation is admitted under its
        // gate, held until its record is written: the next create it makes,
        // and a fence, find this one by its record (`principals`). A repeat of a create
        // that already took effect was answered above, from its record.
        let _principal = service.admit_principal(&caller, None).await?;
        // A conversation in a channel is the channel owner's, a group's
        // included, read and written with no owner move in between: a
        // transfer waits, then finds it in the channel and moves it too.
        let steady = service.inner.owner_moves.steady().await;
        let owner = match channel.as_ref() {
            Some(channel) => service.channel_owner_now(channel, &steady).await?,
            None => service.unplaced_owner(&caller, proposed_under)?,
        };
        let proposed = proposed_under(owner)?
            .in_project_made_for(channel.as_ref().and_then(|c| c.made_for_app().cloned()));
        service.refuse_hosted_person_work(&proposed, &caller)?;
        // Decided on the owner just read, before anything is written: a
        // channel moved to someone the caller does not reach takes no row.
        service
            .access()
            .admit(&proposed, &caller)
            .map_err(ConversationError::from)?;
        service.place_in_channel(&id, channel.as_ref()).await?;
        // How its agent talks is fixed now, before it exists.
        service
            .pin_reply_style(&id, &caller, channel.as_ref())
            .await?;
        let outcome = service.inner.metadata.create(proposed.clone()).await?;
        drop(steady);
        let record = &outcome.conversation;
        validate_target(&id, record)?;
        service.access().admit(record, &caller).map_err(|cause| {
            if new_only && outcome.disposition == super::ConversationCreationDisposition::Existing {
                ConversationError::ChildCreationRefused(Box::new(cause.into()))
            } else {
                ConversationError::from(cause)
            }
        })?;
        if new_only && outcome.disposition == super::ConversationCreationDisposition::Existing {
            return Err(ConversationError::ChildCreationRefused(Box::new(
                ConversationError::RequestConflict,
            )));
        }
        // Created acknowledges this exact admitted proposal. Existing alone
        // retains another creator's historical evidence. The regressions are
        // `creation_created_acknowledgement_preserves_the_admitted_origin` and
        // `creation_mislabeled_historical_created_refuses_before_audit_and_recovers`.
        if outcome.disposition == super::ConversationCreationDisposition::Created
            && record != &proposed
        {
            return Err(ConversationError::Metadata);
        }
        let record = &outcome.conversation;
        service.reconcile_creation_audit(record).await?;
        if outcome.disposition == super::ConversationCreationDisposition::Existing
            && caller.action_id != record.creation().action()
        {
            service
                .inner
                .creation_audit
                .record(super::ConversationCreationAuditRecord {
                    conversation_id: record.id().clone(),
                    owner: record.owner().clone(),
                    before: super::ConversationOwnershipState::Owned,
                    after: super::ConversationOwnershipState::Owned,
                    cause: super::ConversationCreationCause::IdempotentReopen,
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    correlation_id: caller.action_id.clone(),
                    requested_at_ms,
                    observed_at_ms: service.inner.clock.unix_milliseconds(),
                })
                .await
                .map_err(|_| ConversationError::Audit)?;
        }
        let slot = loop {
            let mut owners = service.inner.conversations.lock().await;
            if service.inner.retirement.get().is_some() {
                return Err(ConversationError::Unavailable);
            }
            // This creation's own place, taken above, is the one its slot
            // fills; without one (its owner was live then and has gone since)
            // it is checked as any other.
            if place.is_none()
                && !owners.contains_key(&id)
                && owners.len() + service.inner.creating.load(Ordering::SeqCst)
                    >= service.inner.limits.max_conversations
            {
                drop(owners);
                if !service.make_room(&id).await {
                    return Err(ConversationError::Capacity);
                }
                continue;
            }
            let slot = match owners.entry(id.clone()) {
                std::collections::hash_map::Entry::Occupied(_) if new_only => {
                    return Err(ConversationError::ChildCreationRefused(Box::new(
                        ConversationError::RequestConflict,
                    )));
                }
                std::collections::hash_map::Entry::Occupied(entry) => entry.get().clone(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let slot = Arc::new(Slot::new(self.inner.clock.unix_milliseconds()));
                    // Audit and admission checks already passed. From this
                    // transfer through publication/start there is no fallible
                    // I/O and no unowned slot can supply this preparation.
                    let owned_preparation = if new_only {
                        service
                            .claim_owned_preparation(&id, &actor, slot.clone())
                            .await?
                    } else {
                        None
                    };
                    entry.insert(slot.clone());
                    service.start_slot(
                        id.clone(),
                        slot.clone(),
                        actor.clone(),
                        owned_preparation,
                        true,
                        None,
                    );
                    slot
                }
            };
            slot.touch(service.inner.clock.unix_milliseconds());
            drop(place);
            break slot;
        };
        drop(creation_guard);
        service.wait_for_slot(&id, slot).await
    }
    /// Acknowledge the original creation from stored creator evidence.
    ///
    /// Caller-requested creation records are idempotent by conversation
    /// identity, so every entry point can reconcile the same evidence before it
    /// opens a provider without inventing a second creation.
    async fn reconcile_creation_audit(
        &self,
        record: &Conversation,
    ) -> Result<(), ConversationError> {
        self.inner
            .creation_audit
            .record(super::ConversationCreationAuditRecord {
                conversation_id: record.id().clone(),
                owner: record.creation().owner().clone(),
                before: super::ConversationOwnershipState::Absent,
                after: super::ConversationOwnershipState::Owned,
                cause: super::ConversationCreationCause::CallerRequested,
                initiator_principal_id: record.creation().creator().clone(),
                initiator_surface_id: record.creation().surface().to_owned(),
                correlation_id: record.creation().action().to_owned(),
                requested_at_ms: record.creation().requested_at_ms(),
                observed_at_ms: self.inner.clock.unix_milliseconds(),
            })
            .await
            .map_err(|_| ConversationError::Audit)
    }
    async fn resolve(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        Ok(self
            .resolve_opening(id, caller, true)
            .await
            .map(|(_, live)| live)?)
    }
    /// The conversation live now, for an answer to what its agent holds (a
    /// review). One with no agent live holds nothing to answer, so it is not
    /// opened, which past `limits.liveConversations` could be refused
    /// `conversation_capacity` or park another: the answer is stale.
    async fn resolve_holding_reviews(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        if self.inner.metadata.pending_mode_change(id).await?.is_some()
            || self
                .inner
                .metadata
                .pending_model_change(id)
                .await?
                .is_some()
        {
            return self
                .live_now(id, caller)
                .await?
                .ok_or_else(|| AgentError::StalePermission.into());
        }
        match self.resolve_opening(id, caller, false).await {
            Ok((_, live)) => Ok(live),
            Err(Halt::Failed(ConversationError::McpApp(McpAppError::Cancelled))) => {
                Err(AgentError::StalePermission.into())
            }
            Err(halt) => Err(halt.into()),
        }
    }
    /// [`Self::resolve`]; with `open` false, only a conversation live now:
    /// one with none is refused `mcp_cancelled`, and not opened. The gateway
    /// retiring is [`Halt::Retired`]; an opening that failed is its own
    /// error, whatever it was. With the agent, the slot it was found in: what
    /// a submission asks whether the agent still takes work ([`Slot::stopping`]).
    async fn resolve_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        open: bool,
    ) -> Result<(Arc<Slot>, Arc<LiveConversation>), Halt> {
        if self.inner.metadata.pending_mode_change(id).await?.is_some() {
            return Err(ConversationError::ApprovalModeUncertain.into());
        }
        self.resolve_unchecked_opening(id, caller, open, None).await
    }
    async fn resolve_unchecked(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        Ok(self
            .resolve_unchecked_opening(id, caller, true, None)
            .await
            .map(|(_, live)| live)?)
    }
    async fn resolve_unchecked_opening(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        open: bool,
        switch: Option<handoffs::SwitchOpening>,
    ) -> Result<(Arc<Slot>, Arc<LiveConversation>), Halt> {
        let actor = match &switch {
            Some(authorization) => authorization.actor()?,
            None => caller.actor()?,
        };
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access()
            .admit(&record, caller)
            .map_err(ConversationError::from)?;
        let slot = loop {
            let mut owners = self.inner.conversations.lock().await;
            if self.inner.retirement.get().is_some() {
                return Err(Halt::Retired);
            }
            let slot = if let Some(slot) = owners.get(id) {
                if open
                    && matches!(slot.value.get(), Some(Err(_)))
                    && slot.acquisition.has_prepared()
                {
                    let failed = slot.clone();
                    drop(owners);
                    self.stop_and_release(
                        id,
                        failed,
                        &actor,
                        &McpAppInitiator::System,
                        LeaseEndCause::Closed,
                        AgentEnd::Close,
                    )
                    .await
                    .map_err(|stop| match stop {
                        StopFailure::Failed(error) => ConversationError::Agent(error),
                        StopFailure::OverBudget => ConversationError::Unavailable,
                    })?;
                    continue;
                }
                slot.clone()
            } else if !open {
                return Err(ConversationError::McpApp(McpAppError::Cancelled).into());
            } else {
                if switch.is_none()
                    && self
                        .inner
                        .metadata
                        .pending_agent_switch(id)
                        .await?
                        .is_some()
                {
                    return Err(ConversationError::RequestConflict.into());
                }
                if owners.len() + self.inner.creating.load(Ordering::SeqCst)
                    >= self.inner.limits.max_conversations
                {
                    drop(owners);
                    if !self.make_room(id).await {
                        return Err(ConversationError::Capacity.into());
                    }
                    continue;
                }
                let slot = Arc::new(Slot::new(self.inner.clock.unix_milliseconds()));
                owners.insert(id.clone(), slot.clone());
                self.start_slot(id.clone(), slot.clone(), actor.clone(), None, false, switch);
                slot
            };
            slot.touch(self.inner.clock.unix_milliseconds());
            break slot;
        };
        let live = self.wait_for_slot(id, slot.clone()).await?;
        Ok((slot, live))
    }
    /// Park the agent used longest ago that could be parked now
    /// (`service/parking.rs`), so one more conversation can open past the
    /// bound on live agents rather than being refused. Nothing of it is
    /// lost: its records and owed work stay, and the next read or message
    /// opens it again on its provider session. An agent at work, followed,
    /// waiting on an app's review, or unable to resume is never parked.
    /// Answers whether one was.
    async fn make_room(&self, keep: &ConversationId) -> bool {
        let mut owners: Vec<(u64, ConversationId, Arc<Slot>)> = self
            .inner
            .conversations
            .lock()
            .await
            .iter()
            .filter(|(id, slot)| *id != keep && !slot.stopping.load(Ordering::SeqCst))
            .map(|(id, slot)| {
                (
                    slot.touched.load(Ordering::SeqCst),
                    id.clone(),
                    slot.clone(),
                )
            })
            .collect();
        owners.sort_by_key(|(touched, _, _)| *touched);
        for (touched, id, slot) in owners {
            // A submission or read holds this while it uses the agent; one
            // held now is a use. Never waited for: two openings at the bound
            // would each wait for the other's.
            let Some(submissions) = self.inner.records.mode_changes().try_lock(&id) else {
                continue;
            };
            if self
                .park_held(&id, slot, ParkWhen::UnusedSince(touched), submissions)
                .await
            {
                return true;
            }
        }
        false
    }
    fn start_slot(
        &self,
        id: ConversationId,
        slot: Arc<Slot>,
        actor: ActionContext,
        owned_preparation: Option<Arc<dyn OwnedLifetime>>,
        // Opened by a chat's creation, for no message yet.
        for_creation: bool,
        switch: Option<handoffs::SwitchOpening>,
    ) {
        let service = self.clone();
        let owner = slot.clone();
        if !slot.started.swap(true, Ordering::SeqCst) {
            nessa_telemetry::spawn(async move {
                // Getting its machine ready, if it has one, is this
                // opening's; ended with it, below and in the attachment
                // owner.
                let setup_opening = service
                    .inner
                    .setup
                    .get()
                    .map(|steps| (steps.clone(), steps.begin(&id, for_creation)));
                // The pending switch this opening carries on, if it does:
                // settled once the opening has ended (`handoffs`).
                let carried = std::sync::Mutex::new(None);
                let result = owner
                    .value
                    .get_or_init(|| async {
                        let preparation = async {
                            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                                .await
                                .map_err(|cause| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                })?
                                .ok_or(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::NotFound,
                                    holds: false,
                                })?;
                            // Asked again here, after this slot was published:
                            // a delete writes its tombstone before it looks for
                            // slots to stop, so a slot it did not see reads the
                            // tombstone now and opens nothing
                            // (`a_create_racing_a_delete_cannot_republish_it`).
                            if record.deletion().is_some() {
                                return Err(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Deleted,
                                    holds: false,
                                });
                            }
                            service.reconcile_creation_audit(&record).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            // A thread its agent closed stays closed whatever
                            // opens it, a read or a restart's resumption, until
                            // a new message opens it again: this agent is
                            // parked once idle, as the one that closed it was.
                            service.refresh_closing(&id, &owner).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            // A record naming an agent this build has no
                            // adapter for is read, listed, and deletable,
                            // and never opened on some other agent. A
                            // pending switch opens the agent it asked for.
                            let plan = service.opening_plan(&record, switch).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            let agent = plan.agent;
                            let opened_agent = agent;
                            *carried.lock().expect("carried switch") = plan.switch.clone();
                            let mut place = service.agent_brief(&id).await.map_err(|cause| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                }
                            })?;
                            place.initiator = Some(actor.clone());
                            let mut stops = service.inner.stops.subscribe();
                            let configured = tokio::select! {
                                resolved = service.inner.agents.resolve_for(
                                    agent,
                                    plan.model.as_str(),
                                    plan.approval_mode,
                                    &place,
                                ) => {
                                    resolved.map_err(|cause| OpeningFailure {
                                        pending_diagnostic: None,
                                        cause,
                                        holds: false,
                                    })?
                                }
                                _ = stops.changed() => {
                                    return Err(OpeningFailure {
                                        pending_diagnostic: None,
                                        cause: ConversationError::Unavailable,
                                        holds: false,
                                    });
                                }
                            };
                            let session_id = conversation_session(&id);
                            let storage = service.inner.storage.clone();
                            let clock = service.inner.message_commit_clock.clone();
                            service
                                .run_open_preparation(&id)
                                .await
                                .map_err(|cause| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause,
                                    holds: false,
                                })?;
                            // The stopped agent's last handles may still hold
                            // this history. Wait them out, within the lease
                            // bound, instead of answering Busy once. A stop
                            // ends that wait: the opening must not sit out the
                            // lease and then launch a provider
                            // (`an_opening_waiting_on_a_history_lease_stops_with_the_service`).
                            let opened = tokio::select! {
                                opened = service.while_history_busy(|| {
                                    let storage = storage.clone();
                                    let clock = clock.clone();
                                    let session_id = session_id.clone();
                                    async move {
                                        SessionManager::open(Some(session_id), storage, clock)
                                            .await
                                            .map(|manager| {
                                                manager.with_host_context(Arc::new(CallersRun))
                                            })
                                    }
                                }) => opened,
                                _ = stops.changed() => {
                                    return Err(OpeningFailure {
                                        pending_diagnostic: None,
                                        cause: ConversationError::Unavailable,
                                        holds: false,
                                    });
                                }
                            };
                            let mut manager = opened.map_err(|error| {
                                tracing::error!(conversation_id = %id, %error, "conversation storage opening failed");
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Storage(error),
                                    holds: false,
                                }
                            })?;
                            service.bind_shown_artifacts(&id, &manager);
                            // The Agent is given the lease's fence and never
                            // the binding's provider itself: nothing reaches
                            // the agent except under this lease.
                            let identity = configured.provider.identity();
                            let work = AgentWork::new(agent.name(), identity.model_id())
                                .map_err(|_| OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::InvalidInput,
                                    holds: false,
                                })?;
                            // Every conversation runs here; one an earlier
                            // build placed on another machine, or whose
                            // placement cannot be read, opens nowhere.
                            let ownership = match owned_preparation {
                                Some(ref gate) => Some(gate.clone()),
                                None => service.ownership_gate(&id, &actor, Some(owner.acquisition.clone())).await
                                    .map_err(|cause| OpeningFailure { pending_diagnostic: None, cause, holds: false })?,
                            };
                            service.team_session_opened(&id).await;
                            let environment = service
                                .inner
                                .environment
                                .for_lease(&id, Some(actor.principal_id()))
                                .await
                                .map_err(|cause| OpeningFailure { pending_diagnostic: None, cause, holds: false })?;
                            // Check the same lifetime before the lease is
                            // acquired.
                            if ownership.as_ref().is_some_and(|gate| gate.is_sealed()) {
                                return Err(OpeningFailure { pending_diagnostic: None, cause: ConversationError::Unavailable, holds: false });
                            }
                            let opening = open_lease(
                                environment.as_ref(),
                                LeaseRequest {
                                    work: work.clone(),
                                    sandbox: SandboxProfile::HarnessDefault,
                                    binding: configured.sandbox,
                                },
                                configured.provider.clone(),
                                service.inner.clock.as_ref(),
                            )
                            .await;
                            // Its machine reached, the agent is started there
                            // next: a setup step where a machine was made ready.
                            if opening.refusal.is_none() {
                                if let Some(steps) = service.inner.setup.get() {
                                    steps.starting(&id);
                                }
                            }
                            let lease = Arc::new(LiveLease::new(&opening));
                            owner.acquisition.acquired(lease.clone());
                            if let Some(handoff) = plan.handoff.clone() {
                                manager.expect_handoff(handoff);
                            }
                            let tool_source = checked_source(agent);
                            let workspace = channels::working_folder(opening.workspace.as_ref(), configured.workspace.as_ref(), place.place.as_ref(), service.inner.workspace.as_ref());
                            service.note_workplace(&id, &opening.terms.environment, workspace.as_ref());
                            let background_target = match &opening.terms.environment {
                                EnvironmentRef::Here => workspace.clone().map(BackgroundTarget::Local),
                                EnvironmentRef::OrgSandbox => Some(BackgroundTarget::Sandbox(id.to_string())),
                                _ => None,
                            };
                            if let (Some(attachments), Some(_), Some(delivery)) = (&service.inner.attachments, &opening.hold, &service.inner.input_files) {
                                if let Some(workspace) = workspace {
                                    let local = matches!(opening.terms.environment, nessa_agent_domain::agent_execution::leases::EnvironmentRef::Here).then(|| delivery.local.clone());
                                    opening.fence.set_input_files(Arc::new(super::ConversationInputFiles::new(
                                        attachments.clone(), service.inner.file_link_audit.clone(), service.inner.clock.clone(), record.organization().clone(), service.inner.storage.clone(), id.clone(), opening.lease.clone(), workspace, local, opening.fence.input_stop(),
                                            service.inner.input_file_slots.clone(),
                                            delivery.timer.clone(),
                                    )));
                                }
                            }
                            let agent = Agent::prepare(
                                opening.fence.clone(),
                                manager,
                                configured.execution_audit.clone(),
                            )
                            .await
                            .map_err(|error| {
                                OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Agent(error.cause().clone()),
                                    holds: error.needs_cleanup(),
                                }
                            })?;
                            if let Some(gate) = ownership {
                                agent.install_owned_lifetime(gate).map_err(|error| OpeningFailure { pending_diagnostic: None, cause: ConversationError::Agent(error), holds: true })?;
                            }
                            // Before anything can run: every call a Drive
                            // grant's turn asks about is checked against its
                            // policy. An agent that does not ask about every
                            // call admits no Drive turn, so it needs no hook.
                            let admitted_policies = Arc::new(AdmittedPolicies::default());
                            if let Some(source) = tool_source {
                                agent.add_invocation_hook(Arc::new(DriveToolHook {
                                    drive: service.inner.drive.clone(),
                                    directory: service.inner.directory.clone(),
                                    conversation: id.to_string(),
                                    admitted: admitted_policies.clone(),
                                    source,
                                    shared: Arc::new(shared_use::ServiceSharedCalls::new(
                                        Arc::downgrade(&service.inner),
                                    )),
                                    is_helper: place.is_decision_helper,
                                }));
                            }
                            if let Some(hold) = &opening.hold {
                                agent.add_invocation_hook(Arc::new(sandboxes::LeaseTurnHook {
                                    hold: Arc::downgrade(hold),
                                }));
                            }
                            agent.add_invocation_hook(Arc::new(
                                settled_turns::SettledTurnHook {
                                    service: Arc::downgrade(&service.inner),
                                    conversation: id.clone(),
                                    lease: opening.lease.clone(),
                                },
                            ));
                            owner.acquisition.prepared(agent.clone(), actor.clone());
                            let authorization = async {
                                let LeaseCommit { decided, saved } = issue(
                                    agent.session_manager(),
                                    environment.as_ref(),
                                    &opening,
                                    &actor,
                                ).await?;
                                if let Some(refusal) = decided {
                                    if let Err(error) = saved {
                                        tracing::error!(conversation_id = %id, %error, "a refused lease could not be recorded");
                                        agent.session_manager().save_retained_lease_records().await
                                            .map_err(ConversationError::Storage)?;
                                    }
                                    return Err(ConversationError::LeaseRefused(refusal));
                                }
                                saved.map_err(LeaseIssueError::Record)?;
                                if let Some(switch) = &plan.switch {
                                    service.audit_switch(switch, SwitchAuditPhase::Opened).await?;
                                    if agent.approval_mode() != Some(provider_approval_mode(plan.approval_mode))
                                        || identity != switch.catalog_identity
                                    {
                                        return Err(ConversationError::ApprovalModeUncertain);
                                    }
                                    let bound = switch.bind_target(agent.provider_identity())?;
                                    service.inner.metadata.bind_switch_target(bound.clone()).await?;
                                    service.audit_switch(&bound, SwitchAuditPhase::Verified).await?;
                                }
                                agent.authorize_attachment(AttachmentRequest::CallerRequested(actor.clone()))
                                    .map_err(ConversationError::Agent)
                            }.await.map_err(|cause| OpeningFailure {
                                pending_diagnostic: None,
                                cause,
                                holds: false,
                            })?;
                            owner.acquisition.start_sdk_attachment();
                            let snapshot = agent.session_manager().snapshot().await;
                            let operation_capabilities = agent.operation_capabilities();
                            let capabilities = ConversationCapabilities {
                                queue: true,
                                steer: true,
                                resume: operation_capabilities.session_resume(),
                                permissions: agent.capabilities().features().tool_use(),
                                // Until the agent answers, the view admits what a
                                // send admits: unknown is not no.
                                image_input: service
                                    .takes_images(&agent, opened_agent, operation_capabilities)
                                    != Some(false),
                                agent_features: operation_capabilities.into_view(),
                            };
                            let mut projection =
                                Projection::new(id.to_string(), capabilities, snapshot.as_ref())
                                    .with_tool_uis(service.inner.tool_uis.clone());
                            projection.selection(ConversationSelectionView {
                                agent: plan.agent,
                                model: plan.model.as_str().into(),
                                approval_mode: plan.approval_mode,
                            });
                            projection.lifecycle(lifecycle_view(&agent));
                            // Where its agent works, said in its view.
                            if let Some(workspace) = channels::working_folder(
                                opening.workspace.as_ref(),
                                configured.workspace.as_ref(),
                                place.place.as_ref(),
                                service.inner.workspace.as_ref(),
                            ) {
                                let identity = configured.provider.identity();
                                projection.runtime(ConversationRuntime {
                                    model: identity.model_id().into(),
                                    provider: identity.name().into(),
                                    workspace: workspace.clone(),
                                });
                            }
                            let app_reviews = service.apps_of(&id);
                            // Every opening is ended before the next begins,
                            // so this drops nothing (a close then a reopening
                            // records the close's drop alone:
                            // `c15_the_openings_end_drops_every_context_unsent`);
                            // should one not be, what it held is dropped by
                            // the system, and reported
                            // (`c14_c15_contexts_are_dropped_with_their_mount_the_openings_end_a_new_opening_and_a_delete`).
                            let app_epoch = app_reviews.begin();
                            let attachment = agent.clone();
                            let attachment_id = id.clone();
                            let attachment_service = service.clone();
                            let readiness = configured.readiness.clone();
                            let attachment_failure = Arc::new(OnceLock::new());
                            let failure = attachment_failure.clone();
                            let attachment_switch = plan.switch.clone();
                            let setup_ending = setup_opening.clone().map(|(steps, opening)| SetupEnding {
                                steps,
                                id: id.clone(),
                                opening,
                                end: super::SetupEnd::Failed,
                            });
                            let owner = nessa_telemetry::spawn(async move {
                                // However this task ends, an opening of the
                                // machine under way ends with it: ready only
                                // once the agent attached.
                                let mut setup_ending = setup_ending;
                                if let Some(readiness) = readiness {
                                    let cancellation = authorization.cancellation();
                                    tokio::select! {
                                        () = readiness.wait() => {}
                                        () = cancellation.wait() => return,
                                        _ = stops.changed() => return,
                                    }
                                }
                                if attachment_service.inner.retirement.get().is_some() {
                                    return;
                                }
                                let failed = match attachment.start_attachment(authorization) {
                                    Ok(wait) => wait.wait().await.err(),
                                    Err(AgentError::Closed) => None,
                                    Err(error) => Some(error),
                                };
                                if let Some(error) = failed {
                                    report_opening_failure(&attachment_id, &error);
                                    let persisted = match attachment_switch {
                                        Some(switch) => attachment_service
                                            .note_switch_failure(&switch, &ConversationError::Agent(error.clone()))
                                            .await
                                            .is_ok(),
                                        None => true,
                                    };
                                    let _ = failure.set((error, persisted));
                                } else if attachment.attachment_status().phase() == AttachmentPhase::Attached {
                                    if let Some(ending) = setup_ending.as_mut() {
                                        ending.end = super::SetupEnd::Ready;
                                    }
                                }
                                drop(setup_ending);
                                // Attached or failed: the view's lifecycle
                                // and capabilities follow the agent's.
                                attachment_service
                                    .inner
                                    .live_changes
                                    .publish(&attachment_id);
                            });
                            let live = Arc::new(LiveConversation {
                                background_target,
                                model_budget: Mutex::new(ModelBudget {
                                    identity: agent.provider_identity(),
                                    reserved_output_tokens: configured.reserved_output_tokens,
                                }),
                                agent,
                                lease,
                                projection: Mutex::new(projection),
                                watched: Mutex::new(HashSet::new()),
                                attachment_owner: Mutex::new(AttachmentOwner::Running(owner)),
                                attachment_failure,
                                app_reviews,
                                app_epoch,
                                tool_source,
                                admitted_policies,
                                unsettled_raise: raised_access::UnsettledRaise::default(),
                                opened_agent,
                            });
                            Ok(live)
                        };
                        let mut result = match AssertUnwindSafe(preparation).catch_unwind().await {
                            Ok(result) => result,
                            Err(payload) => {
                                mem::forget(payload);
                                Err(OpeningFailure {
                                    pending_diagnostic: None,
                                    cause: ConversationError::Unavailable,
                                    holds: !owner.acquisition.has_prepared(),
                                })
                            }
                        };
                        if let Err(failure) = &mut result {
                            let switch = carried.lock().expect("carried switch").clone();
                            if let Some(switch) = switch {
                                if service.note_switch_failure(&switch, &failure.cause).await.is_err() {
                                    failure.pending_diagnostic = Some(Box::new(switch));
                                }
                            }
                        }
                        match &result {
                            Ok(_) => { owner.acquisition.transferred(); owner.acquisition.complete(true, service.inner.deletion_budgets.stop).await; }
                            Err(failure) => {
                                // Nothing was started: an opening of its
                                // machine under way ends with it.
                                if let Some((steps, opening)) = &setup_opening {
                                    steps.end(&id, *opening, super::SetupEnd::Failed);
                                }
                                owner.acquisition.complete(failure.holds, service.inner.deletion_budgets.stop).await
                            }
                        }
                        result
                    })
                    .await;
                // A switch this opening carried is settled once it has
                // ended: attached, or failed, its history decides.
                let switch = carried.lock().expect("carried switch").take();
                if let Some(switch) = switch {
                    let persisted = match result {
                        Ok(live) => {
                            live.join_attachment_owner().await.is_ok()
                                && live.diagnostic_persisted()
                        }
                        Err(failure) => failure.pending_diagnostic.is_none(),
                    };
                    match service.settle_if_saved(&id, &switch).await {
                        Ok(Some(_)) => {}
                        Ok(None) if !persisted => {
                            tracing::warn!(conversation_id=%id,"switch diagnostic could not be persisted");
                        }
                        Ok(None) => {
                            // Not saved: settled once the requested agent is
                            // stopped, which waits for this opening to be ready.
                            let service = service.clone();
                            let id = id.clone();
                            let actor = actor.clone();
                            nessa_telemetry::spawn(async move {
                                if let Err(error) =
                                    service.settle_switch(&id, &switch, &actor, None).await
                                {
                                    tracing::warn!(conversation_id = %id, %error, "an agent switch could not be settled; the next opening carries it on");
                                }
                            });
                        }
                        Err(error) => {
                            tracing::warn!(conversation_id = %id, %error, "an agent switch could not be settled; the next opening carries it on");
                        }
                    }
                }
                owner.ready.notify_waiters();
                if owner.failed_opening_released() {
                    let mut owners = service.inner.conversations.lock().await;
                    if owners
                        .get(&id)
                        .is_some_and(|known| Arc::ptr_eq(known, &owner))
                    {
                        owners.remove(&id);
                    }
                }
                // Opened or not, a view's lifecycle says so now.
                service.inner.live_changes.publish(&id);
                if let Ok(live) = result {
                    if let Some(ends) = live.lease.ends() {
                        service.stop_when_environment_ends(
                            id.clone(),
                            Arc::downgrade(&owner),
                            ends,
                        );
                    }
                    // A conversation a restart left with unfinished turns
                    // carries them on as soon as it is open again. The slot
                    // is let go first: the resume waits for the submission
                    // lock, and a close and a reopening ahead of it there
                    // must find this agent's history free, not held by a
                    // slot only this task still keeps
                    // (`a_read_behind_a_close_of_an_opening_agent_opens_it_again`).
                    let live = live.clone();
                    drop(owner);
                    service.resume_owed(&id, live).await;
                }
            });
        }
    }

    /// Stop the opening `slot` holds once its environment can no longer run
    /// anything for its lease: its SSH connection lost (row L10), the
    /// environment ending it past the duration it granted (row I7), or a
    /// paired environment's credential revoked while it runs (row I8). The
    /// lease ends for that cause, the system's stop and never a person's,
    /// recorded first like any other end; its End is still asked, and the
    /// environment answers it with what its own end took. There is no
    /// reconnect budget: a connection lost is the lease lost. Nothing is
    /// stopped once the slot is let go, stopping, or holds another opening;
    /// `ends` also resolves when the lease ends, so this never outlives the
    /// opening.
    fn stop_when_environment_ends(
        &self,
        id: ConversationId,
        slot: std::sync::Weak<Slot>,
        ends: super::EnvironmentFuture<'static, LeaseEndCause>,
    ) {
        let service = self.clone();
        tokio::spawn(async move {
            let cause = ends.await;
            let Some(slot) = slot.upgrade() else {
                return;
            };
            let current = service.inner.conversations.lock().await.get(&id).cloned();
            if !current.is_some_and(|current| Arc::ptr_eq(&current, &slot))
                || slot.stopping.load(Ordering::SeqCst)
            {
                return;
            }
            let (operation, prefix) = match cause {
                LeaseEndCause::Expired => ("environment_expired", "expired"),
                LeaseEndCause::Revoked => ("environment_revoked", "revoked"),
                LeaseEndCause::Stopped => ("environment_drained", "drained"),
                _ => ("environment_lost", "lost"),
            };
            let Ok(actor) =
                ActionContext::new("gateway", operation, format!("{prefix}-{}", Uuid::new_v4()))
            else {
                return;
            };
            tracing::warn!(conversation_id = %id, ?cause, "the environment ended this conversation's lease; stopping it");
            if let Err(stop) = service
                .stop_and_release(
                    &id,
                    slot,
                    &actor,
                    &McpAppInitiator::System,
                    cause,
                    AgentEnd::Close,
                )
                .await
            {
                tracing::warn!(conversation_id = %id, ?stop, "an environment-ended lease's stop did not confirm cleanup");
            }
        });
    }
    async fn wait_for_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
    ) -> Result<Arc<LiveConversation>, ConversationError> {
        loop {
            let ready = slot.ready.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            if let Some(result) = slot.value.get() {
                let response = result
                    .as_ref()
                    .cloned()
                    .map_err(|failure| failure.cause.clone());
                if slot.failed_opening_released() {
                    let mut owners = self.inner.conversations.lock().await;
                    if owners
                        .get(id)
                        .is_some_and(|known| Arc::ptr_eq(known, &slot))
                    {
                        owners.remove(id);
                    }
                }
                return response;
            }
            ready.await;
        }
    }
    async fn retire_mode_session(&self, id: &ConversationId) -> Result<(), ConversationError> {
        let actor = ActionContext::new(
            "gateway",
            "mode_recovery",
            format!("recovery-{}", Uuid::new_v4()),
        )
        .map_err(|_| ConversationError::ApprovalModeUncertain)?;
        self.retire_selection_session(id, &actor).await
    }
    async fn retire_selection_session(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if let Some(slot) = slot {
            self.retire_selection_slot(id, slot, actor).await?;
        }
        Ok(())
    }

    async fn retire_selection_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
    ) -> Result<(), ConversationError> {
        self.stop_and_release(
            id,
            slot.clone(),
            actor,
            &McpAppInitiator::System,
            LeaseEndCause::Stopped,
            AgentEnd::Suspend,
        )
        .await
        .map_err(|stop| match stop {
            StopFailure::Failed(error)
                if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
            {
                ConversationError::Agent(error)
            }
            _ => ConversationError::ApprovalModeUncertain,
        })
    }

    /// Recovery may retry a retained stop; publication may not read it.
    /// Capture the stopped slot before awaiting so cleanup cannot retarget a
    /// replacement owner. Healthy attached owners are not retired here.
    async fn finish_stopped_selection(&self, id: &ConversationId) -> Result<(), ConversationError> {
        let stopped = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .cloned()
            .filter(|slot| slot.stopping.load(Ordering::SeqCst));
        let Some(slot) = stopped else {
            return Ok(());
        };
        let actor = ActionContext::new(
            "gateway",
            "selection_recovery",
            format!("recovery-{}", Uuid::new_v4()),
        )
        .map_err(|_| ConversationError::Unavailable)?;
        self.retire_selection_slot(id, slot, &actor).await
    }

    async fn recover_mode_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_mode_change(id).await? else {
            return Ok(());
        };
        let mut request = pending_for(self.access(), id, &record, request)?;
        if request.prior == request.requested {
            match request.application {
                None
                | Some(
                    ConversationModeApplication::Applied | ConversationModeApplication::Deferred,
                ) => {}
                Some(
                    ConversationModeApplication::Refused | ConversationModeApplication::Uncertain,
                ) => return Err(ConversationError::ApprovalModeUncertain),
            }
        }
        if request.prior != request.requested {
            self.finish_stopped_selection(id).await?;
        }
        let committed = self.committed_history(id).await?;
        let configuration = committed
            .as_ref()
            .and_then(CommittedSession::snapshot)
            .and_then(|snapshot| snapshot.current_configuration.as_ref());
        if request.prior == request.requested
            || configuration.is_some_and(|configuration| {
                configuration.kind() == SessionConfigurationKind::ApprovalMode
                    && configuration.actor().principal_id()
                        == request.initiator_principal_id.as_str()
                    && configuration.actor().surface_id() == request.initiator_surface_id
                    && configuration.actor().request_id() == request.request_id
                    && configuration.after().approval_mode()
                        == Some(provider_approval_mode(request.requested))
                    && configuration.before().is_some_and(|prior| {
                        prior.approval_mode() == Some(provider_approval_mode(request.prior))
                    })
            })
        {
            let application = if request.prior == request.requested {
                request
                    .application
                    .unwrap_or(ConversationModeApplication::Applied)
            } else {
                ConversationModeApplication::Applied
            };
            let observed = ConversationModeRequest {
                application: Some(application),
                ..request
            };
            let saved = self
                .inner
                .metadata
                .observe_mode_application(id, &observed.request_id, application)
                .await?;
            if saved != observed {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            self.inner
                .mode_audit
                .record(
                    observed.clone(),
                    ConversationModeAuditPhase::RecoveryApplied,
                )
                .await
                .map_err(|_| ConversationError::Audit)?;
            if let Some(live) = self.live_now(id, caller).await? {
                if live.agent.approval_mode() != Some(provider_approval_mode(observed.requested)) {
                    if observed.prior == observed.requested {
                        return Err(ConversationError::ApprovalModeUncertain);
                    }
                    self.retire_mode_session(id).await?;
                }
            }
            let expected = ConversationModeRequest {
                state: ConversationModeRequestState::Applied,
                ..observed
            };
            let written = contain_mode_terminal(async {
                self.inner
                    .metadata
                    .finish_mode_change(
                        id,
                        &expected.request_id,
                        ConversationModeRequestState::Applied,
                    )
                    .await
            })
            .await;
            let terminal = match written {
                Ok(Ok(request)) => Some(request),
                _ => contain_mode_terminal(async {
                    self.inner
                        .metadata
                        .mode_change(id, &expected.request_id)
                        .await
                })
                .await
                .ok()
                .and_then(Result::ok)
                .flatten(),
            };
            if terminal.as_ref() != Some(&expected) {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            if let Some(live) = self.live_now(id, caller).await? {
                live.projection
                    .lock()
                    .await
                    .approval_mode(expected.requested);
            }
            return Ok(());
        }
        if configuration.is_some_and(|configuration| {
            configuration.after().approval_mode() != Some(provider_approval_mode(request.prior))
        }) {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        self.retire_mode_session(id).await?;
        if request.application.is_none() {
            self.inner
                .metadata
                .observe_mode_application(
                    id,
                    &request.request_id,
                    ConversationModeApplication::Uncertain,
                )
                .await?;
            request = ConversationModeRequest {
                application: Some(ConversationModeApplication::Uncertain),
                ..request
            };
        }
        self.inner
            .mode_audit
            .record(request.clone(), ConversationModeAuditPhase::Application)
            .await
            .map_err(|_| ConversationError::Audit)?;
        // The ownership row still carries the prior committed mode. Opening a
        // fresh Agent from that row re-applies it at session startup; no
        // requested-mode mutation is replayed.
        let live = self.resolve_unchecked(id, caller).await?;
        let _ = live.join_attachment_owner().await;
        // The newly attached provider was constructed from the committed row.
        // Verify that choice rather than sending a second mutation: fixed-mode
        // providers such as OpenCode have no live set-mode operation.
        if live.agent.attachment_status().phase() != AttachmentPhase::Attached
            || live.agent.approval_mode() != Some(provider_approval_mode(request.prior))
        {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        self.inner
            .mode_audit
            .record(
                request.clone(),
                ConversationModeAuditPhase::RecoveryRestored,
            )
            .await
            .map_err(|_| ConversationError::Audit)?;
        self.inner
            .metadata
            .finish_mode_change(
                id,
                &request.request_id,
                ConversationModeRequestState::NotApplied,
            )
            .await?;
        Ok(())
    }

    /// Change a native preset on the current owner, including during a turn.
    /// The SDK enforces checked-turn safety; the per-owner admission lock
    /// spans intent, native acknowledgement, audit and terminal storage.
    pub async fn set_approval_mode(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, ConversationError> {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        let asked = (self.clone(), id.clone(), caller.action_id.clone());
        supervised(async move {
            let result = async move {
            let _admission = service.admit().await?;
            let _mode = service.inner.records.mode_changes().lock(&id).await;
            let actor = caller.actor()?;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let matches_call = |request: &ConversationModeRequest| {
                request.conversation_id == id
                    && request.request_id == caller.action_id
                    && request.requested == mode
                    && request.organization_id == caller.organization_id
                    && request.initiator_principal_id == caller.principal_id
                    && request.initiator_surface_id == caller.surface_id
            };
            let saved_result = |request: &ConversationModeRequest| match request.state {
                ConversationModeRequestState::Applied if matches!(request.application, Some(ConversationModeApplication::Applied | ConversationModeApplication::Deferred)) => Ok(request.requested),
                ConversationModeRequestState::Applied | ConversationModeRequestState::Pending => Err(ConversationError::ApprovalModeUncertain),
                ConversationModeRequestState::NotApplied if request.application.is_some() => Err(ConversationError::ApprovalModeNotApplied),
                ConversationModeRequestState::NotApplied => Err(ConversationError::ApprovalModeUncertain),
            };
            if let Some(existing) = service
                .inner
                .metadata
                .mode_change(&id, &caller.action_id)
                .await?
            {
                if !matches_call(&existing) {
                    return Err(ConversationError::RequestConflict);
                }
                let saved = saved_result(&existing);
                // A replayed raise to Full reports its answers as the first
                // call did: what it could not answer is tried again, and a
                // failure still fails it (`raised_access.rs`). Only while
                // the chat still runs at Full, and its agent is live.
                if matches!(saved, Ok(ConversationApprovalMode::Full))
                    && existing.prior != ConversationApprovalMode::Full
                    && record.approval_mode() == ConversationApprovalMode::Full
                {
                    let slot = service.inner.conversations.lock().await.get(&id).cloned();
                    if let Some(slot) = slot {
                        if let Ok(live) = service.wait_for_slot(&id, slot).await {
                            let allowed = raised_access::replay_unsettled(
                                &id,
                                &live,
                                &actor,
                                &existing.request_id,
                            )
                            .await;
                            service.inner.live_changes.publish(&id);
                            allowed?;
                        }
                    }
                }
                return saved;
            }
            // A model change a restart or failed cleanup left pending is
            // settled first, as a send settles it, rather than refusing every
            // mode change until something else opens the conversation. A
            // pending mode change still refuses this one until an opening
            // or a send has settled it.
            if service.inner.metadata.pending_agent_switch(&id).await?.is_some() {
                return Err(ConversationError::RequestConflict);
            }
            service.recover_model_change(SelectionHeld::of_guard(&_mode), &id, &caller).await?;
            service.refuse_pending_model_change(&id, &caller).await?;
            if service.inner.metadata.pending_mode_change(&id).await?.is_some() {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            // Recovery may have applied a model change: read what it saved.
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            let agent = record.agent().ok_or(ConversationError::AgentUnsupported)?;
            let place = service.agent_brief(&id).await?.by(&caller);
            service
                .inner
                .agents
                .resolve_for(agent, record.model().as_str(), mode, &place)
                .await?;
            let live_slot = service.inner.conversations.lock().await.get(&id).cloned();
            let live = if let Some(slot) = live_slot {
                Some(service.wait_for_slot(&id, slot).await?)
            } else if mode != record.approval_mode()
                && service.committed_history(&id).await?.is_some_and(|committed| {
                    committed.snapshot().is_some_and(|snapshot| snapshot.current_configuration.is_some())
                })
            {
                // Retained SDK settings own the next attachment. Advance that
                // owner through its normal native control before acknowledging
                // metadata; Deferred cannot supersede its saved configuration.
                Some(service.resolve(&id, &caller).await?)
            } else {
                None
            };
            if let Some(live) = &live {
                let _ = live.join_attachment_owner().await;
                if live.agent.attachment_status().phase() != AttachmentPhase::Attached {
                    return Err(ConversationError::ApprovalModeUncertain);
                }
                if live.agent.approval_mode()
                    != Some(provider_approval_mode(record.approval_mode()))
                {
                    return Err(ConversationError::ApprovalModeNotApplied);
                }
            }
            let intent = ConversationModeRequest {
                conversation_id: id.clone(),
                organization_id: caller.organization_id.clone(),
                    request_id: caller.action_id.clone(),
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    prior: record.approval_mode(),
                    requested: mode,
                    state: ConversationModeRequestState::Pending,
                application: None,
                requested_at_ms: service.inner.clock.unix_milliseconds(),
            };
            let request = match service.inner.metadata.begin_mode_change(intent.clone()).await {
                Ok(request) => request,
                Err(error) => {
                    // A lost write acknowledgement must not cause a second
                    // provider mutation. Correlate the durable intent first.
                    return match service.inner.metadata.mode_change(&id, &caller.action_id).await {
                        Ok(Some(_)) | Err(_) => Err(ConversationError::ApprovalModeUncertain),
                        Ok(None) => Err(error),
                    };
                }
            };
            if request.state != ConversationModeRequestState::Pending {
                if !matches_call(&request) {
                    return Err(ConversationError::RequestConflict);
                }
                return saved_result(&request);
            }
            // The admitted prior and actor are the original intent's, not an
            // adapter reply's. A changed pending record cannot authorize an effect.
            if request != intent {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            // The durable intent is visible before the native call can wait.
            // Its overlay retains the committed preset and history cursor.
            if intent.prior != intent.requested {
                service.inner.live_changes.publish(&id);
            }
            let application = match &live {
                None => ConversationModeApplication::Deferred,
                Some(_) if mode == intent.prior => ConversationModeApplication::Applied,
                Some(live) => match live
                    .agent
                    .set_approval_mode(provider_approval_mode(mode), actor.clone())
                    .await
                {
                    Ok(()) => ConversationModeApplication::Applied,
                    Err(failure) => match failure.stage() {
                        ProviderOperationStage::BeforeEffect => ConversationModeApplication::Refused,
                        ProviderOperationStage::EffectUncertain => ConversationModeApplication::Uncertain,
                    },
                },
            };
            match service
                .inner
                .metadata
                .observe_mode_application(&id, &intent.request_id, application)
                .await {
                    Ok(_) => {},
                    Err(error) => {
                        drop(live);
                        if intent.prior != intent.requested {
                            let _ = service.retire_mode_session(&id).await;
                        }
                        return Err(error);
                    }
                };
            // The application audit describes the effect this owner observed.
            // Metadata's response cannot replace its target, actor or meaning.
            let request = ConversationModeRequest {
                application: Some(application),
                ..intent
            };
            if service
                .inner
                .mode_audit
                .record(request.clone(), ConversationModeAuditPhase::Application)
                .await
                .is_err()
            {
                drop(live);
                let _ = service.recover_mode_change(&id, &caller).await;
                return Err(ConversationError::Audit);
            }
            if application == ConversationModeApplication::Uncertain {
                drop(live);
                if let Err(error) = service.recover_mode_change(&id, &caller).await {
                    tracing::warn!(conversation_id = %id, %error, "approval-mode recovery remains pending");
                }
                return Err(ConversationError::ApprovalModeUncertain);
            }
            let state = if application == ConversationModeApplication::Refused {
                ConversationModeRequestState::NotApplied
            } else { ConversationModeRequestState::Applied };
            let expected = ConversationModeRequest {state, ..request};
            // Keep the admitted owner through invocation and polling faults:
            // a lost terminal acknowledgement still needs durable settlement.
            let write = contain_mode_terminal(async {
                service.inner.metadata.finish_mode_change(
                    &id, &expected.request_id, state,
                ).await
            }).await;
            let terminal = match write {
                Ok(Ok(terminal)) => Some(terminal),
                Ok(Err(_)) | Err(_) => contain_mode_terminal(async {
                    service.inner.metadata.mode_change(&id, &expected.request_id).await
                }).await.ok().and_then(Result::ok).flatten(),
            }.filter(|terminal| terminal == &expected);
            let Some(terminal) = terminal else {
                drop(live);
                // A changed selection may leave a stale held projection when
                // the terminal acknowledgement is lost. An unchanged request
                // owns no native effect and must not retire that owner.
                if expected.prior == expected.requested
                    || service.retire_mode_session(&id).await.is_ok()
                {
                    let _ = service.recover_mode_change(&id, &caller).await;
                }
                return Err(ConversationError::ApprovalModeUncertain);
            };
            if terminal.state == ConversationModeRequestState::NotApplied {
                return Err(ConversationError::ApprovalModeNotApplied);
            }
            if let Some(live) = live {
                live.projection.lock().await.approval_mode(terminal.requested);
                // A raise to Full is the person's answer to what the running
                // turn waits on: each agent review is allowed once
                // (`raised_access.rs`). An answer that could not be audited
                // fails the raise, though the mode stays taken.
                if terminal.requested == ConversationApprovalMode::Full
                    && terminal.prior != ConversationApprovalMode::Full
                {
                    let allowed = raised_access::allow_waiting_reviews(
                        &id,
                        &live,
                        &actor,
                        &terminal.request_id,
                    )
                    .await;
                    // Answers change live authority without an execution
                    // event: wake readers, failed or not.
                    service.inner.live_changes.publish(&id);
                    allowed?;
                }
            }
            Ok(terminal.requested)
            }
            .await;
            // However it ended — applied, refused, left pending — a view
            // shows the mode and any change still in progress.
            changed.0.publish(&changed.1);
            match result {
                Err(error) => {
                    let begun = asked.0.inner.metadata.mode_change(&asked.1, &asked.2).await;
                    Err(match begun {
                        Ok(None) => error,
                        Ok(Some(_)) | Err(_) => error.after_it_began(),
                    })
                }
                done => done,
            }
        })
        .await
    }

    /// Read a bounded current replacement projection; never replay provider input to reconstruct it.
    pub async fn read(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<ConversationView, ConversationError> {
        self.read_at(id, caller, ReadOpening::Open)
            .await
            .map(|(view, _)| view)
    }

    /// Capture the current locally owned execution after target admission.
    /// Opens no provider and does not infer activity from a bounded display view.
    pub async fn active_execution(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<Option<String>, ConversationError> {
        let _admission = self.admit().await?;
        let live = self.live_now(&id, &caller).await?;
        // Waiting for an already opening slot must not retain old target authority.
        self.check_view_access(&id, &caller).await?;
        Ok(live
            .and_then(|live| live.agent.active_execution_id())
            .map(|execution| execution.as_str().to_owned()))
    }

    /// Wakes an open view when a peer commits new facts for that conversation.
    pub fn retained_transcript_publisher(&self) -> Arc<dyn Fn(&ConversationId) + Send + Sync> {
        let changes = self.inner.live_changes.clone();
        Arc::new(move |id| changes.publish(id))
    }

    /// Follow `id`'s live facts: subscribe before [`Self::read_at`], and a
    /// change during or after that read is not missed.
    pub fn live_changes(&self, id: &ConversationId) -> tokio::sync::watch::Receiver<u64> {
        self.inner.live_changes.subscribe(id)
    }

    /// [`Self::read`], with where in the committed history the view was
    /// folded through: the projection's accepted position, so the cursor
    /// never runs ahead of, or behind, what the view shows. `opening` says
    /// whether a conversation with no agent live is opened to be read
    /// ([`ReadOpening`]).
    pub async fn read_at(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        opening: ReadOpening,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let opening = match self.inner.environment.sandboxes() {
            Some(_) => ReadOpening::LiveOnly,
            None => opening,
        };
        let setup = self.inner.setup.get().cloned();
        let read = self
            .read_at_without_setup(id.clone(), caller.clone(), opening)
            .await;
        let (mut view, cursor) = match (opening, read) {
            (ReadOpening::Open, Err(ConversationError::NotFound)) => {
                self.read_at_without_setup(id.clone(), caller, ReadOpening::LiveOnly)
                    .await?
            }
            (_, read) => read?,
        };
        // Read after the rest: a step that began during the read is shown,
        // and its change wakes the reader for the next one anyway.
        if let Some(steps) = setup {
            view.setup = steps.view(&id);
        }
        Ok((view, cursor))
    }

    async fn read_at_without_setup(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        opening: ReadOpening,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let _admission = self.admit().await?;
        // An explicit Open can recover a stopped owner; a follower may only
        // publish a readable owner. The same ordering applies to both controls.
        let ready = if matches!(opening, ReadOpening::Open) {
            self.inner.records.mode_changes().try_lock(&id)
        } else {
            None
        };
        let _selection = if let Some(guard) = ready {
            guard
        } else {
            if let Some(read) = self.pending_change_view(&id, &caller).await? {
                return Ok(read);
            }
            // While its cloud machine is made ready, which can take a minute
            // or more, a follower is not held until the agent opens, nor
            // behind the send waiting on it (which holds this lock): it reads
            // the history and how far the setup got, and the agent's own
            // view once the opening ends (`SetupSteps` wakes it each step).
            // Asked again on each change while it waits, since the first
            // step can come after the send took the lock.
            let steps = self
                .inner
                .setup
                .get()
                .filter(|_| matches!(opening, ReadOpening::LiveOnly));
            let mut changes = self.inner.live_changes.subscribe(&id);
            let mode_changes = self.inner.records.mode_changes();
            let locked = mode_changes.lock(&id);
            tokio::pin!(locked);
            loop {
                let Some(steps) = steps else {
                    break (&mut locked).await;
                };
                if steps.running(&id) && !self.opened(&id).await {
                    return self.read_unopened(&id, &caller).await;
                }
                tokio::select! {
                    guard = &mut locked => break guard,
                    changed = changes.changed() => {
                        if changed.is_err() {
                            break (&mut locked).await;
                        }
                    }
                }
            }
        };
        match opening {
            ReadOpening::Open => {
                let recovered = match self
                    .recover_model_change(SelectionHeld::of_guard(&_selection), &id, &caller)
                    .await
                {
                    Ok(()) => {
                        if let Some(pending) = self.inner.metadata.pending_agent_switch(&id).await?
                        {
                            self.carry_switch(
                                SelectionHeld::of_guard(&_selection),
                                &caller,
                                &pending,
                            )
                            .await?;
                        }
                        self.recover_mode_change(&id, &caller).await
                    }
                    Err(error) => Err(error),
                };
                if let Err(error) = recovered {
                    tracing::warn!(conversation_id = %id, %error, "a pending selection change could not be settled on opening; the view shows it pending");
                    // Read again after recovery: cleanup may have ended or
                    // replaced the owner a preceding view would have captured.
                    if let Some(read) = self.pending_change_view(&id, &caller).await? {
                        return Ok(read);
                    }
                    return Err(error);
                }
            }
            ReadOpening::LiveOnly => {
                if let Some(read) = self.pending_change_view(&id, &caller).await? {
                    return Ok(read);
                }
            }
        }
        let live = match opening {
            ReadOpening::Open => match self.resolve(&id, &caller).await {
                Ok(live) => live,
                Err(error) if error.refuses_selection_here() => {
                    return self.read_unopened(&id, &caller).await;
                }
                Err(error) => return Err(error),
            },
            ReadOpening::LiveOnly => match self.live_now(&id, &caller).await? {
                Some(live) => live,
                None => return self.read_unopened(&id, &caller).await,
            },
        };
        let (committed, order) = self.committed_with_order(&id).await?;
        let active = live.agent.active_execution_id();
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let model_effect = self
            .confirmed_model_effect(&record, committed.snapshot())
            .await?;
        let mut projection = live.projection.lock().await;
        if projection.replace_committed(&committed, &order, active.as_ref()) {
            projection.transcript_state(committed.state().into_view());
        }
        let operation_capabilities = live.agent.operation_capabilities();
        // The last known answer stands while the agent is being restored, so the
        // view never says no to what a send at the same moment would admit.
        let image_input = self
            .takes_images(&live.agent, live.opened_agent, operation_capabilities)
            .unwrap_or(projection.view().capabilities.image_input);
        projection.capabilities(ConversationCapabilities {
            queue: true,
            steer: true,
            resume: operation_capabilities.session_resume(),
            permissions: live.agent.capabilities().features().tool_use(),
            image_input,
            agent_features: operation_capabilities.into_view(),
        });
        projection.lifecycle(lifecycle_view(&live.agent));
        if let Some(effect) = model_effect {
            projection.model_selection(
                record.model().as_str().into(),
                record.approval_mode(),
                effect,
            );
        }
        let mut view = projection.read();
        let cursor = projection.committed_cursor();
        drop(projection);
        view.title = self.title(&id).await;
        view.sandbox = self.sandbox_view(&id);
        self.show_artifacts(&id, &mut view).await;
        // Every review waiting is listed from its live owner, never from
        // history: an answer by a person or a remembered choice leaves no
        // event there, so only the owner knows it is settled.
        let view = app_calls::with_reviews(
            view,
            agent_review_entries(&live.agent, committed.snapshot()),
            live.app_reviews.entries(),
            agent_question_entries(&live.agent, committed.snapshot(), &|initiator| {
                self.ask_is_for(&record, initiator, &caller)
            }),
        );
        self.check_view_access(&id, &caller).await?;
        let slot = self
            .readable_slot(&id)
            .await?
            .ok_or(ConversationError::Agent(AgentError::Closed))?;
        let same_owner = slot
            .value
            .get()
            .and_then(|value| value.as_ref().ok())
            .is_some_and(|known| Arc::ptr_eq(known, &live));
        if !same_owner {
            return Err(ConversationError::Agent(AgentError::Closed));
        }
        let view = self.with_background_tasks(&id, view).await?;
        self.check_view_access(&id, &caller).await?;
        Ok((view, cursor))
    }
    /// Whether `id` has an opening that has ended, opened or failed: one a
    /// read would not wait for.
    /// Whether a send or change holds `id`'s selection lock now.
    #[cfg(test)]
    pub(crate) fn selection_held(&self, id: &ConversationId) -> bool {
        self.inner.records.mode_changes().try_lock(id).is_none()
    }

    async fn opened(&self, id: &ConversationId) -> bool {
        self.inner
            .conversations
            .lock()
            .await
            .get(id)
            .is_none_or(|slot| slot.value.get().is_some())
    }
    /// The agent of `id` if one is live or opening (waited for), after the
    /// caller's access is checked; `None` when nothing has it open, or its
    /// opening failed. Opens nothing. A failed opening is not the follower's
    /// to report: it reads the committed history, and `conversation.read` or
    /// a send says why the agent did not open (row S28).
    async fn live_now(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<Arc<LiveConversation>>, ConversationError> {
        self.check_view_access(id, caller).await?;
        let slot = self.readable_slot(id).await?;
        match slot {
            // `wait_for_slot` fails only with the slot's own opening failure.
            Some(slot) => Ok(self.wait_for_slot(id, slot).await.ok()),
            None => Ok(None),
        }
    }
    /// The existing slot owns both submission admission and current publication.
    /// A retained stop cannot produce a clean replacement from its old projection
    /// (`retained_stopping_publication_refuses_current_reads_until_confirmed_cleanup`).
    async fn readable_slot(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Arc<Slot>>, ConversationError> {
        let slot = self.inner.conversations.lock().await.get(id).cloned();
        if slot
            .as_ref()
            .is_some_and(|slot| slot.stopping.load(Ordering::SeqCst))
        {
            return Err(ConversationError::Agent(AgentError::Closed));
        }
        Ok(slot)
    }
    /// Fetch a deferred restored conversation without starting an agent.
    ///
    /// A missing catalogue row and a tombstone are left alone. Importing after
    /// a finished delete would keep history nothing erases again.
    async fn prepare_restored_history(&self, id: &ConversationId) -> Result<(), ConversationError> {
        if self.inner.before_open.get().is_none() {
            return Ok(());
        }
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(());
        };
        if record.deletion().is_some() {
            return Ok(());
        }
        self.run_open_preparation(id).await
    }
    pub(crate) async fn run_open_preparation(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(prepare) = self.inner.before_open.get() else {
            return Ok(());
        };
        let conversation_id = id.to_string();
        let prepare = Arc::clone(prepare);
        nessa_telemetry::blocking(move || prepare.prepare(&conversation_id))
            .await
            .map_err(|_| ConversationError::Unavailable)?
    }
    pub async fn read_granted_view(
        &self,
        admission: &super::GrantedConversationRead,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let _admission = self.admit().await?;
        let record = admission.conversation();
        let (mut view, cursor) = self.project_unopened(record).await?;
        view.title = self.title(record.id()).await;
        Ok((bound_view(view), cursor))
    }

    /// A conversation nothing has open, as its committed records fold with
    /// no agent: read-only, lifecycle absent, nothing awaiting an answer.
    pub(super) async fn read_unopened(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let read = self.project_unopened(&record).await?;
        let (mut view, cursor) = self.read_only(read, &record, id, caller).await?;
        view.capabilities.image_input = match (self.inner.attachments.as_ref(), record.agent()) {
            (Some(attachments), Some(agent)) => {
                attachments.offers_images(agent, record.model().as_str())
            }
            _ => false,
        };
        Ok((view, cursor))
    }
    async fn project_unopened(
        &self,
        record: &Conversation,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        let id = record.id();
        // A view does not start an agent, but a deferred restored conversation
        // still has to be fetched before its history is read. A tombstone
        // already on the record is left alone: importing after a finished
        // delete would keep history nothing erases again.
        self.prepare_restored_history(id).await?;
        let (committed, order) = self.committed_with_order(id).await?;
        let mut projection = self.detached(id, &committed, &order);
        projection.selection(ConversationSelectionView {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().as_str().into(),
            approval_mode: record.approval_mode(),
        });
        if let Some(effect) = self
            .confirmed_model_effect(record, committed.snapshot())
            .await?
        {
            projection.model_selection(
                record.model().as_str().into(),
                record.approval_mode(),
                effect,
            );
        }
        let mut view = projection.read();
        self.show_artifacts(id, &mut view).await;
        Ok((view, projection.committed_cursor()))
    }
    /// What came before `before` in `id`'s committed history — after
    /// `after`, when given — for a reader scrolling back past what its view
    /// lists (`earlier_turns`). Reads only what is saved: nothing is opened.
    /// A point that names no turn of the history, or no place in its turn, is
    /// refused as invalid input: the reader's view is from another history.
    pub async fn read_earlier(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        before: &ConversationBound,
        after: Option<&ConversationBound>,
    ) -> Result<ConversationEarlier, ConversationError> {
        let _admission = self.admit().await?;
        self.check_view_access(id, caller).await?;
        // Whatever has it open now, without waiting on one opening or
        // stopping: a page of history needs neither.
        let running = self
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .and_then(|slot| {
                slot.value
                    .get()
                    .and_then(|value| value.as_ref().ok().cloned())
            })
            .and_then(|live| live.agent.active_execution_id());
        let (committed, order) = self.committed_with_order(id).await?;
        // Turns this gateway runs or holds queued are not ones a restart
        // left unresolved.
        let live: HashSet<String> = order
            .iter()
            .chain(running.as_ref())
            .map(|execution| execution.as_str().to_owned())
            .collect();
        let page = committed
            .snapshot()
            .and_then(|snapshot| {
                earlier_turns(
                    &id.to_string(),
                    snapshot,
                    self.inner.tool_uis.clone(),
                    before,
                    after,
                    &live,
                )
            })
            .ok_or(ConversationError::InvalidInput)?;
        self.check_view_access(id, caller).await?;
        Ok(page)
    }
    /// The committed history of `id`, and its pending order.
    async fn committed_with_order(
        &self,
        id: &ConversationId,
    ) -> Result<(CommittedSession, Vec<ExecutionId>), ConversationError> {
        self.committed_if_present_with_order(id)
            .await?
            .ok_or(ConversationError::NotFound)
    }

    /// Metadata-only creation and an admitted cold preset may precede the
    /// first SDK record. Missing history is distinct from unreadable history.
    async fn has_submission(
        &self,
        id: &ConversationId,
        execution: &ExecutionId,
    ) -> Result<bool, ConversationError> {
        Ok(self
            .committed_history(id)
            .await?
            .and_then(|committed| {
                committed.snapshot().map(|snapshot| {
                    snapshot
                        .invocations
                        .iter()
                        .any(|record| &record.request.execution_id == execution)
                })
            })
            .unwrap_or(false))
    }

    async fn committed_history(
        &self,
        id: &ConversationId,
    ) -> Result<Option<CommittedSession>, ConversationError> {
        let mut target = None;
        let mut reached = None;
        for _ in 0..COMMITTED_HISTORY_READS {
            let Some(committed) = self.read_committed(id).await? else {
                return match target {
                    None => Ok(None),
                    Some(_) => Err(ConversationError::Unavailable),
                };
            };
            let (incarnation, head) = target.get_or_insert_with(|| {
                (
                    committed.incarnation().to_owned(),
                    committed.observed_head(),
                )
            });
            if committed.incarnation() != incarnation
                || committed.status().freshness() == CommittedFreshness::Unknown
                || !committed.unreadable().is_empty()
                || committed.unreadable_truncated()
                || reached.is_some_and(|last| committed.downloaded() <= last)
            {
                return Err(ConversationError::Unavailable);
            }
            if committed.downloaded() >= *head
                && matches!(
                    committed.status().completeness(),
                    CommittedCompleteness::Complete | CommittedCompleteness::CompleteEmpty
                )
            {
                return Ok(Some(committed));
            }
            reached = Some(committed.downloaded());
        }
        Err(ConversationError::Unavailable)
    }

    async fn committed_if_present_with_order(
        &self,
        id: &ConversationId,
    ) -> Result<Option<(CommittedSession, Vec<ExecutionId>)>, ConversationError> {
        let Some(committed) = self.read_committed(id).await? else {
            return Ok(None);
        };
        let order = committed
            .snapshot()
            .map(SessionSnapshot::pending_order)
            .transpose()?
            .unwrap_or_default();
        Ok(Some((committed, order)))
    }

    async fn read_committed(
        &self,
        id: &ConversationId,
    ) -> Result<Option<CommittedSession>, ConversationError> {
        let session_id = conversation_session(id);
        let Some(committed) = self
            .inner
            .storage
            .read_committed(session_id.clone())
            .await?
        else {
            return Ok(None);
        };
        if committed.id() != &session_id {
            return Err(ConversationError::Storage(StorageError::IdentityMismatch));
        }
        Ok(Some(committed))
    }
    /// The one fold of committed records with no agent: a fresh read-only
    /// projection, no execution active.
    fn detached(
        &self,
        id: &ConversationId,
        committed: &CommittedSession,
        order: &[ExecutionId],
    ) -> Projection {
        let mut projection =
            Projection::new(id.to_string(), ConversationCapabilities::read_only(), None)
                .with_tool_uis(self.inner.tool_uis.clone());
        projection.replace_committed(committed, order, None);
        projection.transcript_state(committed.state().into_view());
        projection
    }
    /// A view nothing can act on through: the selection from the record,
    /// every capability off, nothing awaiting an answer, bounded.
    async fn read_only(
        &self,
        (mut view, cursor): (ConversationView, Option<CommittedCursor>),
        record: &Conversation,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(ConversationView, Option<CommittedCursor>), ConversationError> {
        view.selection = Some(ConversationSelectionView {
            agent: record.agent().ok_or(ConversationError::AgentUnsupported)?,
            model: record.model().as_str().into(),
            approval_mode: record.approval_mode(),
        });
        view.capabilities.queue = false;
        view.capabilities.steer = false;
        view.capabilities.resume = false;
        view.capabilities.permissions = false;
        view.capabilities.image_input = false;
        view.permissions.clear();
        view.questions.clear();
        view.title = self.title(id).await;
        view.sandbox = self.sandbox_view(id);
        self.check_view_access(id, caller).await?;
        let view = self.with_background_tasks(id, bound_view(view)).await?;
        self.check_view_access(id, caller).await?;
        Ok((view, cursor))
    }
    /// Both journals exclude each other; this is the one pending-view lookup
    /// used before waiting for a control and after explicit recovery.
    async fn pending_change_view(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<(ConversationView, Option<CommittedCursor>)>, ConversationError> {
        if let Some(read) = self.read_pending_model_change(id, caller).await? {
            return Ok(Some(read));
        }
        self.read_pending_mode_change(id, caller).await
    }

    async fn read_pending_mode_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<(ConversationView, Option<CommittedCursor>)>, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_reader(&record, caller)?;
        let Some(request) = self.inner.metadata.pending_mode_change(id).await? else {
            return Ok(None);
        };
        let request = pending_for(self.access(), id, &record, request)?;
        let change =
            (request.prior != request.requested).then(|| ConversationApprovalModeChangeView {
                request_id: request.request_id,
                requested_mode: request.requested.as_str().into(),
                status: if request.application.is_some() {
                    ConversationApprovalModeChangeStatus::RecoveryRequired
                } else {
                    ConversationApprovalModeChangeStatus::Changing
                },
            });
        let slot = self.readable_slot(id).await?;
        let live = slot
            .as_ref()
            .and_then(|slot| slot.value.get())
            .and_then(|result| result.as_ref().ok())
            .cloned();
        let committed = self.committed_if_present_with_order(id).await?;
        let read = if let Some((committed, order)) = &committed {
            if let Some(live) = &live {
                let active = live.agent.active_execution_id();
                let mut projection = live.projection.lock().await;
                let accepted = projection.replace_committed(committed, order, active.as_ref());
                if accepted {
                    projection.transcript_state(committed.state().into_view());
                }
                (
                    projection.read_with_mode_change(change.clone()),
                    projection.committed_cursor(),
                )
            } else {
                let projection = self.detached(id, committed, order);
                (
                    projection.read_with_mode_change(change),
                    projection.committed_cursor(),
                )
            }
        } else {
            if live.is_some() {
                return Err(ConversationError::ApprovalModeUncertain);
            }
            let projection =
                Projection::new(id.to_string(), ConversationCapabilities::read_only(), None);
            (projection.read_with_mode_change(change), None)
        };
        self.pending_selection_read(
            read,
            &record,
            id,
            caller,
            live.as_ref(),
            committed
                .as_ref()
                .and_then(|(committed, _)| committed.snapshot()),
        )
        .await
        .map(Some)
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
    /// The title a list shows for the conversation, which a read shows too:
    /// one rule, the summary's, whichever of the two is drawing it
    /// (`a_read_carries_the_title_the_list_shows`). A summary that cannot be
    /// read is logged and the view goes without a title.
    pub async fn title(&self, id: &ConversationId) -> Option<String> {
        self.saved_title(id).await.unwrap_or_else(|error| {
            tracing::warn!(
                conversation_id = %id,
                %error,
                "conversation summary could not be read; the view has no title"
            );
            None
        })
    }

    pub async fn saved_title(
        &self,
        id: &ConversationId,
    ) -> Result<Option<String>, ConversationError> {
        let summary = self.inner.summaries.load(id).await?;
        Ok(summary
            .as_ref()
            .and_then(ConversationSummary::title)
            .map(|title| title.as_str().to_owned()))
    }

    pub fn check_message(&self, execution: &str, text: &str) -> Result<(), ConversationError> {
        Self::canonical_user_message(
            self.inner.limits.max_input_bytes,
            execution,
            SubmittedMessage {
                text: text.to_owned(),
                ..SubmittedMessage::default()
            },
        )
        .map(|_| ())
    }
    /// The command bytes a receipt may name. Invalid input is refused here, before
    /// any durable stage, because a request that was never sent must stay reusable
    /// once its bytes are corrected.
    fn canonical_user_message(
        max_input_bytes: usize,
        execution_id: &str,
        message: SubmittedMessage,
    ) -> Result<(ExecutionId, UserMessage), ConversationError> {
        let mut message = message;
        if message.returns_ask {
            if message.text.trim().is_empty() {
                return Err(ConversationError::InvalidInput);
            }
            message.text = nessa_session_view::view::return_prompt(&message.text);
        }
        if message.text.len() > max_input_bytes {
            return Err(ConversationError::InvalidInput);
        }
        let execution =
            ExecutionId::new(execution_id).map_err(|_| ConversationError::InvalidInput)?;
        // Blank text is no text. The message's own rules then decide whether
        // what remains is a message: some text, some images, or both.
        let prompt = (!message.text.trim().is_empty())
            .then(|| PromptText::new(message.text))
            .transpose()
            .map_err(|_| ConversationError::InvalidInput)?;
        let images = message
            .images
            .into_iter()
            .map(|image| {
                ImageReference::new(
                    Sha256Digest::parse(&image.digest)
                        .map_err(|_| ConversationError::InvalidInput)?,
                    ImageMediaType::parse(&image.media_type)
                        .map_err(|_| ConversationError::InvalidInput)?,
                    image.size,
                )
                .map_err(|_| ConversationError::InvalidInput)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Nothing is opened, resolved, or followed here. Whether the file
        // is there is only true or false when the agent opens it, which is
        // later than this and behind a permission the reader answers, so a
        // check now would prove nothing and would refuse a file the reader
        // is about to create. What the gateway does check is the whole of
        // what it can: that the path can be said faithfully, which is the
        // domain's rule and which every path travels through.
        let files = message
            .files
            .into_iter()
            .map(|file| LinkedFile::new(file.path).map_err(|_| ConversationError::InvalidInput))
            .collect::<Result<Vec<_>, _>>()?;
        let message = UserMessage::new(
            prompt,
            images,
            files,
            message
                .uploads
                .into_iter()
                .map(|file| {
                    UploadedFileReference::new(
                        Sha256Digest::parse(&file.digest)
                            .map_err(|_| ConversationError::InvalidInput)?,
                        nessa_agent_domain::common::value_objects::MediaType::parse(
                            &file.media_type,
                        )
                        .map_err(|_| ConversationError::InvalidInput)?,
                        file.size,
                        file.name,
                    )
                    .map_err(|_| ConversationError::InvalidInput)
                })
                .collect::<Result<Vec<_>, _>>()?,
        )
        .map_err(|_| ConversationError::InvalidInput)?
        .asking(
            message
                .artifact
                .map(|ask| {
                    ArtifactAsk::new(
                        &ask.artifact,
                        ask.version,
                        ask.quote.as_deref(),
                        ask.comment.as_deref(),
                    )
                    .map_err(|_| ConversationError::InvalidInput)
                })
                .transpose()?,
        );
        Ok((execution, message))
    }

    /// Admit one SDK-owned queued/steering input. Its completion outlives this call and its socket.
    pub async fn submit(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<SubmissionReceipt, ConversationError> {
        self.submit_as(
            id,
            caller,
            execution_id,
            message,
            mode,
            Writer::Person(Initiation::owner(), true),
        )
        .await
        .map_err(SubmitFailure::into_error)
    }
    /// [`Self::submit`], written by `writer`. A message admitted while the
    /// conversation is idle — nothing runs, nothing waits — takes the
    /// contexts its apps hold, under the submission lock, and carries them
    /// ahead of what it says: they leave their mounts there and then. If it
    /// is then refused, or fails before the agent was asked, they went
    /// nowhere, and each is reported dropped as the task's
    /// [`Taken`](super::app_reviews::Taken) goes (`ContextDropped{not_sent}`,
    /// by the system); if whether the agent has it is unknown, they follow
    /// it, with no drop recorded. A message refused before the take, queued
    /// behind a turn or steered into one takes none, and leaves them held
    /// (`docs/design/mcp-app-calls.md`, rows C9–C11b).
    ///
    /// An app's message is refused [`ConversationError::TurnRunning`] while a
    /// turn runs or input waits, so it never queues behind the person's own
    /// or fills the queue
    /// (`m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs`).
    ///
    /// What M10 guarantees of an app's message (`docs/design/mcp-app-calls.md`):
    /// one admitted in one opening is never sent into another, and its
    /// submission opens none — a closed conversation is not opened again for
    /// it (`m10_a_message_admitted_in_one_opening_is_not_sent_into_another`,
    /// `m10_a_close_that_took_the_lock_first_refuses_an_allowed_message_and_opens_nothing`).
    ///
    /// A failure says how far the submission got: whether the agent was
    /// asked to take it, so that one refused or failed before then is known
    /// not to have reached it ([`SubmitFailure`]). An app's message refused
    /// before then, for whatever reason, while its own apps say its opening
    /// had ended or its mount been released when it was refused, is refused
    /// as that ([`McpAppError::Cancelled`], row M10): the stop or release
    /// came first
    /// (`m10_a_stop_that_ended_the_messages_opening_before_the_enqueue_is_m10_by_the_system`).
    /// One that came after the refusal leaves it as it was
    /// (`m10_a_release_after_a_turn_running_refusal_keeps_turn_running`).
    /// Admit a turn `grant` sends to `live`, or refuse it
    /// `DrivePolicyUnenforceable` (row J26): its agent must ask about every
    /// call outside its Ask-mode floor (Claude or Codex, not OpenCode), run
    /// in the Ask approval mode, attached, with native hooks off, and the
    /// grant's policy at the admitted revision must be read from its journal.
    /// The policy is kept for the conversation, where its calls are checked.
    async fn admit_drive_turn(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        grant: &GrantInitiator,
        non_default_mode: bool,
    ) -> Result<(), ConversationError> {
        self.check_drive_turn(live, id, grant, non_default_mode)
            .await
            .unwrap_or(Err(ConversationError::DrivePolicyUnenforceable))
    }

    /// [`Self::admit_drive_turn`]'s verdict, or `Err` when the grant's policy
    /// could not be read at all: a resume tells "this grant no longer admits
    /// it" from "not known now", and leaves the second for the next try.
    async fn check_drive_turn(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        grant: &GrantInitiator,
        non_default_mode: bool,
    ) -> Result<Result<(), ConversationError>, ConversationError> {
        let refused = Ok(Err(ConversationError::DrivePolicyUnenforceable));
        let Some(drive) = self.inner.drive.get() else {
            return refused;
        };
        if live.tool_source.is_none() || non_default_mode {
            return refused;
        }
        if self.inner.directory.get().is_some_and(|directory| {
            super::drive_tools::folder_grant_unkept(directory, grant.grant(), live.tool_source)
        }) {
            return refused;
        }
        let _ = live.join_attachment_owner().await;
        if live.agent.attachment_status().phase() != AttachmentPhase::Attached
            || live.agent.approval_mode() != Some(ProviderApprovalMode::Ask)
        {
            return refused;
        }
        match drive
            .grants
            .policy_at(id, grant.grant(), grant.policy_revision())
            .await
        {
            Ok(Some(policy)) => {
                live.admitted_policies
                    .admit(grant.grant(), grant.policy_revision(), policy);
                Ok(Ok(()))
            }
            Ok(None) => refused,
            Err(error) => Err(error),
        }
    }

    /// Bind what checks a Drive grant's tools. A second bind is ignored;
    /// unbound, no Drive turn is admitted.
    pub fn bind_drive_tools(&self, drive: DriveTools) {
        let _ = self.inner.drive.set(drive);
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
    pub fn bind_fence_capture(&self, capture: Arc<dyn FenceCapture>) {
        let _ = self.inner.fence_capture.set(capture);
    }

    pub(super) async fn submit_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        self.submit_admitted_as(id, caller, execution_id, message, mode, writer, false)
            .await
    }
    /// [`Self::submit_as`] for a caller already holding admission for the
    /// whole call (`held`), which is not asked for again. Tokio's lock is
    /// fair: a second read queues behind a waiting retirement, which waits on
    /// the first, and neither moves until retirement gives up waiting.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn submit_admitted_as(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        self.submit_admitted_as_permitted(
            id,
            caller,
            execution_id,
            message,
            mode,
            writer,
            held,
            None,
            None,
        )
        .await
    }

    /// Reuse the scheduler's selection lock without queueing behind ourselves.
    #[allow(clippy::too_many_arguments)]
    async fn submit_admitted_as_permitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        selection: Option<Arc<SubmissionPermit>>,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
    ) -> Result<SubmissionReceipt, SubmitFailure> {
        // A message that reaches an agent between a failed turn and its
        // recovery is refused with nothing taken (`Halt::Again`): the agent
        // is stopping, or would run it at a mode other than the
        // conversation's. It is offered again until the agent has recovered,
        // or is found stuck and the conversation opened again, for as long
        // as a stop may take. Every offer carries the same message identity,
        // so one the agent did take is answered with its own delivery
        // (`messages_sent_while_a_failed_turn_settles_are_not_refused_for_the_mode`).
        // What an offer took from the apps and was refused with is offered
        // again with the message, not reported dropped and then missing
        // from it; should no offer be taken, it is reported dropped unsent
        // as this goes (row C11).
        let deadline = nessa_timer::clock::now() + self.inner.deletion_budgets.stop;
        let carried = Carried::default();
        // Who answers for the turn's span between offers.
        let hand_off = SpanHandOff::default();
        let (asked, outcome) = loop {
            if selection.is_none() && !writer.is_app() {
                if let Ok(execution) = ExecutionId::new(execution_id.as_str()) {
                    self.align_to_profile(&id, &caller, &execution, held).await;
                }
            }
            let (asked, submission) = self.submission_future_permitted(
                id.clone(),
                caller.clone(),
                execution_id.clone(),
                message.clone(),
                mode,
                writer.clone(),
                held,
                carried.clone(),
                selection.clone(),
                on_admission.clone(),
                hand_off.clone(),
            );
            let outcome = nessa_telemetry::spawn(submission).await;
            if !matches!(outcome, Ok(Err(Halt::Again(_)))) || nessa_timer::clock::now() >= deadline
            {
                break (asked, outcome);
            }
            nessa_timer::clock::sleep(std::time::Duration::from_millis(10)).await;
        };
        let asked = asked.load(Ordering::SeqCst);
        hand_off.finish(
            &self.telemetry(),
            &id.to_string(),
            &execution_id,
            self.inner.clock.as_ref(),
        );
        let failure = match outcome {
            Ok(Ok(receipt)) => return Ok(receipt),
            // Only before anything is asked: admission, and the resolve.
            Ok(Err(Halt::Retired)) => SubmitFailure::Retired,
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) if asked => {
                SubmitFailure::Asked(error)
            }
            Ok(Err(Halt::Failed(error) | Halt::Again(error))) => SubmitFailure::NotAsked(error),
            Err(_) => SubmitFailure::TaskFailed { asked },
        };
        Err(failure)
    }
    /// The submission task, shared by normal supervision and controlled polling
    /// in the desktop-stop ordering test. Refusal attribution stays on this task.
    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    fn submission_future(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        carried: Carried,
    ) -> (
        Arc<AtomicBool>,
        impl Future<Output = Result<SubmissionReceipt, Halt>> + Send + 'static,
    ) {
        self.submission_future_permitted(
            id,
            caller,
            execution_id,
            message,
            mode,
            writer,
            held,
            carried,
            None,
            None,
            SpanHandOff::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn submission_future_permitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution_id: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
        writer: Writer,
        held: bool,
        carried: Carried,
        selection: Option<Arc<SubmissionPermit>>,
        on_admission: Option<Arc<dyn AdmissionNotice>>,
        hand_off: SpanHandOff,
    ) -> (
        Arc<AtomicBool>,
        impl Future<Output = Result<SubmissionReceipt, Halt>> + Send + 'static,
    ) {
        let service = self.clone();
        // Set just before the agent is asked to take it, on the submission's
        // own task: what the caller reads to know whether it was.
        let asked = Arc::new(AtomicBool::new(false));
        let asking = asked.clone();
        // Who wrote it, read as it is refused (M10).
        let refused_for = writer.clone();
        let asked_when_refused = asked.clone();
        let submission = async move {
            let _admission = if held {
                None
            } else {
                Some(service.admit().await?)
            };
            let _mode = if selection.is_some() {
                None
            } else {
                Some(service.inner.records.mode_changes().lock(&id).await)
            };
            let _selection = selection;
            let held_selection = match (&_selection, &_mode) {
                (Some(permit), _) => SelectionHeld::of_permit(permit),
                (_, Some(guard)) => SelectionHeld::of_guard(guard),
                _ => unreachable!(),
            };
            if writer.opens_nothing() {
                service.refuse_pending_model_change(&id, &caller).await?;
            } else {
                service
                    .recover_submission_selection(held_selection, &id, &caller)
                    .await?;
            }
            if nudge::settled_execution(&execution_id).is_some()
                && !matches!(writer, Writer::Nudge(_))
            {
                Err(ConversationError::InvalidInput)?;
            }
            let actor = caller.actor()?;
            let expected_ask_id = message.expected_ask_id.clone();
            let returns_ask = message.returns_ask;
            let follows_up = message.follow_up_of.is_some();
            let voice_grant_id = message.voice_grant_id.clone();
            let settle_text = message.text.clone();
            let expected_selection = message.expected_selection.clone();
            let sent_from = message.sent_from.clone();
            let (execution, message) = Self::canonical_user_message(
                service.inner.limits.max_input_bytes,
                &execution_id,
                message,
            )?;
            // A deferred restored conversation is fetched before a message
            // opens an agent. A missing source refuses the send, and does not
            // start a fresh session over the history that was not fetched.
            service.prepare_restored_history(&id).await?;
            if let Some(ask) = message.artifact() {
                if writer.is_owner()
                    && caller.person.is_none()
                    && !service.has_submission(&id, &execution).await?
                {
                    service
                        .link_asked_artifact(&id, &caller, ask.artifact())
                        .await?;
                }
                if let Some(thread) = ask.comment() {
                    if !service.thread_held(&id, &ask.artifact(), &thread).await?
                        && !service.has_submission(&id, &execution).await?
                    {
                        return Err(ConversationError::CommentTargetGone.into());
                    }
                }
            }
            let team_turn = match service.inner.metadata.load(&id).await? {
                Some(record) if service.profile_governs(&record) => {
                    match service.turn_profile(&record).await {
                        Ok(turn) => turn,
                        Err(refused) => {
                            if !service.has_submission(&id, &execution).await? {
                                return Err(refused.into());
                            }
                            None
                        }
                    }
                }
                _ => None,
            };
            // An app's message is for a live opening, and opens none: one
            // ended by the desktop stopping the agent is refused below, not
            // opened again for it.
            // An opening this message waits on is its own: the view says
            // so, and a reply says how long the machine took.
            let _sending = service
                .inner
                .setup
                .get()
                .map(|steps| steps.sending(&id, &execution_id));
            let (mut owner, mut live) = service
                .resolve_opening(&id, &caller, !writer.opens_nothing())
                .await?;
            // A message is use: an agent is not parked from under it.
            owner.touch(service.inner.clock.unix_milliseconds());
            // Opened again at most once for this message: by the stuck agent
            // it found, or by one that failed while it was being checked.
            let mut reopened = false;
            let (original, saved_initiation, saved_facts, known, non_default_mode) = {
                // An agent that stopped itself and waits for its owner's
                // close takes nothing more (`Agent::awaits_close`): the
                // conversation is stopped, not gone, so a person's message
                // closes it and opens the conversation again, as a desktop
                // stop would have. So is one whose attachment failed, or that
                // lost the conversation's approval mode with it
                // (`resumption::stuck`): it would open again at the mode it
                // was first opened with, and the check below would refuse
                // every message for as long as it lived. Its failed turn and
                // what was queued behind it settle first, as they do before
                // the gateway's own retry closes it; a message that came
                // while they settle waits for that rather than being refused
                // (`messages_sent_while_a_failed_turn_settles_are_not_refused_for_the_mode`).
                // An app's message opens nothing, and is refused below as
                // before.
                let refused = live.agent.attachment_status().phase()
                    == AttachmentPhase::Failed(AttachmentFailureCode::ContextNotRestored);
                let reopen = if reopened
                    || refused
                    || writer.opens_nothing()
                    || owner.stopping.load(Ordering::SeqCst)
                {
                    None
                } else if live.agent.awaits_close()
                    || (resumption::stuck(&live).await && service.settles(&live).await)
                {
                    Some(Reopen::Ended)
                } else if service.reach_moved(&id, &owner, &live, &execution).await {
                    Some(Reopen::ReachMoved)
                } else {
                    None
                };
                if let Some(reason) = reopen {
                    // The ended agent holds its history's lease until the last
                    // handle goes, so this one goes before the conversation
                    // opens again.
                    drop(live);
                    service.reopen_ended(&id, owner, reason).await;
                    (owner, live) = service.resolve_opening(&id, &caller, true).await?;
                    reopened = true;
                }
                service.finish_agent_switch_before_submission(&id).await?;
                // A submission the agent already has is the agent's to answer:
                // the same message recovers its original delivery and any
                // other is a conflict, whatever this conversation holds today.
                // Its images were checked when it was first accepted. Asking
                // again would turn a retry of a delivered turn into "not
                // found" once its upload was let go, where the same retry of a
                // text turn succeeds. A retry carries what its saved record
                // holds, never what is held now: the agent compares it with
                // the message it has
                // (`c12_a_retry_of_a_message_the_agent_has_carries_what_its_record_holds`).
                let original = live
                    .agent
                    .session_manager()
                    .snapshot()
                    .await
                    .and_then(|snapshot| {
                        snapshot
                            .invocations
                            .iter()
                            .find(|record| record.request.execution_id == execution)
                            .map(|record| {
                                (
                                    record.request.clone(),
                                    (record.initiation.clone(), record.host_facts.clone()),
                                )
                            })
                    });
                if original.is_none() {
                    if let Some(expected) = &expected_selection {
                        if !matches!(
                            service.classify_selection(&id, expected).await?,
                            MutationPlan::Effect
                        ) {
                            return Err(ConversationError::SelectionChanged.into());
                        }
                    }
                }
                if refused && original.is_none() {
                    return Err(ConversationError::Agent(AgentError::AttachmentUnavailable(
                        AttachmentPhase::Failed(AttachmentFailureCode::ContextNotRestored),
                    ))
                    .into());
                }
                let (original, saved) = original.unzip();
                let (saved_initiation, saved_facts) = saved.unzip();
                let known = original.is_some();
                // A submission the agent already has shares the span its
                // first offer opened, and that turn is running: an earlier
                // pass of this attempt that was offered again must not end
                // it as refused.
                if known {
                    hand_off.taken_over();
                } else if !owner.stopping.load(Ordering::SeqCst) {
                    let model = live.agent.capabilities().model().model_id().to_owned();
                    let brief = AgentBrief {
                        initiator: Some(actor.clone()),
                        conversation: Some(id.clone()),
                        ..Default::default()
                    };
                    service
                        .inner
                        .agents
                        .admit_model(live.opened_agent, &model, &brief)
                        .await?;
                }
                // A thread its agent closed is open again for new work. A
                // retry of a message the agent already has is not new work:
                // the turn that closed the thread may be that very message.
                if !known && owner.closing.load(Ordering::SeqCst) {
                    service.inner.metadata.open_thread(&id).await?;
                    service.refresh_closing(&id, &owner).await?;
                }
                // Asked under the submission lock, which a desktop stop takes
                // to mark the owner: an owner being stopped is handed no new
                // message (`an_owner_marked_as_stopping_is_handed_no_message`,
                // #528), before anything about it is recorded. A message it
                // already has is still answered with its own delivery
                // (`a_retry_of_a_message_the_stopping_owner_has_recovers_its_delivery`).
                if owner.stopping.load(Ordering::SeqCst) && !known {
                    return Err(ConversationError::Agent(AgentError::Closed).into());
                }
                let non_default_mode = live
                    .projection
                    .lock()
                    .await
                    .view()
                    .selection
                    .as_ref()
                    .is_some_and(|selection| {
                        selection.approval_mode != ConversationApprovalMode::Ask
                    });
                if (non_default_mode
                    || service
                        .inner
                        .metadata
                        .requires_mode_verification(&id)
                        .await?)
                    && !mode_holds(&live).await
                {
                    // Its attachment failed, lost its mode, or is opening
                    // again at the agent's first mode, after it was looked at
                    // above, or it has not settled yet: offered again (see
                    // `submit_as`), it is found settled and stuck, and the
                    // conversation opened again.
                    if !reopened
                        && !writer.opens_nothing()
                        && !owner.stopping.load(Ordering::SeqCst)
                    {
                        return Err(Halt::Again(ConversationError::ApprovalModeNotApplied));
                    }
                    return Err(ConversationError::ApprovalModeNotApplied.into());
                }
                (
                    original,
                    saved_initiation,
                    saved_facts,
                    known,
                    non_default_mode,
                )
            };
            // New work of a governed principal (an installed app) is admitted
            // under its gate, held until this future ends, past the enqueue:
            // the next call it makes, and a fence, find this one landed
            // (`principals`). A message the agent already has is not new.
            let mut principal = if known {
                None
            } else {
                service.admit_principal(&caller, Some(&id)).await?
            };
            if let Some(admitted) = principal.as_mut() {
                admitted.working(&id);
            }
            // Checked above, and again by the agent as it admits the turn:
            // its attachment can fail in between, and a turn admitted then
            // would run at the mode the agent was opened with.
            let required_mode = if non_default_mode
                || service
                    .inner
                    .metadata
                    .requires_mode_verification(&id)
                    .await?
            {
                live.projection
                    .lock()
                    .await
                    .view()
                    .selection
                    .as_ref()
                    .map(|selection| provider_approval_mode(selection.approval_mode))
            } else {
                None
            };
            // A Drive grant's turn is admitted only where every call it asks
            // about is checked against the grant's policy, and is saved as
            // checked (rows J26 and J27).
            // A retry by the same initiator is answered from what was saved,
            // checked or not, and is not admitted again; one by another is
            // the agent's conflict to refuse.
            let retried = saved_initiation
                .filter(|saved| saved.initiator() == writer.initiation().initiator());
            // Read before `retried` moves into `initiation`. A saved turn's
            // retry is not checked again.
            let fresh = retried.is_none();
            let initiation = match (retried, writer.initiation().initiator()) {
                (Some(saved), _) => saved,
                (None, Initiator::Owner) => Initiation::owner(),
                (None, Initiator::Grant(grant)) => {
                    service
                        .admit_drive_turn(&live, &id, grant, non_default_mode)
                        .await?;
                    Initiation::checked_grant(grant.clone())
                }
                (None, Initiator::Shared(person)) => {
                    service
                        .admit_shared_turn(
                            &live,
                            &id,
                            person,
                            non_default_mode,
                            crate::application::RequestShape {
                                attachments: !message.images().is_empty(),
                                files: !message.files().is_empty() || !message.uploads().is_empty(),
                                receipt_operation: None,
                                grantee: None,
                                ..Default::default()
                            },
                        )
                        .await?;
                    Initiation::shared(person.clone())
                }
                (None, Initiator::Agent(source)) => Initiation::agent(source.clone()),
            };
            if !message.images().is_empty() && !known {
                // Refuse before acceptance what the agent would refuse at dispatch,
                // and any digest this conversation did not upload itself.
                let operation_capabilities = live.agent.operation_capabilities();
                let attachments = service
                    .inner
                    .attachments
                    .as_ref()
                    .filter(|_| {
                        service.takes_images(&live.agent, live.opened_agent, operation_capabilities)
                            != Some(false)
                    })
                    .ok_or(ConversationError::ImagesUnsupported)?;
                let limits = live.agent.capabilities().image_input().cloned();
                for image in message.images() {
                    if !attachments
                        .holds(&caller.organization_id, &id, image)
                        .await?
                    {
                        return Err(ConversationError::AttachmentNotFound.into());
                    }
                    if let Some(limits) = &limits {
                        limits
                            .check(image.media_type(), image.size())
                            .map_err(|violation| {
                                ConversationError::Agent(AgentError::ImageInputRefused(
                                    violation.into(),
                                ))
                            })?;
                    }
                }
            }
            if !message.uploads().is_empty() && !known {
                let attachments = service
                    .inner
                    .attachments
                    .as_ref()
                    .ok_or(ConversationError::AttachmentNotFound)?;
                let timer = service
                    .inner
                    .input_files
                    .as_ref()
                    .ok_or(ConversationError::AttachmentNotFound)?
                    .timer
                    .as_ref();
                for file in message.uploads() {
                    if !crate::timer::within(
                        timer,
                        timer.now() + std::time::Duration::from_secs(10),
                        attachments.holds_file(&caller.organization_id, &id, file),
                    )
                    .await
                    .map_err(|_| ConversationError::AttachmentNotFound)??
                    {
                        return Err(ConversationError::AttachmentNotFound.into());
                    }
                }
                for (index, file) in message.uploads().iter().enumerate() {
                    super::input_files::record_input(
                        timer,
                        service.inner.file_link_audit.as_ref(),
                        super::InputFileAudit {
                            conversation: id.clone(),
                            organization: caller.organization_id.clone(),
                            execution: execution_id.clone(),
                            lease: None,
                            attempt: format!("submission-{}-{index}", execution_id),
                            file: file.clone(),
                            stage: super::InputFileStage::Submitted,
                            destination: None,
                            delivered: false,
                            failure: None,
                            initiator: Some((
                                caller.principal_id.clone(),
                                caller.surface_id.clone(),
                            )),
                            observed_at_ms: service.inner.clock.unix_milliseconds(),
                        },
                    )
                    .await?;
                }
            }
            // A message naming paths is recorded before it is admitted, and
            // what is recorded is the naming — not a read, and not even a
            // successful admission, both of which happen later and may not
            // happen at all. Before rather than after because the failure to
            // avoid is an agent holding a path with no record of who pointed it
            // there; a record for a submission that is then refused is the
            // harmless direction, and is still true.
            //
            // Only for a submission the agent has not already seen. A retry is
            // the SDK's to settle: the same message recovers its original
            // delivery, and any other message under the same identity is a
            // conflict it refuses. Recording here would write evidence naming
            // paths that the conflicting retry never delivered — and, because
            // the first submission of that identity may have named no files at
            // all and so written nothing to contradict, that evidence would
            // stand unopposed. That is the forgery this condition closes.
            if !message.files().is_empty() && !known {
                service
                    .inner
                    .file_link_audit
                    .record(ConversationFileLinkAuditRecord {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        execution_id: execution_id.clone(),
                        paths: message
                            .files()
                            .iter()
                            .map(|file| file.path().to_owned())
                            .collect(),
                        before: ConversationFileLinkState::NotNamed,
                        after: ConversationFileLinkState::Named,
                        cause: ConversationFileLinkCause::CallerSubmitted,
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
            }
            // Where this attempt came from is recorded before it is
            // admitted, for the same reason as a naming above, and only for
            // a submission the agent has not already seen: a retry the agent
            // settles from what it saved was recorded when it was first sent.
            // Read as `read_turn` will read the saved turn, so the record and
            // a later read cannot disagree. A reading that fails is recorded
            // as unread rather than refusing the message: the facts it would
            // have been read from are recorded beside it, and an unread
            // record is kept apart from a read one, so a retry that reads
            // where an earlier attempt could not is no contradiction.
            let origin = if known {
                None
            } else {
                let origin = match service
                    .submission_origin(
                        &id,
                        &execution_id,
                        &writer.sender(),
                        &caller.surface_id,
                        initiation.initiator(),
                    )
                    .await
                {
                    Ok(origin) => Some(origin),
                    Err(error) if expected_ask_id.is_some() => return Err(error.into()),
                    Err(error) => {
                        tracing::warn!(%id, ?error, "who sent the message could not be read");
                        None
                    }
                };
                service
                    .inner
                    .turn_origin_audit
                    .record(ConversationTurnOriginAuditRecord {
                        conversation_id: id.clone(),
                        organization_id: caller.organization_id.clone(),
                        execution_id: execution_id.clone(),
                        request_id: caller.action_id.clone(),
                        origin: origin.clone(),
                        sent_from: sent_from.clone(),
                        initiator_principal_id: caller.principal_id.clone(),
                        initiator_surface_id: caller.surface_id.clone(),
                        observed_at_ms: service.inner.clock.unix_milliseconds(),
                    })
                    .await
                    .map_err(|_| ConversationError::Audit)?;
                Some(origin)
            };
            // The turn's span starts once its origin is on record, and ends
            // as refused unless the agent takes the turn (`Unadmitted`).
            let mut unadmitted = origin.as_ref().map(|origin| {
                let telemetry = service.telemetry();
                let conversation = id.to_string();
                telemetry.emit_with(|| {
                    super::turn_telemetry::turn_submitted(
                        &conversation,
                        &execution_id,
                        origin.as_ref(),
                        sent_from.as_ref(),
                        service.inner.clock.unix_milliseconds(),
                    )
                });
                Unadmitted::opened(
                    telemetry,
                    conversation,
                    execution_id.clone(),
                    service.inner.clock.clone(),
                    hand_off.clone(),
                )
            });
            let steady = match service.team_profiles() {
                Some(_) if !known => Some(service.inner.owner_moves.steady().await),
                _ => None,
            };
            let team_turn = match &steady {
                Some(_) => {
                    let record = load_conversation(service.inner.metadata.as_ref(), &id)
                        .await?
                        .ok_or(ConversationError::NotFound)?;
                    service
                        .access()
                        .admit(&record, &caller)
                        .map_err(ConversationError::from)?;
                    match service.profile_governs(&record) {
                        true => match service.turn_profile(&record).await {
                            Ok(turn) => turn,
                            Err(_) if service.has_submission(&id, &execution).await? => None,
                            Err(refused) => return Err(refused.into()),
                        },
                        false => None,
                    }
                }
                None => team_turn,
            };
            let team_turn = match (
                _selection.as_ref().and_then(|permit| permit.profile.get()),
                team_turn,
            ) {
                (Some(selected), Some(current))
                    if selected.owner == current.owner
                        && selected.root == current.root
                        && selected.profile.id == current.profile.id =>
                {
                    Some(selected.clone())
                }
                (Some(_), _) => return Err(ConversationError::ProfileNotUsable.into()),
                (None, current) => current,
            };
            let host_facts = match (&team_turn, known) {
                (_, true) => saved_facts.flatten(),
                (None, false) => None,
                (Some(turn), false) => {
                    let initiator = match initiation.initiator() {
                        Initiator::Shared(person) => PrincipalId::new(person.person())
                            .map_err(|_| ConversationError::InvalidInput)?,
                        _ => caller.principal_id.clone(),
                    };
                    Some(
                        service
                            .team_turn_facts(
                                turn,
                                &id,
                                &caller.organization_id,
                                &initiator,
                                origin.as_ref().and_then(Option::as_ref),
                            )
                            .await?,
                    )
                }
            };
            // A saved request owns its admission budget after model changes.
            // The incoming message is replaced below so SDK recovery still
            // checks content, actor, initiation and operation conflicts.
            let request = if let Some(original) = original {
                original
            } else {
                // ACP owns hidden context/tokenization. Fresh submissions
                // conservatively reserve the verified effective context budget.
                let capabilities = live.agent.capabilities();
                let limits = capabilities.limits();
                let reserved = service.reserved_for_submission(&id, &live).await?;
                if reserved > limits.max_output() || reserved >= limits.max_context_window() {
                    return Err(ConversationError::InvalidInput.into());
                }
                ExecutionRequest {
                    execution_id: execution.clone(),
                    user_message: message.clone(),
                    estimated_input_tokens: u64::from(limits.max_context_window() - reserved),
                    reserved_output_tokens: reserved,
                }
            };
            let fresh_grant = if fresh {
                match initiation.initiator() {
                    Initiator::Grant(grant) => {
                        Some((grant.grant().to_owned(), grant.policy_revision()))
                    }
                    Initiator::Owner | Initiator::Shared(_) | Initiator::Agent(_) => None,
                }
            } else {
                None
            };
            let notes = if offers_notes(known, writer.is_person(), &mode) {
                Some(service.note_candidates(&id, &live).await)
            } else {
                None
            };
            let mut revision_hold = None;
            let mut saved_grant = None;
            if let Some((receiver, revision)) = fresh_grant {
                let grants = Arc::clone(
                    &service
                        .inner
                        .drive
                        .get()
                        .ok_or(ConversationError::DrivePolicyUnenforceable)?
                        .grants,
                );
                revision_hold = Some(grants.hold_revision(&id, &receiver, revision).await?);
                saved_grant = Some((grants, receiver, revision));
            }
            // Just before the enqueue, still under the submission lock, which
            // every submission to this conversation takes: an app's message is
            // for the opening it was admitted in, its mount not released
            // (`m10_a_release_before_the_submission_lock_refuses_the_message`).
            writer.still_admitted(&live)?;
            // Idle: nothing runs and nothing waits, so a message admitted now
            // starts at once, with nothing ahead of it to reorder or remove.
            // Only such a message carries what apps hold
            // (`c10_a_message_queued_behind_a_turn_carries_no_context_and_leaves_it_held`),
            // and an app's own message is only ever admitted so
            // (`m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs`).
            // A retry is the agent's to settle, whatever runs now.
            let idle = !known && live.agent.idle_for_approval_change().await;
            if writer.is_app() && !known && !idle {
                return Err(ConversationError::TurnRunning.into());
            }
            let spoken = sent_from.as_ref().is_some_and(|from| from.spoken);
            let settler = (writer.is_person() && !follows_up)
                .then(|| {
                    settle::settlement_of(
                        origin.as_ref().and_then(|o| o.as_ref()),
                        expected_ask_id.as_deref(),
                        spoken,
                        returns_ask,
                    )
                })
                .flatten();
            let settling = match settler {
                Some(settler) => match service
                    .settle_waiting_ask(
                        &id,
                        settle::SettleAttempt {
                            settlement: settler,
                            caller: &caller,
                            initiator: initiation.initiator(),
                            expected: expected_ask_id.as_deref(),
                            text: &settle_text,
                            voice_grant_id: voice_grant_id.as_deref(),
                        },
                    )
                    .await
                {
                    Ok(settling) => settling,
                    Err(error) => return Err(error.into()),
                },
                None => None,
            };
            if expected_ask_id.is_some() && settling.is_none() {
                return Err(ConversationError::AskChanged.into());
            }
            let (answered, mut answer_writes) = settling
                .map(|settling| {
                    let (ask, settler, writes) = settling.into_parts();
                    ((ask, settler), writes)
                })
                .unzip();
            if let Some((ask, settler)) = answered.as_ref() {
                service
                    .inner
                    .summaries
                    .bind_answer(
                        &id,
                        ask,
                        AnswerAttempt {
                            execution: execution.clone(),
                            actor: actor.clone(),
                            settlement: *settler,
                        },
                    )
                    .await?;
            }
            // Past every refusal that takes nothing (M10's recheck above, and
            // `turn_running`): a message admitted while idle takes what is
            // held, and from here they are its own. A release or an end finds
            // them gone, and a mount's newer update is held anew
            // (`c9_a_message_takes_the_contexts_and_a_release_meanwhile_drops_none`).
            // What it took is this task's own: should the task end, however,
            // before the agent was asked, each is reported dropped unsent as
            // it goes (row C11).
            // An earlier offer of this message to this same agent, refused
            // to be offered again, took them already: they are offered again
            // as they were. One taken from an agent since replaced, or not
            // carried now, is reported dropped unsent as it goes.
            let mut taken = None;
            let offered_before = carried
                .lock()
                .expect("carried contexts")
                .take()
                .filter(|(from, _)| std::sync::Weak::ptr_eq(from, &Arc::downgrade(&live)))
                .map(|(_, took)| took);
            let contexts = match known {
                true => request.user_message.app_model_context().to_vec(),
                false if idle && !writer.is_internal() => {
                    let took = offered_before.unwrap_or_else(|| live.app_reviews.take_held());
                    let contexts = took.contexts();
                    taken = Some(took);
                    contexts
                }
                false => Vec::new(),
            };
            let project_rules = match known {
                true => request.user_message.project_rules().to_vec(),
                false => service.confirmed_project_rule_contexts(&id).await?,
            };
            let message = message
                .sent_by(writer.sender())
                .with_app_model_context(contexts)
                .map_err(|_| ConversationError::InvalidInput)?
                .with_project_rules(project_rules)
                .map_err(|_| ConversationError::InvalidInput)?;
            if let Some(rules) = service.inner.permission_rules.get() {
                rules.arm(
                    &id.to_string(),
                    &execution,
                    writer.offers_remember() && matches!(initiation.initiator(), Initiator::Owner),
                );
            }
            let request = ExecutionRequest {
                user_message: message.clone(),
                ..request
            };
            // Marked before the agent is asked, so a restart from here on
            // finds this conversation and resumes the turn (`resumption`).
            service.mark_unfinished(&id).await?;
            // Asked from here: whatever becomes of this task, what it took
            // follows the message, and only the agent's own refusal hands
            // it back (C11b).
            if let Some(took) = taken.as_mut() {
                took.asking();
            }
            asking.store(true, Ordering::SeqCst);
            // Saved as started by whom it was admitted for: the owner, or
            // the Drive grant as it stood at admission, its tools checked
            // (rows J15 and J27).
            let shared_turn = matches!(initiation.initiator(), Initiator::Shared(_));
            let settler_principal =
                settler_principal_for(message.sender(), &actor, initiation.initiator())
                    .map(str::to_owned);
            let mut submitter = Submitter::new(actor, initiation).with_host_facts(host_facts);
            if let Some(notice) = on_admission {
                submitter = submitter.when_admitted(notice);
            }
            if let Some(mode) = required_mode {
                submitter = submitter.with_approval_mode(mode);
            }
            if matches!(mode, SubmissionMode::Steer)
                && live.agent.operation_capabilities().native_steering()
            {
                if let (Some(hold), Some((grants, receiver, revision))) =
                    (revision_hold.take(), saved_grant)
                {
                    submitter = submitter.with_after_save(Arc::new(ConfirmSavedGrant {
                        hold: std::sync::Mutex::new(Some(hold)),
                        grants,
                        id: id.clone(),
                        receiver,
                        revision,
                    }));
                } else if let Some(writes) = answer_writes.take() {
                    submitter = submitter.with_after_save(Arc::new(ReleaseAnswer(
                        std::sync::Mutex::new(Some(writes)),
                    )));
                }
            }
            let delivery = match (mode, notes) {
                (SubmissionMode::Queue, Some(candidates)) => live
                    .agent
                    .enqueue_with_notes(request, submitter, candidates)
                    .await
                    .map(SubmissionDelivery::Queued),
                (SubmissionMode::Queue, None) => live
                    .agent
                    .enqueue(request, submitter)
                    .await
                    .map(SubmissionDelivery::Queued),
                (SubmissionMode::Steer, _)
                    if !live.agent.operation_capabilities().native_steering() =>
                {
                    live.agent
                        .enqueue_steering(request, submitter)
                        .await
                        .map(SubmissionDelivery::Queued)
                }
                (SubmissionMode::Steer, _) => {
                    live.agent
                        .steer(request, submitter)
                        .await
                        .map(|delivery| match delivery {
                            SteeringDelivery::Queued(receipt) => {
                                SubmissionDelivery::Queued(receipt)
                            }
                            SteeringDelivery::Injected { evidence, .. } => {
                                SubmissionDelivery::Injected { evidence }
                            }
                        })
                }
            };
            // Enqueue kept the permit through the save and through starting
            // the runner, and drops it here, before the turn is watched. A
            // native steer released its second permit when the provider
            // operation started, before the response wait. A revoke of this
            // grant applies from here, not across the turn itself.
            drop(revision_hold);
            drop(steady);
            // Saved: a share that moved between admission and the save is
            // asked again now, and the turn stopped if nothing lets it run.
            if shared_turn {
                service.shared_turns_changed();
            }
            // Refused: what it took went nowhere, and each is reported
            // dropped unsent (`c11_a_refused_submission_drops_what_it_took_on_record`).
            // Admitted, and saved before the agent answered: what it carried
            // went with it, and should the turn then fail, it is lost (C13).
            // A steer refused or left unchecked after that save is the same:
            // the contexts stay with the saved turn
            // (`c13_a_saved_steer_refused_after_save_does_not_drop_the_contexts_it_carried`,
            // `c13_a_saved_steer_unavailable_after_save_does_not_drop_the_contexts_it_carried`).
            // Unresolved: it follows the message, whose record covers it.
            let delivery = delivery.map_err(|error| match error {
                AgentError::RefusedAfterSave => ConversationError::RevokedAfterSave,
                AgentError::AfterSaveUnavailable => ConversationError::UnavailableAfterSave,
                AgentError::ApprovalModeChanged => ConversationError::ApprovalModeNotApplied,
                other => ConversationError::Agent(other),
            });
            // Refused for now, to be offered again: what it took goes with
            // the next offer (`a_message_offered_again_carries_the_contexts_it_took`).
            let again = matches!(
                delivery,
                Err(ConversationError::ApprovalModeNotApplied
                    | ConversationError::Agent(AgentError::Closed))
            ) && !writer.opens_nothing()
                && !owner.stopping.load(Ordering::SeqCst);
            if let Some(unadmitted) = unadmitted.take() {
                unadmitted.answered(delivery.as_ref().map(|_| ()), again);
            }
            if let (Err(error), Some(mut took)) = (&delivery, taken) {
                if Reach::of_asked(error) == Reach::NotTaken {
                    took.handed_back();
                    if again {
                        *carried.lock().expect("carried contexts") =
                            Some((Arc::downgrade(&live), took));
                    }
                }
            }
            let delivery = match delivery {
                Err(error) if again => return Err(Halt::Again(error)),
                delivery => delivery?,
            };
            // The agent has the message now, so the list says so — before the
            // turn's watcher can record its reply, which must land after it. A
            // retry of a message the agent already had says nothing new.
            // The same write takes down the question the message answered:
            // the list never shows the message and the question still up.
            if !known && !writer.is_internal() {
                service
                    .summarize_message(
                        &id,
                        &message,
                        answered
                            .as_ref()
                            .map(|(ask, settler)| (ask.as_str(), *settler)),
                        settler_principal.as_deref(),
                        answer_writes,
                    )
                    .await;
            }
            match delivery {
                SubmissionDelivery::Queued(receipt) => {
                    let evidence_error = match receipt.evidence() {
                        AdmissionEvidence::Acknowledged => None,
                        AdmissionEvidence::Failed(failure) => {
                            Some(admission_evidence_error(failure))
                        }
                    };
                    let settled = service.watch_receipt(&id, live, receipt, !known).await;
                    if let Some(error) = evidence_error {
                        return Err(error.into());
                    }
                    Ok(SubmissionReceipt {
                        execution_id,
                        disposition: if settled {
                            ConversationDisposition::Settled
                        } else {
                            ConversationDisposition::Queued
                        },
                    })
                }
                SubmissionDelivery::Injected { evidence, .. } => {
                    if let SteeringEvidence::Failed(failure) = &evidence {
                        return Err(admission_evidence_error(failure).into());
                    }
                    Ok(SubmissionReceipt {
                        execution_id,
                        disposition: ConversationDisposition::Injected,
                    })
                }
            }
        };
        let outcome = async move {
            let submitted: Result<SubmissionReceipt, Halt> = submission.await;
            // An app's message refused before the agent was asked, while its
            // own apps say its opening had ended or its mount been released:
            // the stop or the release came first, whatever the refusal says
            // (row M10). Read here, on its own task, as it is refused — not
            // once its caller has the answer, when a release that came after
            // a refusal for its own reason would take that reason's place
            // (`m10_a_release_after_a_turn_running_refusal_keeps_turn_running`).
            match submitted {
                Err(Halt::Failed(_) | Halt::Again(_))
                    if !asked_when_refused.load(Ordering::SeqCst)
                        && refused_for.opening_ended() =>
                {
                    Err(ConversationError::McpApp(McpAppError::Cancelled).into())
                }
                submitted => submitted,
            }
        };
        (asked, outcome)
    }
    /// `new_submission` is false for a retry of a submission the agent already
    /// had. One found already settled then says nothing new, so neither its
    /// reply nor its sign-in outcome is reported as if it had just happened.
    async fn watch_receipt(
        &self,
        conversation: &ConversationId,
        live: Arc<LiveConversation>,
        receipt: QueueAdmission,
        new_submission: bool,
    ) -> bool {
        let id = receipt.id().as_str().to_owned();
        let mut completion = Box::pin(receipt.wait());
        // Inspect the actual SDK receipt, not a second admission ledger. A retry
        // can already be settled; dropping this wait never cancels SDK work.
        if let Some(_result) = completion.as_mut().now_or_never() {
            self.turns_ended(conversation);
            let snapshot = live.agent.session_manager().snapshot().await;
            if new_submission {
                self.report_sign_in(live.opened_agent, snapshot.as_ref(), &id);
            }
            let reply = completed_reply(snapshot.as_ref(), &id).filter(|_| new_submission);
            // Decided once whoever submitted it lets the conversation go.
            let service = self.clone();
            let settled_in = conversation.clone();
            let settled = live.clone();
            tokio::spawn(async move { service.after_settle(&settled_in, settled).await });
            // Let go of the agent before waiting for the summary lock: a
            // summary is not a reason to keep a stopped agent's history
            // leased (`a_reply_waiting_to_be_summarized_does_not_keep_a_deleted_history_leased`).
            drop(live);
            if let Some(reply) = reply {
                self.summarize_reply(conversation, &reply).await;
            }
            self.surface_after_screen_turn(conversation, &id).await;
            return true;
        }
        if !live.watched.lock().await.insert(id.clone()) {
            return false;
        }
        let service = self.clone();
        let conversation = conversation.clone();
        tokio::spawn(async move {
            let _result = completion.await;
            // The SDK receipt follows final settlement, unlike invocation hooks.
            // Wake reports before summaries or resumption can wait on other work.
            service.turns_ended(&conversation);
            let snapshot = live.agent.session_manager().snapshot().await;
            service.report_sign_in(live.opened_agent, snapshot.as_ref(), &id);
            let reply = completed_reply(snapshot.as_ref(), &id);
            live.watched.lock().await.remove(&id);
            // As above: the agent is let go of before the summary lock is
            // waited for, so a watcher cannot hold a stopped agent's history
            // leased past a delete's wait for it.
            service.after_settle(&conversation, live).await;
            if let Some(reply) = reply {
                service.summarize_reply(&conversation, &reply).await;
            }
            service.surface_after_screen_turn(&conversation, &id).await;
        });
        false
    }
    /// Every conversation this caller owns and has not deleted, most recently
    /// updated first, at most [`MAX_LISTED_CONVERSATIONS`] of them: those not
    /// archived, or, when `archived`, only those that are.
    ///
    /// Read from [`ConversationListing`], which reads only this caller's
    /// conversations and at most one more than the bound, and from what is
    /// live on this gateway for those it returns. Nothing is resolved: no
    /// provider is opened and no session storage is opened to draw a list
    /// (`listing_shows_only_the_callers_conversations_and_opens_nothing`).
    /// What a list costs is the caller's own conversations, never the
    /// gateway's (`a_list_reads_only_the_callers_conversations_however_many_others_there_are`).
    ///
    /// A conversation with no summary is left out: nothing was ever said in
    /// it — one opened only to hold an upload, say — and a list of what was
    /// said has nothing to show for it
    /// (`a_conversation_nothing_was_said_in_is_not_listed`). Only something
    /// said makes a summary — archiving makes none
    /// (`archiving_a_conversation_nothing_was_said_in_changes_nothing`) — so
    /// "has a summary" and "something was said" are the one rule. That includes
    /// conversations from before summaries were kept, which are not given a
    /// summary after the fact. A conversation naming an agent this build
    /// cannot open is listed like any other: it is its owner's to see and to
    /// delete. The bound is applied after ownership and the archive filter
    /// (`the_archive_filter_applies_before_the_bound`), and the list says
    /// whether it is whole ([`ConversationList::complete`]): a list exactly at
    /// the bound with nothing behind it is complete
    /// (`a_list_says_whether_the_bound_left_any_out`), and one that met a
    /// record or summary of this caller's it could not read is not — only
    /// this caller's, since nobody else's is read
    /// (`an_unreadable_row_makes_its_owners_list_incomplete_and_nobody_elses`).
    pub async fn list(
        &self,
        caller: ConversationCaller,
        archived: bool,
    ) -> Result<ConversationList, ConversationError> {
        let owner = caller.principal_id.clone();
        self.list_for(caller, archived, &Reader::Owner, &owner, None)
            .await
            .map(|(list, _)| list)
    }

    /// Read the bounded list for this reader without opening an agent. A paired
    /// result carries the catalogue head acquired with its rows; cancellation
    /// releases the service admission and does not retain live agent handles.
    pub async fn list_for(
        &self,
        caller: ConversationCaller,
        archived: bool,
        reader: &Reader,
        owner: &PrincipalId,
        paired_policy: Option<&dyn ConversationAccessPolicyEvaluator>,
    ) -> Result<(ConversationList, Option<CatalogueHead>), ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        // An owner's own surface also lists what each group they are in
        // owns; a paired reader lists only its binding owner's.
        let own = Owner::person(caller.organization_id.clone(), owner.clone());
        let owners = match reader {
            Reader::Owner => self.reached_owners(&caller, own)?,
            _ => vec![own],
        };
        // One past the bound, so the list can say whether it left any out.
        let mut listed = super::ports::ListedConversations::default();
        for owner in &owners {
            let part = self
                .inner
                .listing
                .list(owner, archived, MAX_LISTED_CONVERSATIONS + 1, reader)
                .await?;
            listed.head = listed.head.or(part.head);
            listed.unreadable += part.unreadable;
            listed.conversations.extend(part.conversations);
        }
        let made_for_it = match reader {
            Reader::Owner => self.listed_in_app_projects(&caller, archived).await?,
            _ => Vec::new(),
        };
        let merged = owners.len() > 1 || !made_for_it.is_empty();
        let known: HashSet<ConversationId> =
            listed_ids(&listed.conversations).into_iter().collect();
        listed.conversations.extend(
            made_for_it
                .into_iter()
                .filter(|row| !known.contains(row.conversation.id())),
        );
        // One catalogue is already in the listing's order; several are
        // merged into it: latest first, then by id.
        if merged {
            listed.conversations.sort_by(|left, right| {
                right
                    .summary
                    .updated_at_ms()
                    .cmp(&left.summary.updated_at_ms())
                    .then_with(|| {
                        left.conversation
                            .id()
                            .to_string()
                            .cmp(&right.conversation.id().to_string())
                    })
            });
        }
        listed.conversations.truncate(MAX_LISTED_CONVERSATIONS + 1);
        let complete =
            listed.unreadable == 0 && listed.conversations.len() <= MAX_LISTED_CONVERSATIONS;
        let head = if matches!(reader, Reader::PairedDevice { .. }) {
            Some(listed.head.ok_or(ConversationError::Metadata)?)
        } else {
            None
        };
        // Found by the listing, decided by the access policy: a row it
        // returns that is not this caller's, or is deleted, is not shown
        // whatever listing is wired here
        // (`a_list_shows_only_what_the_domain_lets_the_caller_see`).
        let owned: Vec<ListedConversation> = self
            .admitted_for(listed.conversations, &caller, reader, owner, paired_policy)?
            .into_iter()
            .take(MAX_LISTED_CONVERSATIONS)
            .collect();
        let running = self.running_ids(&owned).await;
        let channels = self.listed_channels(listed_ids(&owned)).await?;
        Ok((
            ConversationList {
                conversations: list_entries(
                    &owned,
                    &running,
                    &channels,
                    reader,
                    &self.asks_for_list(&caller),
                ),
                complete,
            },
            head,
        ))
    }
    /// One page of every summary this caller owns under `archived`, in
    /// creation order, from [`ConversationListing::observe`].
    ///
    /// The newest-first list stays bounded by [`MAX_LISTED_CONVERSATIONS`].
    /// This walks the catalogue page instead, and still opens no provider
    /// (`observing_every_stored_summary_opens_nothing`). A page that is not
    /// [`ConversationObservation::complete`] is not the whole catalogue. The
    /// running flag is the same question [`Self::list`] asks, and only for
    /// the rows this page returns.
    pub async fn observe(
        &self,
        caller: ConversationCaller,
        archived: bool,
        cursor: Option<ConversationObservationCursor>,
    ) -> Result<ConversationObservation, ConversationError> {
        let owner = caller.principal_id.clone();
        self.observe_for(
            caller,
            archived,
            ObservationPage {
                cursor,
                max_entries: nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES,
            },
            &Reader::Owner,
            &owner,
            None,
        )
        .await
    }

    /// Continue the current observation cursor in this reader's grant scope.
    /// Uses the existing incarnation/boundary/creation cursor and opens no agent.
    pub async fn observe_for(
        &self,
        caller: ConversationCaller,
        archived: bool,
        page: ObservationPage,
        reader: &Reader,
        owner: &PrincipalId,
        paired_policy: Option<&dyn ConversationAccessPolicyEvaluator>,
    ) -> Result<ConversationObservation, ConversationError> {
        let ObservationPage {
            cursor,
            max_entries,
        } = page;
        let _admission = self.admit().await?;
        caller.actor()?;
        let own = Owner::person(caller.organization_id.clone(), owner.clone());
        let mut owners = match reader {
            Reader::Owner => self.reached_owners(&caller, own.clone())?,
            _ => vec![own.clone()],
        };
        owners.sort_by(|left, right| left.subject().cmp(right.subject()));
        owners.dedup();
        let (at, position) = match cursor {
            None => (0, None),
            Some(cursor) => {
                let named = cursor
                    .owner
                    .clone()
                    .unwrap_or_else(|| own.subject().clone());
                match owners.iter().position(|each| each.subject() == &named) {
                    Some(at) if cursor.boundary == 0 => (at, None),
                    Some(at) => (
                        at,
                        Some(ObservationCursor {
                            incarnation: cursor.incarnation,
                            boundary: cursor.boundary,
                            creation: cursor.creation,
                            id: ConversationId::new(&cursor.id)
                                .map_err(|_| ConversationError::InvalidInput)?,
                        }),
                    ),
                    None => (
                        owners
                            .iter()
                            .position(|each| each.subject() > &named)
                            .unwrap_or(owners.len()),
                        None,
                    ),
                }
            }
        };
        let Some(walked) = owners.get(at) else {
            return Ok(ConversationObservation {
                conversations: Vec::new(),
                complete: true,
                cursor: None,
            });
        };
        let observed = self
            .inner
            .listing
            .observe(walked, archived, position, max_entries, reader)
            .await?;
        let named = (walked != &own).then(|| walked.subject().clone());
        let ObservedConversations {
            conversations,
            complete,
            cursor,
        } = observed;
        let next = owners.get(at + 1).filter(|_| complete);
        let cursor = match (cursor, next) {
            (Some(cursor), _) => Some(ConversationObservationCursor {
                incarnation: cursor.incarnation,
                boundary: cursor.boundary,
                creation: cursor.creation,
                id: cursor.id.to_string(),
                owner: named,
            }),
            (None, Some(next)) => Some(ConversationObservationCursor {
                incarnation: "start".to_owned(),
                boundary: 0,
                creation: 0,
                id: "00000000-0000-0000-0000-000000000000".to_owned(),
                owner: Some(next.subject().clone()),
            }),
            (None, None) => None,
        };
        let complete = complete && next.is_none();
        let owned: Vec<ListedConversation> =
            self.admitted_for(conversations, &caller, reader, owner, paired_policy)?;
        let running = self.running_ids(&owned).await;
        let channels = self.listed_channels(listed_ids(&owned)).await?;
        Ok(ConversationObservation {
            conversations: list_entries(
                &owned,
                &running,
                &channels,
                reader,
                &self.asks_for_list(&caller),
            ),
            complete,
            cursor,
        })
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
    /// Which of `owned` are open here with a turn under way.
    ///
    /// Only a conversation that finished opening has anything to say about
    /// running; one still opening, or whose opening failed, is not waited on.
    /// Asked only after the rows are in hand, and let go of before the answer
    /// is: a list waiting on storage holds nothing live, so it never keeps a
    /// stopped agent, or its history's lease
    /// (`a_list_waiting_on_its_listing_does_not_keep_a_deleted_history_leased`).
    async fn running_ids(&self, owned: &[ListedConversation]) -> HashMap<ConversationId, LiveTurn> {
        let live: HashMap<ConversationId, Arc<LiveConversation>> = {
            let owners = self.inner.conversations.lock().await;
            owned
                .iter()
                .filter_map(|listed| {
                    let id = listed.conversation.id();
                    let slot = owners.get(id)?;
                    let live = slot.value.get()?.as_ref().ok()?;
                    Some((id.clone(), live.clone()))
                })
                .collect()
        };
        let mut turns = HashMap::new();
        for (id, live) in live {
            let pending = live.agent.pending_questions().unwrap_or_default();
            let turn = live
                .agent
                .session_manager()
                .read_snapshot(|snapshot| LiveTurn {
                    questions: question_entries(&pending, Some(snapshot), &|_| true),
                    ..live_turn(snapshot)
                })
                .await;
            if let Some(turn) = turn {
                turns.insert(id, turn);
            }
        }
        turns
    }
    /// Record in the conversation's summary that `message` was accepted.
    async fn summarize_message(
        &self,
        id: &ConversationId,
        message: &UserMessage,
        answered: Option<(&str, Settlement)>,
        settled_by_principal: Option<&str>,
        writes: Option<OwnedMutexGuard<()>>,
    ) {
        let at_ms = self.inner.clock.unix_milliseconds();
        let first_file = message
            .files()
            .first()
            .map(LinkedFile::name)
            .or_else(|| message.uploads().first().map(|file| file.name()));
        self.change_summary_with_settler(id, writes, settled_by_principal, |previous| {
            Some(
                ConversationSummary::after_message(previous, message.text_str(), first_file, at_ms)
                    .answering(
                        answered.map(|(ask, _)| ask),
                        message.text_str(),
                        answered
                            .map_or(Settlement::decided(DecisionActor::Chat), |(_, settler)| {
                                settler
                            }),
                        at_ms,
                    ),
            )
        })
        .await;
    }
    /// Record in the conversation's summary that the agent replied `reply`.
    async fn summarize_reply(&self, id: &ConversationId, reply: &str) {
        let at_ms = self.inner.clock.unix_milliseconds();
        self.change_summary(id, None, |previous| {
            ConversationSummary::after_reply(previous, reply, at_ms)
        })
        .await;
    }
    async fn summarize_saved(&self, id: &ConversationId, name: &str) {
        let at_ms = self.inner.clock.unix_milliseconds();
        self.change_summary(id, None, |previous| {
            previous
                .is_none()
                .then(|| ConversationSummary::after_message(None, "", Some(name), at_ms))
        })
        .await;
    }
    /// Replace a conversation's summary with what `change` makes of it.
    ///
    /// A summary is what a list shows, not what the conversation is, so
    /// failing to read or write one is logged and the command goes on: the
    /// list may be stale, the conversation is not
    /// (`a_summary_that_cannot_be_written_does_not_fail_the_message`). One that
    /// cannot be read is left alone rather than overwritten with a summary that
    /// would lose its title.
    ///
    /// A deleted conversation's summary is never written. The question is
    /// asked under the summary lock a delete erases it under, so a reply
    /// settling after the delete cannot put the summary back
    /// (`a_late_reply_cannot_write_back_a_deleted_summary`).
    async fn change_summary(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) {
        self.change_summary_with_settler(id, writes, None, change)
            .await;
    }

    async fn change_summary_with_settler(
        &self,
        id: &ConversationId,
        writes: Option<OwnedMutexGuard<()>>,
        settled_by_principal: Option<&str>,
        change: impl FnOnce(Option<&ConversationSummary>) -> Option<ConversationSummary>,
    ) {
        let _writes = match writes {
            Some(writes) => writes,
            None => self.inner.records.summary_writes().lock(id).await,
        };
        match load_conversation(self.inner.metadata.as_ref(), id).await {
            Ok(Some(record)) if record.deletion().is_none() => {}
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "conversation record could not be read; its summary was left as it was"
                );
                return;
            }
        }
        let previous = match self.inner.summaries.load(id).await {
            Ok(previous) => previous,
            Err(error) => {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "conversation summary could not be read; left as it was"
                );
                return;
            }
        };
        let Some(next) = change(previous.as_ref()) else {
            return;
        };
        if let Err(error) = self.record_summary(id, next, settled_by_principal).await {
            tracing::warn!(
                conversation_id = %id,
                %error,
                "conversation summary could not be written; the list shows the last one"
            );
        }
    }

    pub(super) async fn project_id_of(
        &self,
        id: &ConversationId,
    ) -> Result<String, ConversationError> {
        if let Some(channel) = self.channel_id_of(id).await? {
            return Ok(channel.as_str().to_owned());
        }
        Ok(self
            .inner
            .summaries
            .helper_project_for_conversation(id)
            .await?
            .map_or_else(
                || crate::domain::ChannelId::DEFAULT.to_owned(),
                |binding| binding.project_id,
            ))
    }

    async fn record_summary(
        &self,
        id: &ConversationId,
        next: ConversationSummary,
        settled_by_principal: Option<&str>,
    ) -> Result<(), ConversationError> {
        let settled = next.settled().cloned();
        let project_id = self.project_id_of(id).await?;
        self.inner
            .summaries
            .record(id, next, &project_id, settled_by_principal)
            .await?;
        if let Some(settled) = settled {
            self.inner
                .decision_traces
                .settled(&self.telemetry(), id, &settled);
            self.on_rule_question_settled(id, &project_id, &settled, settled_by_principal)
                .await;
            self.after_ask_settled(id, &settled);
        }
        // A view shows the summary's title.
        self.inner.live_changes.publish(id);
        Ok(())
    }
    /// Reorder the complete pending queue without changing message identities or priority.
    /// Dispatch/removal races return QueueChanged; failed writes may have applied the move.
    pub async fn reorder(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        executions: Vec<String>,
    ) -> Result<ConversationReorderOutcome, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            if executions.len() > 64 {
                return Err(ConversationError::InvalidInput);
            }
            let order = executions
                .into_iter()
                .map(|value| ExecutionId::new(value).map_err(|_| ConversationError::InvalidInput))
                .collect::<Result<Vec<_>, _>>()?;
            let actor = caller.actor()?;
            let live = service.resolve(&id, &caller).await?;
            let result = live.agent.reorder_queued(order, actor).await?;
            Ok(match result {
                QueueReorder::Applied => ConversationReorderOutcome::Applied,
                QueueReorder::Unchanged => ConversationReorderOutcome::Unchanged,
                QueueReorder::QueueChanged => ConversationReorderOutcome::QueueChanged,
                QueueReorder::PriorityConflict => ConversationReorderOutcome::PriorityConflict,
            })
        })
        .await
    }
    pub async fn remove(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let actor = caller.actor()?;
            let execution =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let live = service.resolve(&id, &caller).await?;
            let result = live.agent.remove_queued(execution, actor).await?;
            if result == QueueRemoval::Removed {
                service.turns_ended(&id);
            }
            Ok(result == QueueRemoval::Removed)
        })
        .await
    }
    /// Answer one question the agent asked, or decline it.
    ///
    /// `choices` of `None` declines: the agent is told, and carries on. Nothing
    /// is authorised here — a question is not a review — so there is no
    /// selection state to report back, only whether the answer was written.
    pub async fn answer_question(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        question: String,
        key: String,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.answer_question_as(id, caller, actor, execution, question, key, choices)
            .await
    }

    /// [`Self::answer_question`] opening the conversation as `access` and
    /// recording `actor`. A granted peer is not the owner. The answer is the
    /// peer's.
    #[allow(clippy::too_many_arguments)]
    pub async fn answer_question_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        question: String,
        key: String,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        supervised(async move {
            let _admission = service.admit().await?;
            // Kept, not merely checked: who answered is the one fact an audit of
            // an explicit answer exists to record.
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let question_id =
                QuestionId::new(&question).map_err(|_| ConversationError::InvalidInput)?;
            let choices = choices
                .map(|choices| {
                    choices
                        .into_iter()
                        .map(|choice| {
                            QuestionChoice::new(choice.key, choice.values, choice.own_words)
                                .map_err(|_| ConversationError::InvalidInput)
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            let asked = service
                .live_asked_of(&id, &live, &execution_id, &caller)
                .await?
                .ok_or(ConversationError::NotFound)?;
            // Only the question the person was shown: one asked again under
            // the same identities has a key of its own, and the agent that
            // holds it refuses another as stale.
            answer_asked(
                &id,
                &live,
                &asked,
                QuestionAnswer {
                    key: Some(key),
                    actor,
                    execution_id,
                    id: question_id,
                    choices,
                },
            )
            .await
        })
        .await
    }
    // The review is named three ways, each checked: its execution, its id,
    // and the key it was shown under.
    #[allow(clippy::too_many_arguments)]
    pub async fn answer(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        permission: String,
        review: String,
        option: String,
        permission_caller: PermissionCaller,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.answer_as(
            id,
            caller,
            actor,
            execution,
            permission,
            review,
            option,
            permission_caller,
            Initiation::owner(),
        )
        .await
    }

    /// [`Self::answer`] opening the conversation as `access` and recording
    /// `actor`. A granted peer's approval stays that peer's decision.
    #[allow(clippy::too_many_arguments)]
    pub async fn answer_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        permission: String,
        review: String,
        option: String,
        permission_caller: PermissionCaller,
        initiation: Initiation,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        let answered_by = answerer_of(&actor, matches!(initiation.initiator(), Initiator::Owner))?;
        supervised(async move {
            let _admission = service.admit().await?;
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let permission_id =
                PermissionId::new(&permission).map_err(|_| ConversationError::InvalidInput)?;
            // Malformed input is refused before the conversation is opened
            // (`malformed_controls_do_not_open_a_dormant_owned_provider`).
            let option_id = PermissionOptionId::new(option.as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            if is_remember_option(option_id.as_str()) {
                if let Some(rules) = service.inner.permission_rules.get() {
                    rules.note_answerer(
                        &id.to_string(),
                        &execution_id,
                        actor.request_id(),
                        permission_caller,
                    );
                }
            }
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            if !service
                .review_is_for(&id, &live, &execution_id, &caller)
                .await?
            {
                return Err(ConversationError::NotFound);
            }
            // An app's review first: it is the gateway's own, not the agent's.
            match live
                .app_reviews
                .answer(&execution, &permission, &review, &option, answered_by)
            {
                ReviewAnswer::Ended => return Ok(()),
                ReviewAnswer::Stale => return Err(AgentError::StalePermission.into()),
                ReviewAnswer::NotAnAppReview => {}
            }
            // Only the review the person was shown: the agent refuses another
            // key as stale, and whatever waits under these identities waits on.
            let answer = live
                .agent
                .answer_permission(PermissionAnswer {
                    key: Some(review),
                    attribution: ApprovalAttribution::new(actor, ApprovalBasis::Explicit),
                    execution_id,
                    id: permission_id,
                    option_id,
                })
                .await;
            // Permission selection changes live authority without an execution
            // event. A consumed failure must wake readers just like success.
            service.inner.live_changes.publish(&id);
            answer.map(|_| ()).map_err(|failure| {
                let (error, selection) = failure.into_parts();
                ConversationError::PermissionAnswer { error, selection }
            })
        })
        .await
    }
    /// The waiting review a view lists under `review`, with all it shows,
    /// from its live owner: the app review store, or the agent's live
    /// invocation. `StalePermission` once nothing live holds it.
    pub async fn waiting_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        review: &str,
    ) -> Result<ConversationPermission, ConversationError> {
        let _admission = self.admit().await?;
        let stale = || ConversationError::from(AgentError::StalePermission);
        let Some(live) = self.live_now(&id, &caller).await? else {
            return Err(stale());
        };
        if let Some(shown) = live.app_reviews.review(review) {
            return Ok(shown);
        }
        live.agent
            .pending_reviews()
            .unwrap_or_default()
            .iter()
            .find(|pending| pending.content.key() == review)
            .and_then(agent_review)
            .ok_or_else(stale)
    }
    /// One range of what the waiting review a view lists under `review`
    /// shows: the UTF-8 JSON of its [`ConversationPermission`], from the
    /// review's live owner — the app review store, or the agent's live
    /// invocation — never from history, and the review's total length.
    ///
    /// # Errors
    /// `StalePermission` once nothing live holds a review under that key;
    /// `InvalidInput` for an offset past its end.
    pub async fn permission_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        review: String,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, u64), ConversationError> {
        let shown = self.waiting_review(id, caller, &review).await?;
        range_of(&shown, offset, max_bytes)
    }
    /// The waiting question a view lists under `question`, with all it
    /// asks, from the agent's live invocation. `StalePermission` once
    /// nothing live holds it.
    pub async fn waiting_question(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        question: &str,
    ) -> Result<ConversationQuestion, ConversationError> {
        let _admission = self.admit().await?;
        let stale = || ConversationError::from(AgentError::StalePermission);
        let Some(live) = self.live_now(&id, &caller).await? else {
            return Err(stale());
        };
        let pending = live
            .agent
            .pending_questions()
            .unwrap_or_default()
            .into_iter()
            .find(|pending| pending.key() == question)
            .ok_or_else(stale)?;
        if self
            .live_asked_of(&id, &live, &pending.execution_id, &caller)
            .await?
            .is_none()
        {
            return Err(stale());
        }
        Ok(agent_question(&pending))
    }
    /// One range of all the waiting question a view lists under `question`
    /// asks: the UTF-8 JSON of its [`ConversationQuestion`], from the
    /// agent's live invocation, never from history, and its total length.
    ///
    /// # Errors
    /// `StalePermission` once nothing live holds a question under that key;
    /// `InvalidInput` for an offset past its end.
    pub async fn question_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        question: String,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, u64), ConversationError> {
        let shown = self.waiting_question(id, caller, &question).await?;
        range_of(&shown, offset, max_bytes)
    }
    pub async fn cancel_permission(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        permission: String,
        review: String,
        reason: String,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.cancel_permission_as(id, caller, actor, execution, permission, review, reason)
            .await
    }

    /// [`Self::cancel_permission`] opening the conversation as `access` and
    /// recording `actor`. A granted peer's cancellation stays that peer's.
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_permission_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        permission: String,
        review: String,
        reason: String,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        let answered_by = answerer_of(&actor, false)?;
        supervised(async move {
            let _admission = service.admit().await?;
            if reason.len() > 1024 {
                return Err(ConversationError::InvalidInput);
            }
            let reason = CustomPermissionCancellationReason::new("gateway_request", reason)
                .map_err(|_| ConversationError::InvalidInput)?;
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let permission_id =
                PermissionId::new(&permission).map_err(|_| ConversationError::InvalidInput)?;
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            if !service
                .review_is_for(&id, &live, &execution_id, &caller)
                .await?
            {
                return Err(ConversationError::NotFound);
            }
            match live
                .app_reviews
                .cancel(&execution, &permission, &review, answered_by)
            {
                ReviewAnswer::Ended => return Ok(()),
                ReviewAnswer::Stale => return Err(AgentError::StalePermission.into()),
                ReviewAnswer::NotAnAppReview => {}
            }
            let _cancellation = live
                .agent
                .cancel_permission(PermissionCancellationRequest {
                    key: Some(review),
                    execution_id,
                    id: permission_id,
                    reason: PermissionCancellationReason::custom(reason),
                    actor,
                })
                .await?;
            Ok(())
        })
        .await
    }
    pub async fn close(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let closing = id.clone();
        let closed = supervised(async move {
            let _admission = service.admit().await?;
            let _mode = service.inner.records.mode_changes().lock(&id).await;
            let actor = caller.actor()?;
            // Whose conversation this is comes from the ownership record, before
            // anything else. Letting go of files must not depend on being able
            // to start a provider, so it cannot depend on `resolve` for this.
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let pending_mode = service.inner.metadata.pending_mode_change(&id).await?;
            // Its apps' end drops what they still hold, each drop reported
            // to the drop recorder there and then: the close answers its own
            // result, not their records (row C15b).
            let (closed, released) = if pending_mode.is_some() {
                let slot = service.inner.conversations.lock().await.get(&id).cloned();
                match slot {
                    Some(slot) => match service
                        .finish_pending_close(
                            &id,
                            slot.clone(),
                            &actor,
                            &initiator_of(&actor),
                            &caller,
                        )
                        .await
                    {
                        // Uploads were let go before the slot, inside the close.
                        PendingClose::Closed { uploads } => (Ok(()), uploads),
                        // The carry-on lets the uploads go, then the slot. This
                        // answer does not mean they stay held.
                        PendingClose::Stopped(StopFailure::OverBudget) => {
                            (Err(ConversationError::ApprovalModeUncertain), Ok(()))
                        }
                        // The agent was let go, and only the record of it was
                        // not saved: the carry-on lets the uploads go, then
                        // the slot, and the close answers the failure.
                        PendingClose::Stopped(StopFailure::Failed(error))
                            if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
                        {
                            (Err(ConversationError::Agent(error)), Ok(()))
                        }
                        PendingClose::Stopped(_) => {
                            if service.inner.attachments.is_some() {
                                tracing::warn!(
                                    conversation_id = %id,
                                    "a conversation that did not close keeps its uploads"
                                );
                            }
                            (Err(ConversationError::ApprovalModeUncertain), Ok(()))
                        }
                    },
                    None => (Ok(()), service.release_closed_uploads(&id, &caller).await),
                }
            } else {
                let (closed, may_release) = match service.resolve_opening(&id, &caller, true).await
                {
                    Ok((slot, live)) => {
                        let result = service
                            .stopping(
                                &id,
                                slot,
                                None,
                                StopBy {
                                    actor: &actor,
                                    ended_by: &initiator_of(&actor),
                                    cause: LeaseEndCause::Closed,
                                    end: AgentEnd::Close,
                                },
                                ConfirmedClose::ReleaseSlot,
                            )
                            .await;
                        // Let go once its cleanup is confirmed, even when the
                        // record of that was not saved: the close answers that
                        // failure, and the next opening accounts for the lease
                        // (`l7_a_close_whose_cleanup_record_cannot_be_saved_says_so_and_the_next_opening_accounts_for_it`).
                        let closed = match &result {
                            Ok(_) => true,
                            Err(error) => confirmed_despite(error, live.lease.cleanup()).is_some(),
                        };
                        let snapshot = live.agent.session_manager().snapshot().await;
                        // A closed agent runs nothing more, so nothing can still
                        // need the files. An agent that did not close keeps its
                        // saved invocations, and one of those may be a turn that
                        // names images and has not settled.
                        let may_release = closed || !awaits_uploaded_input(snapshot.as_ref());
                        (
                            result.map(|_| ()).map_err(ConversationError::Agent),
                            may_release,
                        )
                    }
                    // No room for another live conversation, a provider that will
                    // not start, storage that will not open: the agent was not
                    // closed, and that is reported. Nothing was read about what it
                    // has queued either, so its files stay where they are and the
                    // next close, which can open it, lets them go.
                    Err(error) => (Err(error.into()), false),
                };
                let released = if may_release {
                    service.release_closed_uploads(&id, &caller).await
                } else if service.inner.attachments.is_some() {
                    tracing::warn!(
                        conversation_id = %id,
                        "a conversation that did not close keeps its uploads"
                    );
                    Ok(())
                } else {
                    Ok(())
                };
                (closed, released)
            };
            match (closed, released) {
                (Ok(()), Ok(())) => Ok(()),
                (Ok(()), Err(release)) => {
                    Err(ConversationError::AttachmentRelease(Box::new(release)))
                }
                (Err(agent), Ok(())) => Err(agent),
                (Err(agent), Err(release)) => Err(ConversationError::CloseIncomplete {
                    agent: Box::new(agent),
                    release: Box::new(release),
                }),
            }
        })
        .await;
        // Turns a closed agent held were cancelled with no invocation to
        // follow. Every close attempt looks, whatever it answers: one that did
        // not close finds nothing new.
        self.turns_ended(&closing);
        closed
    }
    /// Archive the conversation, or unarchive it: whether `list` shows it by
    /// default. Nothing is stopped or removed. Returns whether this changed
    /// it; `false` when it already was in that state, including a repeat of
    /// the same request, and for a conversation nothing was said in, which is
    /// in neither list and is left so.
    ///
    /// Unlike the rest of the summary this is a person's decision and not a
    /// projection, so failing to read or write it fails the command with the
    /// store's typed error instead of being logged and passed over
    /// (`an_archive_that_cannot_be_written_fails_visibly`).
    pub async fn archive(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        archived: bool,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            caller.actor()?;
            // Access is decided under the summary lock, which a delete erases
            // the summary under: an archive either lands before that erasure
            // or finds the tombstone.
            let _writes = service.inner.records.summary_writes().lock(&id).await;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            // Nothing said, nothing listed, nothing to archive: no summary is
            // made for it, so it stays out of both lists.
            let Some(previous) = service.inner.summaries.load(&id).await? else {
                return Ok(false);
            };
            if previous.archived() == archived {
                return Ok(false);
            }
            let project_id = service.project_id_of(&id).await?;
            service
                .inner
                .summaries
                .record(&id, previous.after_archiving(archived), &project_id, None)
                .await?;
            Ok(true)
        })
        .await
    }

    /// Rename the conversation: what `list` and a read call it from now on.
    /// A later message does not rename it back
    /// ([`ConversationSummary::after_renaming`]). Returns whether this changed
    /// it; `false` when it already has that title, including a repeat of the
    /// same request, and for a conversation nothing was said in, which is
    /// listed nowhere and is left so, as [`Self::archive`] leaves it.
    ///
    /// A person's decision like archiving, so failing to read or write it
    /// fails the command with the store's typed error
    /// (`a_rename_that_cannot_be_written_fails_visibly`).
    pub async fn rename(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        title: ConversationTitle,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            caller.actor()?;
            // Under the summary lock, for the reason `archive` gives.
            let _writes = service.inner.records.summary_writes().lock(&id).await;
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await?
                .ok_or(ConversationError::NotFound)?;
            service.access().admit(&record, &caller)?;
            let Some(previous) = service.inner.summaries.load(&id).await? else {
                return Ok(false);
            };
            if previous.title() == Some(&title) {
                return Ok(false);
            }
            let project_id = service.project_id_of(&id).await?;
            service
                .inner
                .summaries
                .record(&id, previous.after_renaming(title), &project_id, None)
                .await?;
            // The store's write wakes the list; a view shows the title too.
            service.inner.live_changes.publish(&id);
            Ok(true)
        })
        .await
    }

    /// Delete the conversation for good. Returns whether this request is the
    /// one that deleted it: `true` for the deciding request and a repeat of
    /// it, `false` for any other — the domain's rule,
    /// [`ConversationDeletion::is_same_decision`].
    ///
    /// Authorize from the ownership record, as `close` does: a deleted
    /// conversation is still its owner's to finish deleting. Then, one delete
    /// of a conversation at a time, fence it: under the creation lock the
    /// repository writes a tombstone, and from then on each command on the
    /// identity, a creation of it included, is refused with
    /// [`ConversationError::Deleted`], and it is left out of both lists
    /// (`a_deleted_conversation_refuses_every_command_on_it`,
    /// `a_create_racing_a_delete_cannot_republish_it`). The rest is
    /// `finish_deletion`, which a repeat — or the gateway, when it
    /// starts ([`Self::finish_deletions`]) — carries on from wherever the
    /// tombstone says it got to, and which a finished deletion skips.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn delete(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
    ) -> Result<bool, ConversationError> {
        self.delete_with(id, caller, ChatArtifacts::Keep).await
    }

    pub async fn delete_with(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<bool, ConversationError> {
        let service = self.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let mode = service.inner.records.mode_changes().lock(&id).await;
            let fenced = service.fence(&id, &caller, artifacts).await?;
            // The tombstone now rejects new mode changes. Release the mode
            // admission lock before cleanup so repeat deletes preserve their
            // own ordering under the deletion lock.
            drop(mode);
            // The fence is committed, including when another attempt wrote it.
            // Capture does not take admission, and its failure leaves this
            // delete's result alone.
            service.record_inventory().await;
            let (record, applied, _deleting) = match fenced {
                Fence::Written {
                    record,
                    applied,
                    deleting,
                } => (*record, applied, deleting),
                // Whoever erased it has already told the worker it is done.
                Fence::FinishedByAnother { applied } => {
                    if let Some(record) =
                        load_conversation(service.inner.metadata.as_ref(), &id).await?
                    {
                        if let Some(deletion) = record.deletion() {
                            service
                                .end_deleted_ownership(&id, &deletion_actor(deletion)?)
                                .await?;
                        }
                    }
                    return Ok(applied);
                }
                Fence::LeftByAnother => {
                    return Err(ConversationError::DeletionIncomplete(Box::new(
                        DeletionFailures {
                            another_attempt: true,
                            ..DeletionFailures::default()
                        },
                    )))
                }
            };
            // Who deleted it, read once, from its tombstone — not this
            // caller, who may be repeating someone else's delete
            // (`c15_a_delete_finished_by_a_repeat_drops_as_the_first_deleter`).
            let deleted_by = deleter(&record);
            let finished = service.finish_deletion(record, &deleted_by).await;
            // Its agent stopped — its apps ended by the deleter — or not:
            // either way nothing names it again, and its apps take no more.
            // A context still held is dropped by the deleter, and reported;
            // the delete answers its own result, not the drop's record
            // (row C15b).
            service.close_apps_for_good(&id, &deleted_by);
            match finished {
                Ok(()) => {
                    // Nothing is left for the worker to carry
                    // (`a_person_s_delete_that_finishes_leaves_nothing_waiting`).
                    service.inner.retries.finished(&id);
                    Ok(applied)
                }
                Err(error) => {
                    service.carry_on_if_it_can_finish(&id, &error);
                    Err(error)
                }
            }
        })
        .await
    }

    /// Reconcile the deletion inventory. A refusal or a failed append is
    /// logged. The tombstone is unchanged, and the caller keeps its result.
    async fn record_inventory(&self) {
        let Some(capture) = self.inner.fence_capture.get() else {
            return;
        };
        if let Err(error) = capture.capture().await {
            tracing::warn!(
                ?error,
                "the deletion inventory was not updated after a committed fence"
            );
        }
    }

    /// Everything a delete does up to and including its own tombstone write:
    /// authorize from the ownership record, take the conversation's delete
    /// lock — waiting for another attempt and answering from the tombstone it
    /// leaves, if one holds it — and write the tombstone.
    ///
    /// Its failures are [`FenceFailure`], so none of them can be answered as one
    /// of the two codes that promise a deletion, whatever a substituted
    /// repository returns (`a_repository_s_error_before_the_fence_is_never_answered_as_a_deletion`).
    async fn fence(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifacts: ChatArtifacts,
    ) -> Result<Fence, FenceFailure> {
        caller.actor().map_err(|_| FenceFailure::InvalidInput)?;
        let requested_at_ms = self.inner.clock.unix_milliseconds();
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(RepositoryFailure::from_load)?
            .ok_or(FenceFailure::NotFound)?;
        // The owner deletes their conversation, deleted already or not: a
        // second delete answers from the tombstone the first left.
        match self
            .access()
            .locates(&record, &caller.organization_id, &caller.principal_id)
        {
            Ok(true) => {}
            Ok(false) => return Err(FenceFailure::NotFound),
            Err(_) => return Err(FenceFailure::Repository(RepositoryFailure::Metadata)),
        }
        // Never dated before the conversation it deletes: a clock stepped
        // back since its creation would otherwise propose a tombstone its
        // own record refuses, and every delete of it would be refused as
        // storage trouble. The stored tombstone is still held to that rule
        // when read back (`a_clock_stepped_back_since_creation_still_deletes`).
        let requested_at_ms = requested_at_ms.max(record.creation().requested_at_ms());
        let proposed = ConversationDeletion::new(
            caller.organization_id.clone(),
            caller.principal_id.clone(),
            caller.surface_id.clone(),
            caller.action_id.clone(),
            requested_at_ms,
        )
        .map_err(|_| FenceFailure::InvalidInput)?
        .with_artifacts(artifacts == ChatArtifacts::Delete);
        // A delete that finds another attempt carrying this deletion waits
        // for it and answers from the tombstone it leaves, rather than
        // attempting again: one delete spends at most one attempt
        // (`a_delete_queued_behind_another_attempt_answers_from_its_tombstone`).
        // If that attempt never fenced it, this one does
        // (`a_delete_whose_predecessor_never_fenced_fences_it_itself`).
        let (deleting, waited) = match self.inner.records.deletions().try_lock(id) {
            Some(guard) => (guard, false),
            None => (self.inner.records.deletions().lock(id).await, true),
        };
        if waited {
            let current = load_conversation(self.inner.metadata.as_ref(), id)
                .await
                .map_err(RepositoryFailure::from_load)?
                .ok_or(FenceFailure::NotFound)?;
            if let Some(decided) = current.deletion() {
                if decided.chose_otherwise(&proposed) {
                    return Err(FenceFailure::ChoseOtherwise);
                }
                let applied = decided.is_same_decision(&proposed);
                return Ok(if decided.erased() {
                    Fence::FinishedByAnother { applied }
                } else {
                    Fence::LeftByAnother
                });
            }
        }
        let record = {
            let _creation = self.inner.records.creation().lock(id).await;
            self.inner
                .metadata
                .record_deletion(id, proposed.clone())
                .await
                .map_err(RepositoryFailure::from_write)?
        };
        let decided = record.deletion().ok_or(RepositoryFailure::Metadata)?;
        if decided.chose_otherwise(&proposed) {
            return Err(FenceFailure::ChoseOtherwise);
        }
        let applied = decided.is_same_decision(&proposed);
        Ok(Fence::Written {
            record: Box::new(record),
            applied,
            deleting,
        })
    }

    /// Finish every deletion a tombstone says did not finish: one that
    /// stopped short of its end — an agent not confirmed stopped, a history
    /// still leased, an agent that could not be asked about its own record, a
    /// deletion record the sink did not take — or that the gateway stopped in
    /// the middle of. Composition starts this once the gateway is listening,
    /// in the background, so it never holds up startup
    /// (`an_unfinished_deletion_is_finished_and_recorded_when_the_gateway_starts`).
    ///
    /// Each gets at most `DELETION_ATTEMPTS` tries, `DELETION_RETRY_DELAY`
    /// apart and growing. What is still unfinished after its tries is
    /// returned with its last typed failure, and logged, and is tried again
    /// at the next start or by a repeated delete. Stops early, returning what
    /// it has, once the service is retired. Tombstones that could not be read
    /// are counted too: a deletion nothing here can see, let alone finish.
    /// Only unfinished deletions are read, not every conversation
    /// (`unfinished_deletions_are_read_by_their_index_and_an_unnamed_one_is_counted`).
    ///
    /// # Errors
    /// The repository's error when the records cannot be enumerated at all.
    pub async fn finish_deletions(&self) -> Result<DeletionsLeft, ConversationError> {
        let UnfinishedDeletions {
            conversations: unfinished,
            unreadable,
        } = self.inner.metadata.unfinished_deletions().await?;
        let mut left = Vec::new();
        for id in unfinished {
            let mut failure = None;
            for attempt in 0..DELETION_ATTEMPTS {
                if attempt > 0 {
                    nessa_timer::clock::sleep(DELETION_RETRY_DELAY * attempt).await;
                }
                match self.finish_deletion_in_background(&id).await {
                    // Finished, or being carried by whoever holds it now.
                    Ok(BackgroundTry::Finished | BackgroundTry::HeldElsewhere) => {
                        failure = None;
                        break;
                    }
                    // What this run can see change is carried on by the one
                    // rule for that, not retried here on a clock of its own
                    // (`a_startup_finish_that_finds_every_slot_taken_is_finished_once_one_frees`).
                    Err(error) if self.carry_on_if_it_can_finish(&id, &error) => {
                        failure = None;
                        break;
                    }
                    Err(error) => failure = Some(error),
                }
                if self.inner.retirement.get().is_some() {
                    break;
                }
            }
            if let Some(error) = failure {
                tracing::warn!(
                    conversation_id = %id,
                    %error,
                    "a deleted conversation's erasure is still unfinished; the next start tries again"
                );
                left.push((id, error));
            }
            if self.inner.retirement.get().is_some() {
                break;
            }
        }
        Ok(DeletionsLeft {
            unfinished: left,
            unreadable,
        })
    }

    /// Whether `error` left a deletion unfinished for a reason this run can
    /// see change — every agent slot taken, the conversation's agent still
    /// stopping, the history's lease still held ([`waiting_for`]) — and so one
    /// it carries on itself, rather than leaving it for the next
    /// start; `true` when it does. A cause that cannot change while it runs
    /// (an agent not built, a damaged history, an agent that refused) is left
    /// for the next start, and so is everything once retirement has begun
    /// (`a_delete_turned_away_for_want_of_an_agent_slot_is_finished_once_one_frees`,
    /// `a_deletion_left_for_a_held_lease_is_finished_once_it_is_let_go`,
    /// `nothing_is_carried_on_once_retirement_has_begun`).
    ///
    /// The one rule for what is carried on in-process, for every finisher:
    /// a person's delete, and the finish at start.
    fn carry_on_if_it_can_finish(&self, id: &ConversationId, error: &ConversationError) -> bool {
        let ConversationError::DeletionIncomplete(failures) = error else {
            return false;
        };
        let Some(waiting) = waiting_for(failures) else {
            return false;
        };
        if self.inner.retirement.get().is_some() {
            return false;
        }
        if self.inner.retries.start() {
            let worker = Arc::downgrade(&self.inner);
            let retries = self.inner.retries.clone();
            let retired = self.inner.retired.subscribe();
            drop(tokio::spawn(supervise_carrying_on(
                worker, retries, retired,
            )));
        }
        let generation = self.inner.retries.wait(id, waiting);
        if waiting == Waiting::ForRelease {
            due_again_after(&self.inner.retries, id, generation, 1);
        }
        true
    }

    /// One background try at finishing `id`'s deletion from its tombstone as
    /// it now stands, admitted like a delete.
    ///
    /// Of the repository's error reading the record, only what
    /// [`RepositoryFailure`] keeps is answered, so the one
    /// [`ConversationError::DeletionIncomplete`] a try can answer is
    /// `finish_deletion`'s own
    /// (`a_repository_error_in_a_background_try_is_never_a_reason_to_wait`).
    ///
    /// A background finisher never queues on the conversation's delete lock:
    /// whoever holds it is carrying this deletion, and a finisher waiting its
    /// turn would put a whole attempt between that one and a person's delete
    /// queued behind it (`a_person_s_delete_is_never_queued_behind_a_background_try`).
    async fn finish_deletion_in_background(
        &self,
        id: &ConversationId,
    ) -> Result<BackgroundTry, ConversationError> {
        let service = self.clone();
        let id = id.clone();
        supervised(async move {
            let _admission = service.admit().await?;
            let Some(_deleting) = service.inner.records.deletions().try_lock(&id) else {
                return Ok(BackgroundTry::HeldElsewhere);
            };
            let record = load_conversation(service.inner.metadata.as_ref(), &id)
                .await
                .map_err(RepositoryFailure::from_load)?
                .ok_or(ConversationError::NotFound)?;
            let deleted_by = deleter(&record);
            service.finish_deletion(record, &deleted_by).await?;
            Ok(BackgroundTry::Finished)
        })
        .await
    }

    /// Carry a fenced deletion to its end, from wherever its tombstone says it
    /// got to, each step in the deciding request's name and each step's
    /// failure kept apart in [`ConversationError::DeletionIncomplete`]. The
    /// caller holds the conversation's deletion lock.
    ///
    /// 1. Stop the live agent as retirement stops one, waiting for a slot that
    ///    is still opening. Unconfirmed, nothing else is done.
    /// 2. Read the provider session from the saved history, under a lease
    ///    this deletion holds and validated as a restoration validates it,
    ///    and keep it in the tombstone.
    /// 3. Ask the conversation's agent, through [`ProviderSessionErasers`], to
    ///    delete its own record of that session, and keep what that settled
    ///    in the tombstone. After the stop, so the agent is not running it;
    ///    before the history is erased
    ///    (`the_agents_own_record_is_asked_to_go_after_the_stop_and_before_the_history`).
    ///    A failure leaves the deletion unfinished, to be asked again.
    /// 4. Record [`ConversationDeletionAuditRecord`] from the tombstone, once
    ///    steps 2 and 3 have settled what it says.
    /// 5. Erase: uploads are let go whatever became of the record; the
    ///    history and the summary (under the summary lock) only once the
    ///    record is acknowledged. A history this build cannot read is
    ///    discarded then, without replaying it. A history that opened is
    ///    erased under the same lease.
    /// 6. Mark the tombstone erased, so nothing of it is attempted again.
    ///
    /// Audit stores are not touched
    /// (`deleting_on_the_local_stores_erases_what_it_owns_and_leaves_every_audit_record`).
    ///
    /// Every failure past the fence is a [`ConversationError::DeletionIncomplete`],
    /// since the conversation is deleted whatever else happened: one of a
    /// step's own, a panic in any port it calls
    /// ([`DeletionFailures::interrupted`]), or a tombstone that cannot be read
    /// as a deletion ([`DeletionFailures::tombstone`])
    /// (`a_port_that_panics_after_the_fence_leaves_the_deletion_unfinished`).
    ///
    /// `deleted_by` is who deleted it, read from its tombstone by the caller
    /// ([`deleter`]): its stop ends the apps as theirs.
    async fn finish_deletion(
        &self,
        record: Conversation,
        deleted_by: &McpAppInitiator,
    ) -> Result<(), ConversationError> {
        let id = record.id().clone();
        match AssertUnwindSafe(self.finish_deletion_steps(record, deleted_by))
            .catch_unwind()
            .await
        {
            Ok(Ok(())) => Ok(()),
            Ok(Err(ConversationError::DeletionIncomplete(failures))) => {
                Err(ConversationError::DeletionIncomplete(failures))
            }
            Ok(Err(error)) => Err(ConversationError::DeletionIncomplete(Box::new(
                DeletionFailures {
                    tombstone: Some(error),
                    ..DeletionFailures::default()
                },
            ))),
            Err(payload) => {
                mem::forget(payload);
                tracing::error!(
                    conversation_id = %id,
                    "a step of a deleted conversation's erasure panicked; it is left unfinished"
                );
                Err(ConversationError::DeletionIncomplete(Box::new(
                    DeletionFailures {
                        interrupted: true,
                        ..DeletionFailures::default()
                    },
                )))
            }
        }
    }
    async fn finish_deletion_steps(
        &self,
        record: Conversation,
        deleted_by: &McpAppInitiator,
    ) -> Result<(), ConversationError> {
        let id = record.id().clone();
        let deletion = record
            .deletion()
            .cloned()
            .ok_or(ConversationError::Metadata)?;
        if deletion.erased() {
            return self
                .end_deleted_ownership(&id, &deletion_actor(&deletion)?)
                .await;
        }
        let actor = deletion_actor(&deletion)?;
        if let Err(error) = self
            .stop_background_tasks(background_tasks::CommandStop::Deleted(&id), &actor)
            .await
        {
            return Err(ConversationError::DeletionIncomplete(Box::new(
                DeletionFailures {
                    background_tasks: Some(error),
                    ..DeletionFailures::default()
                },
            )));
        }
        let slot = self.inner.conversations.lock().await.get(&id).cloned();
        if let Some(slot) = slot {
            // Retirement stops this agent itself, and must not wait here for
            // this delete to do it first. Answered as every step after the
            // tombstone is: the delete happened and did not finish
            // (`a_shutdown_ends_a_delete_waiting_to_stop_or_to_lease_and_it_is_left_unfinished`).
            // Its apps' drops are reported as the stop ends them, before it
            // awaits anything, so retirement winning loses none of them
            // (`c15_a_delete_cut_short_by_retirement_records_each_drop_once`).
            let stopped = tokio::select! {
                stopped = self.stop_slot(
                    &id,
                    slot.clone(),
                    StopBy {
                        actor: &actor,
                        ended_by: deleted_by,
                        cause: LeaseEndCause::Closed,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::EraseHistory,
                ) => stopped,
                () = self.retired() => Err(StopFailure::Failed(AgentError::Closed)),
            };
            match stopped {
                Ok(()) => {}
                // The agent was let go and only the record of it was not
                // saved. That record is in the history this erases, so it is
                // not what the delete waits for
                // (`l7_a_delete_whose_cleanup_record_cannot_be_saved_still_erases_the_history`).
                Err(StopFailure::Failed(error))
                    if confirmed_despite(&error, slot.resource_cleanup()).is_some() =>
                {
                    tracing::warn!(conversation_id = %id, %error, "a deletion's stop confirmed cleanup whose record was not saved");
                }
                Err(stop) => {
                    return Err(ConversationError::DeletionIncomplete(Box::new(
                        DeletionFailures {
                            stop: Some(stop),
                            ..DeletionFailures::default()
                        },
                    )))
                }
            }
        }
        let mut failures = DeletionFailures::default();
        // `None` when it could not be taken. `Some(None)` when nothing is
        // erased under a lease: the history was never opened, or this build
        // cannot read it. That history is discarded only after the deletion
        // record is acknowledged.
        let leased = tokio::select! {
            leased = self.erasure_lease(&id) => leased.map_err(ConversationError::Storage),
            () = self.retired() => Err(ConversationError::Unavailable),
        };
        let mut lost_unreadable = false;
        let lease = match leased {
            Ok(lease) => Some(lease),
            // Still held after the wait for it: the one place a deletion
            // learns its history is leased elsewhere. `Busy` from reading or
            // erasing under its own lease is only storage failing
            // (`busy_under_the_deletion_s_own_lease_is_left_not_carried_on`).
            Err(ConversationError::Storage(StorageError::Busy)) => {
                failures.history_leased_elsewhere = true;
                None
            }
            // This conversation's saved bytes do not decode, or they name
            // another `schemaVersion`. Settle the provider link as unknown so
            // the delete can be recorded. The bytes stay until that record is
            // acknowledged. A records-database failure is [`StorageError::Store`]
            // and falls through: the tombstone stays unread and the delete retries.
            Err(ConversationError::Storage(
                StorageError::Corrupt(_) | StorageError::AnotherVersion { .. },
            )) => {
                lost_unreadable = true;
                Some(None)
            }
            Err(error) => {
                failures.history = Some(error);
                None
            }
        };
        let mut record = record;
        if lost_unreadable && matches!(deletion.provider_session(), ProviderSessionLink::Unread) {
            match self
                .inner
                .metadata
                .record_deletion(record.id(), deletion.after_losing_history())
                .await
            {
                Ok(kept) => record = kept,
                Err(error) => failures.tombstone = Some(error),
            }
        } else if let (ProviderSessionLink::Unread, Some(lease)) =
            (deletion.provider_session(), &lease)
        {
            // What could not be read is the history's; what was read and
            // could not be kept is the tombstone's
            // (`a_history_read_that_cannot_be_kept_is_the_tombstone_s_failure`).
            match self.read_provider_session(&record, lease.as_deref()).await {
                Ok(read) => match self.inner.metadata.record_deletion(record.id(), read).await {
                    Ok(kept) => record = kept,
                    Err(error) => failures.tombstone = Some(error),
                },
                Err(error) => failures.history = Some(error),
            }
        }
        // The agent is asked only while this deletion holds the history's
        // lease: a lease held elsewhere may be a writer still running the
        // session, and deleting a running session is exactly what the agent
        // must not be asked to do
        // (`the_agent_is_not_asked_while_the_history_is_leased_elsewhere`).
        let record = match &lease {
            Some(_) => self.settle_provider_session(record, &mut failures).await,
            None => record,
        };
        let recorded = match Self::deletion_record(&record) {
            // Unsettled only when the history could not be read or the agent
            // could not be asked, which `failures` already says.
            None => false,
            Some(evidence) => match self.inner.deletion_audit.record(evidence).await {
                Ok(()) => true,
                Err(error) => {
                    failures.audit = Some(error);
                    false
                }
            },
        };
        // No agent is left to read an upload of a stopped, tombstoned
        // conversation, so its uploads go whatever became of the record.
        if let Some(attachments) = &self.inner.attachments {
            if let Err(error) = attachments
                .release(AttachmentRelease {
                    organization_id: record.organization().clone(),
                    conversation_id: id.clone(),
                    cause: AttachmentReleaseCause::ConversationDeleted,
                    initiator_principal_id: deletion.initiator().clone(),
                    initiator_surface_id: deletion.surface().to_owned(),
                    correlation_id: deletion.request().to_owned(),
                })
                .await
            {
                failures.attachments = Some(error);
            }
        }
        if recorded {
            if lost_unreadable {
                match self
                    .inner
                    .storage
                    .discard_unreadable(conversation_session(&id))
                    .await
                {
                    Ok(()) => {}
                    Err(StorageError::Busy) => {
                        failures.history_leased_elsewhere = true;
                    }
                    Err(error) => {
                        failures.history = Some(ConversationError::Storage(error));
                    }
                }
            }
            if let Some(Some(lease)) = &lease {
                if let Err(error) = lease.erase().await {
                    failures.history = Some(ConversationError::Storage(error));
                }
            }
            self.forget_thread_reports_of(&id).await;
            // Retiring a channel main publishes its replacement. That transition
            // requires confirmed history erasure and participates in deletion
            // retries; a failed channel commit must not finish the tombstone.
            if failures.history.is_none() && !failures.history_leased_elsewhere {
                if let Err(error) = self.forget_channel_of(&id).await {
                    failures.summary.get_or_insert(error);
                }
            }
            let _writes = self.inner.records.summary_writes().lock(&id).await;
            if let Err(error) = self.inner.summaries.erase(&id).await {
                failures.summary = Some(error);
            }
            self.inner.decision_traces.erased(
                &self.telemetry(),
                &id,
                self.inner.clock.unix_milliseconds(),
            );
            // Where it ran goes with its history; failing to forget it is
            // the summary's kind of failure, retried with the erasure.
            if let Err(error) = self.inner.environment.erase(&id).await {
                failures.summary.get_or_insert(error);
            }
            if let Err(error) = self.forget_profile(&id, record.organization()).await {
                failures.summary.get_or_insert(error);
            }
            if let Some(store) = self.inner.scheduled_messages.get() {
                if let Err(error) = store
                    .erase_conversation(&id.to_string(), self.inner.clock.unix_milliseconds())
                    .await
                {
                    failures.schedule = Some(error);
                }
            }
            if let Err(error) = self.release_artifacts(&record, &deletion, &actor).await {
                failures.artifacts = Some(error);
            }
        }
        drop(lease);
        if failures.is_empty() {
            // Finished only if the tombstone can say so: a deletion whose
            // provider session is unsettled has no finished form, so it can
            // never be reported done here, whatever `failures` says.
            match record
                .deletion()
                .and_then(ConversationDeletion::after_erasure)
            {
                Some(finished) => match self.inner.metadata.record_deletion(&id, finished).await {
                    Ok(_) => return self.end_deleted_ownership(&id, &actor).await,
                    Err(error) => failures.tombstone = Some(error),
                },
                None => failures.tombstone = Some(ConversationError::Metadata),
            }
        }
        tracing::error!(
            conversation_id = %id,
            ?failures,
            "a deleted conversation's erasure did not finish"
        );
        Err(ConversationError::DeletionIncomplete(Box::new(failures)))
    }

    /// The delete's own lease on the conversation's saved history, asked for
    /// again while the stopped agent's last handles let go of theirs, for at
    /// most [`ConversationDeletionBudgets::history_lease`]. Still held after that is
    /// [`StorageError::Busy`]: somebody else is its writer, so it is not
    /// erased. `None` for a conversation whose history was never opened —
    /// there is nothing to erase, and asking creates nothing
    /// (`deleting_a_conversation_that_never_opened_creates_no_history_lock`).
    async fn erasure_lease(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Box<dyn SessionStorageLease>>, StorageError> {
        let storage = self.inner.storage.clone();
        let session = conversation_session(id);
        self.while_history_busy(|| {
            let storage = storage.clone();
            let session = session.clone();
            async move { storage.open_existing(session).await }
        })
        .await
    }

    /// Call `attempt` again while it answers [`StorageError::Busy`], for at
    /// most [`ConversationDeletionBudgets::history_lease`]. One wait, for a
    /// delete taking the lease and for an opening taking it: a stopped
    /// agent's last handles let the history go soon after the stop, not at
    /// it. Still busy at the bound is [`StorageError::Busy`]
    /// (`a_read_right_after_a_persons_close_is_not_busy`,
    /// `an_opening_stops_waiting_for_a_history_lease_at_its_bound`,
    /// `a_deletion_left_for_a_held_lease_is_finished_once_it_is_let_go`).
    async fn while_history_busy<T, F, Fut>(&self, mut attempt: F) -> Result<T, StorageError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, StorageError>>,
    {
        let deadline = nessa_timer::clock::now() + self.inner.deletion_budgets.history_lease;
        loop {
            match attempt().await {
                Err(StorageError::Busy) if nessa_timer::clock::now() < deadline => {
                    nessa_timer::clock::sleep(Duration::from_millis(10)).await;
                }
                result => return result,
            }
        }
    }

    /// Read which provider session the saved history names, as the
    /// tombstone that records it; the caller keeps it, before anything erases
    /// that history.
    ///
    /// Read through [`SessionSnapshot::load_saved`], so a snapshot a custom
    /// adapter returns for some other session, or one whose relationships do
    /// not hold, is refused and nothing is kept from it
    /// (`a_history_that_names_another_session_is_refused_and_nothing_is_erased`).
    /// `lease` is `None` when the history was never opened: it named nothing.
    async fn read_provider_session(
        &self,
        record: &Conversation,
        lease: Option<&dyn SessionStorageLease>,
    ) -> Result<ConversationDeletion, ConversationError> {
        let decided = record.deletion().ok_or(ConversationError::Metadata)?;
        let read = match lease {
            Some(lease) => {
                let key = conversation_session(record.id());
                match SessionSnapshot::load_saved(lease, &key)
                    .await
                    .map_err(ConversationError::Storage)?
                {
                    Some(snapshot) => {
                        decided.after_reading(snapshot.provider_context.recorded().cloned())
                    }
                    // A lease with no history behind it: opened, and then its
                    // journal moved aside or never written. Not "named none".
                    None => decided.after_losing_history(),
                }
            }
            None => decided.after_reading(None),
        };
        Ok(read)
    }

    /// Settle what becomes of the agent's own record of the provider session
    /// the tombstone read, if that is not settled yet, and keep it in the
    /// tombstone. A failure is kept in `failures` and leaves it unsettled.
    async fn settle_provider_session(
        &self,
        record: Conversation,
        failures: &mut DeletionFailures,
    ) -> Conversation {
        let Some(deletion) = record.deletion() else {
            return record;
        };
        let ProviderSessionLink::Recorded(session) = deletion.provider_session() else {
            return record;
        };
        if deletion.provider_erasure().is_some() {
            return record;
        }
        let erasure = match self.erase_provider_session(&record, session.clone()).await {
            Ok(erasure) => erasure,
            Err(AskFailure::NoFreeSlot) => {
                failures.no_agent_slot = true;
                return record;
            }
            Err(AskFailure::Failed(error)) => {
                failures.provider = Some(error);
                return record;
            }
        };
        let settled = deletion.after_provider_erasure(erasure);
        match self
            .inner
            .metadata
            .record_deletion(record.id(), settled)
            .await
        {
            Ok(settled) => settled,
            Err(error) => {
                failures.tombstone = Some(error);
                record
            }
        }
    }

    /// Ask the conversation's agent to delete its own record of `session`.
    /// Which agent is asked, and what an answer means, is
    /// [`ProviderSessionErasers`]'.
    ///
    /// Retiring this gateway ends the exchange: the ask is abandoned — the
    /// SDK still stops the connection's process and releases what it made —
    /// and answered [`ConversationError::Unavailable`], so the deletion stays
    /// unfinished for the next start, and a retirement is never held waiting
    /// for an agent (`a_shutdown_ends_an_agent_that_is_being_asked_and_a_later_start_finishes`).
    /// A desktop quit's stop pass does not end it.
    ///
    /// A slot is taken only for an agent that will be asked, and nothing is
    /// asked once retirement has begun. With every slot taken the answer is
    /// [`AskFailure::NoFreeSlot`] at once — its own outcome, which no eraser's
    /// error can be taken for
    /// (`an_eraser_answering_capacity_is_a_failure_not_a_slot_wait`); the
    /// deletion is then carried on by this gateway when a slot frees, which
    /// releasing a slot here signals.
    ///
    /// Not held behind the runtime's first-launch preparation: the exchange's
    /// own launch budget is the published one for that scan, and waiting for
    /// preparation first would add a wait with no bound of its own to the
    /// delete.
    async fn erase_provider_session(
        &self,
        record: &Conversation,
        session: ExecutionSessionId,
    ) -> Result<ProviderSessionErasure, AskFailure> {
        // A conversation an earlier build placed on another machine kept its
        // harness's session there, which no handler on this machine can
        // reach: said as no handler, never asked of a local binding.
        if self
            .inner
            .environment
            .elsewhere(record.id())
            .await
            .map_err(AskFailure::Failed)?
        {
            return Ok(ProviderSessionErasure::NoHandler);
        }
        let eraser = match self
            .inner
            .provider_sessions
            .handler(record.agent())
            .map_err(AskFailure::Failed)?
        {
            ProviderSessionHandler::NoHandler => return Ok(ProviderSessionErasure::NoHandler),
            ProviderSessionHandler::Ask(eraser) => eraser,
        };
        // Nothing is launched once retirement has begun, and a slot is taken
        // only for an agent that will be asked
        // (`nothing_is_asked_once_retirement_has_begun`,
        // `a_conversation_nobody_can_ask_about_takes_no_agent_slot`).
        if self.inner.retirement.get().is_some() {
            return Err(AskFailure::Failed(ConversationError::Unavailable));
        }
        let Ok(permit) = self.inner.agents_asked.clone().try_acquire_owned() else {
            return Err(AskFailure::NoFreeSlot);
        };
        // Held for the ask; letting it go wakes deletions waiting for a slot,
        // however the ask ends — answered, abandoned, or panicking.
        let _slot = AgentSlot {
            permit: Some(permit),
            retries: self.inner.retries.clone(),
        };
        // An ask that panics is a failure of this attempt's ask, like any
        // other: the tombstone is written, so the delete happened and is
        // answered unfinished (`conversation_erasure_incomplete`), not as
        // the command failing (`a_slot_freed_by_an_ask_that_panicked_still_wakes_those_waiting`).
        // A conversation in a channel kept its session where its agent
        // worked: the channel's folder.
        let place = self
            .agent_place(record.id())
            .await
            .map_err(AskFailure::Failed)?;
        let asked = async {
            let erasing = match place {
                Some(place) => eraser.erase_in(session, place),
                None => eraser.erase(session),
            };
            match AssertUnwindSafe(erasing).catch_unwind().await {
                Ok(erased) => erased,
                Err(payload) => {
                    mem::forget(payload);
                    tracing::error!(
                        conversation_id = %record.id(),
                        "the agent's handler panicked while asked to delete its own session"
                    );
                    Err(ConversationError::Unavailable)
                }
            }
        };
        tokio::select! {
            biased;
            () = self.retired() => Err(AskFailure::Failed(ConversationError::Unavailable)),
            erased = asked => erased.map_err(AskFailure::Failed),
        }
    }

    /// The deletion record a tombstone stands for, or `None` while what it
    /// says about the provider session is not settled.
    fn deletion_record(record: &Conversation) -> Option<ConversationDeletionAuditRecord> {
        let deletion = record.deletion()?;
        let provider_erasure = deletion.provider_erasure()?;
        let provider_session_id = match deletion.provider_session() {
            ProviderSessionLink::Recorded(session) => Some(session.clone()),
            ProviderSessionLink::Unread
            | ProviderSessionLink::Absent
            | ProviderSessionLink::Unknown => None,
        };
        Some(ConversationDeletionAuditRecord {
            conversation_id: record.id().clone(),
            owner: record.owner().clone(),
            before: ConversationOwnershipState::Owned,
            after: ConversationOwnershipState::Deleted,
            cause: ConversationDeletionCause::CallerRequested,
            initiator_principal_id: deletion.initiator().clone(),
            initiator_surface_id: deletion.surface().to_owned(),
            correlation_id: deletion.request().to_owned(),
            provider_session_id,
            provider_erasure,
            requested_at_ms: deletion.requested_at_ms(),
        })
    }

    /// Whether a message to this agent may carry images, or `None` while that
    /// is not known. Three facts must agree: this gateway keeps uploads, the
    /// selected model is offered images, which it is only with recorded image
    /// limits, and the connected agent agreed to receive them. An agent that
    /// advertises images in front of a model that is offered none takes none.
    fn takes_images(
        &self,
        agent: &Agent,
        opened: AgentId,
        operation_capabilities: OperationCapabilities,
    ) -> Option<bool> {
        let capabilities = agent.capabilities();
        if !self.inner.attachments.as_ref().is_some_and(|attachments| {
            attachments.offers_images(opened, capabilities.model().model_id())
        }) || !capabilities.features().input().image()
        {
            return Some(false);
        }
        operation_capabilities
            .negotiated()
            .then_some(operation_capabilities.image_input())
    }

    /// Resolves once this service is retired, at once if it already is.
    async fn retired(&self) {
        let mut retired = self.inner.retired.subscribe();
        // The sender lives in `inner`, which `self` holds, so this cannot close.
        let _ = retired.wait_for(|retired| *retired).await;
    }
    /// Admission, refused only when the gateway is retiring.
    async fn admit(&self) -> Result<RwLockReadGuard<'_, ()>, Halt> {
        let permit = self.inner.admission.read().await;
        if self.inner.retirement.get().is_some() {
            return Err(Halt::Retired);
        }
        Ok(permit)
    }

    /// Join admitted commands and hold admission until the returned guard
    /// drops. Retirement before the hold, or signaled while waiting for it,
    /// aborts and releases. This is the export cut's lease: reversible,
    /// unlike [`Self::retire`].
    pub async fn hold_for_export(&self) -> Result<ExportAdmission, ExportHoldFailure> {
        if self.inner.retirement.get().is_some() {
            return Err(ExportHoldFailure::Retired);
        }
        let guard = self.inner.admission.clone().write_owned().await;
        if self.inner.retirement.get().is_some() || *self.inner.retired.borrow() {
            drop(guard);
            return Err(ExportHoldFailure::Retired);
        }
        Ok(ExportAdmission {
            _guard: guard,
            retired: self.inner.retired.subscribe(),
        })
    }

    /// Stop admission and join every initialized or initializing owner before process exit.
    pub async fn shutdown(&self) -> Result<(), ConversationError> {
        self.retire("server_shutdown", &Uuid::new_v4().to_string())
            .await?;
        self.inner
            .storage
            .shutdown()
            .await
            .map_err(ConversationError::Storage)
    }

    /// Local desktop policy: stop work without stopping admission or the gateway.
    pub async fn stop_active_agents(&self) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get().cloned().unwrap_or_else(|| {
            ActionContext::new("gateway", "desktop_quit", Uuid::new_v4().to_string())
                .expect("gateway attribution")
        });
        // Same signal as retirement, for the same reason: an opening parked on
        // the runtime would otherwise hold this pass for its full per-owner
        // budget and then launch a provider nothing is left to close. Admission
        // stays open, so the count is bumped and nothing is fenced — a
        // conversation stopped this way can be opened again.
        self.inner.stops.send_modify(|count| *count += 1);
        // Admission stays open, so a submission can be between its last check
        // and its enqueue when this pass comes: each owner's stop waits for the
        // conversation's submission lock first (#528).
        self.close_agents(&actor, Submissions::Admitted).await
    }

    /// Permanently fence new operations, join admitted commands, then stop owned agents.
    /// The caller supplies the automatic lifecycle cause and stable transaction correlation.
    pub async fn retire(&self, reason: &str, request_id: &str) -> Result<(), ConversationError> {
        let proposed = ActionContext::new("gateway", reason, request_id)
            .map_err(|_| ConversationError::InvalidInput)?;
        self.retire_with_context(proposed).await
    }

    /// Restore an already validated lifecycle fence with its original attribution.
    pub async fn retire_with_context(
        &self,
        proposed: ActionContext,
    ) -> Result<(), ConversationError> {
        let actor = self.inner.retirement.get_or_init(|| proposed);
        self.inner.retired.send_replace(true);
        // Before waiting for exclusive admission, not after: a request parked
        // waiting for the runtime holds a shared admission guard, and this is
        // what tells it to stop so that guard can be released. The fence itself
        // is `retirement`, set above; this only wakes the waiters.
        self.inner.stops.send_modify(|count| *count += 1);
        // Close can interrupt an admitted provider control. If admission cannot
        // drain, still attempt every owner, but retain that uncertainty and never
        // acknowledge retirement. A later request joins the retained ownership.
        let admission = nessa_timer::clock::timeout(
            std::time::Duration::from_secs(10),
            self.inner.admission.write(),
        )
        .await;
        let retired = match admission {
            Ok(_exclusive) => self.close_agents(actor, Submissions::Drained).await,
            Err(_) => {
                let cleanup_error = self
                    .close_agents(actor, Submissions::Drained)
                    .await
                    .err()
                    .map(Box::new);
                Err(ConversationError::RetirementAdmission { cleanup_error })
            }
        };
        // Each app call runs on a task of its own, and records its last step
        // there: a review withdrawn as its conversation ended, a call sent
        // that its server's stop ended. The runtime that ends after this
        // would cut those records short.
        if !self.app_calls_finished(APP_CALLS_SETTLE).await {
            tracing::warn!("MCP App calls were still running when the gateway stopped");
        }
        // Deletions whose agents were being asked when retirement ended them
        // are still stopping those agents on tasks of their own; the runtime
        // that ends after this would cut them short and leave what they made
        // behind. Each binding bounds its own wait
        // (`retirement_waits_for_abandoned_agent_deletions_to_settle`).
        self.inner.provider_sessions.settled().await;
        let background = self
            .stop_background_tasks(background_tasks::CommandStop::Gateway, actor)
            .await;
        if let Err(error) = background {
            tracing::error!(?error, "background task cleanup remains unconfirmed");
            return retired.and(Err(ConversationError::Unavailable));
        }
        retired
    }

    /// Whether any conversation this service opened may still hold provider or
    /// storage resources: an agent whose release the SDK has not confirmed, an
    /// agent whose provider open is still in flight, whoever started it (the
    /// SDK arms its cleanup fact only once an open returns), an opening that
    /// has not settled, a failed opening that holds what it launched, or a
    /// deletion whose process is still being stopped. A successful stop
    /// releases its slot, so it is not counted.
    ///
    /// It joins the SDK's `Agent::may_hold_provider_resources` fact with the
    /// actual environment cleanup owner, including failed preparation. A stop
    /// error variant alone cannot establish resource release (ADR 221).
    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub async fn owns_unreleased_resources(&self) -> bool {
        let slots: Vec<_> = self
            .inner
            .conversations
            .lock()
            .await
            .values()
            .cloned()
            .collect();
        for slot in slots {
            let holds = match slot.value.get() {
                None => true,
                Some(Ok(live)) => {
                    live.agent.may_hold_provider_resources() || live.lease.cleanup().is_none()
                }
                Some(Err(_)) => !slot.acquisition.can_retire(),
            };
            if holds {
                return true;
            }
        }
        // A deletion abandoned during retirement stops its own process on a
        // task of its own, past `settled`'s bound if it must.
        self.inner.provider_sessions.cleanup_outstanding()
            || self.background_resources_unreleased().await
    }

    #[cfg(any(target_os = "macos", target_os = "linux", test))]
    pub fn retirement_cause(&self) -> Option<ActionContext> {
        self.inner.retirement.get().cloned()
    }

    async fn close_agents(
        &self,
        actor: &ActionContext,
        submissions: Submissions,
    ) -> Result<(), ConversationError> {
        let slots: Vec<_> = self
            .inner
            .conversations
            .lock()
            .await
            .iter()
            .map(|(id, slot)| (id.clone(), slot.clone()))
            .collect();
        // Give every owner its own bounded attempt. A stalled opening or provider
        // cannot consume another owner's cleanup opportunity, and neither can
        // a crowd: every stop saves its end through the one record store, so
        // thousands started at once all share it and all run out of budget
        // together. At most `RETIRING_AT_ONCE` start at a time, an owner's
        // budget starts when its stop does, and a stop still running after
        // `RETIRING_PLACE_HELD` gives its place to the next.
        let places = tokio::sync::Semaphore::new(RETIRING_AT_ONCE);
        let places = &places;
        let attempts = slots.into_iter().map(|(id, slot)| {
            // Not held while this owner waits for a place, or through the
            // wait for submissions: an agent that a command ahead of this
            // stop lets go of must not keep its history leased here, or the
            // conversation opened again after it answers `Busy`
            // (`a_desktop_stop_stops_the_owner_live_when_it_takes_the_lock`).
            let slot = match submissions {
                Submissions::Drained => Some(slot),
                Submissions::Admitted => {
                    drop(slot);
                    None
                }
            };
            async move {
                let place = places
                    .acquire()
                    .await
                    .expect("retirement's places are never closed");
                let stop = async {
                    match slot {
                        Some(slot) => {
                            self.stop_slot(
                                &id,
                                slot,
                                StopBy {
                                    actor,
                                    ended_by: &McpAppInitiator::System,
                                    cause: LeaseEndCause::Stopped,
                                    // The gateway is going away, not the work:
                                    // what its agents were doing is resumed at
                                    // the next start (`resume_unfinished`).
                                    end: AgentEnd::Suspend,
                                },
                                ConfirmedClose::ReleaseSlot,
                            )
                            .await
                        }
                        None => self.stop_after_submissions(&id, actor).await,
                    }
                };
                tokio::pin!(stop);
                let stopped = tokio::select! {
                    stopped = &mut stop => stopped,
                    () = nessa_timer::clock::sleep(RETIRING_PLACE_HELD) => {
                        drop(place);
                        stop.await
                    }
                };
                // Retirement reports every stop as the agent's error: over its
                // budget is a deadline there.
                stopped.err().map(|stop| {
                    let error = match stop {
                        StopFailure::OverBudget => AgentError::Deadline,
                        StopFailure::Failed(error) => error,
                    };
                    (id.to_string(), error)
                })
            }
        });
        let failures: Vec<_> = join_all(attempts).await.into_iter().flatten().collect();
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ConversationError::Retirement(failures))
        }
    }

    /// Stop one owner, waiting for it to finish opening if it has not, and
    /// release its slot once its cleanup is confirmed ([`let_go`]), which a
    /// stop that answers a failure to save that cleanup's record has also
    /// done. Bounded by
    /// [`ConversationDeletionBudgets::stop`]: running out of time is
    /// [`StopFailure::OverBudget`], its own outcome and never the stop's own
    /// error, which means only that cleanup is unconfirmed; the slot and
    /// supervised SDK work remain owned
    /// (`a_close_that_fails_with_a_deadline_of_its_own_is_not_the_stop_budget`).
    /// Stop the agent of `slot`, its apps ended first by `ended_by` — so
    /// they end, even when the stop does not. What their end drops is
    /// reported there and then, before the agent's close is first awaited:
    /// a caller that gives up on the stop — a select, a budget, a panic —
    /// cannot lose a drop's record, and none takes anything of the stop's
    /// budget (`c15_a_close_whose_stop_runs_past_its_budget_drops_once_as_the_closers`,
    /// where nothing else would end the apps).
    async fn stop_slot(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        by: StopBy<'_>,
        on_confirm: ConfirmedClose,
    ) -> Result<(), StopFailure> {
        match nessa_timer::clock::timeout(
            self.inner.deletion_budgets.stop,
            self.stopping(id, slot, None, by, on_confirm),
        )
        .await
        {
            Ok(result) => result.map_err(StopFailure::Failed),
            Err(_) => Err(StopFailure::OverBudget),
        }
    }

    /// A desktop stop of one owner, ordered with its submissions: take the
    /// conversation's submission lock just long enough to mark the owner it
    /// has then as stopping, then stop that owner. A submission between its
    /// checks and its enqueue holds the lock, so it finishes its enqueue
    /// first and the message settles on the stopped agent; one that takes
    /// the lock after the mark is refused (#528). Nothing waits for the lock
    /// while the agent closes.
    ///
    /// The wait for the lock and the stop run on a task of their own, and
    /// share the owner's one stop budget
    /// (`the_wait_for_the_lock_and_the_stop_share_one_budget`). Past it this
    /// answers [`StopFailure::OverBudget`], and the task carries on: it
    /// marks and stops the owner once the lock is free, and lets its slot go
    /// once the close is confirmed
    /// (`a_desktop_stop_that_cannot_take_the_lock_within_its_budget_carries_on`,
    /// `a_stop_that_runs_past_its_budget_carries_on_and_lets_the_agent_go`).
    async fn stop_after_submissions(
        &self,
        id: &ConversationId,
        actor: &ActionContext,
    ) -> Result<(), StopFailure> {
        let service = self.clone();
        let id = id.clone();
        let actor = actor.clone();
        let stop = tokio::spawn(async move {
            let submissions = service.inner.records.mode_changes().lock(&id).await;
            // The owner the lock's last holder left: a submission may have
            // released it or opened the conversation again.
            let Some(slot) = service.inner.conversations.lock().await.get(&id).cloned() else {
                return Ok(());
            };
            service
                .stopping(
                    &id,
                    slot,
                    Some(submissions),
                    StopBy {
                        actor: &actor,
                        ended_by: &McpAppInitiator::System,
                        cause: LeaseEndCause::Stopped,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::ReleaseSlot,
                )
                .await
        });
        self.join_stop(stop).await
    }

    /// Stop one owner, as [`Self::stop_slot`] does, except a stop past the
    /// budget is not abandoned. This answers [`StopFailure::OverBudget`], and
    /// the stop carries on until the close is confirmed and the slot is
    /// released, as the desktop stop does ([`Self::stop_after_submissions`]).
    /// The slot is gone before the next submission, which opens the
    /// conversation again
    /// (`a_pending_mode_close_past_its_budget_lets_the_agent_go`,
    /// `a_mode_retirement_past_its_budget_lets_the_agent_go`).
    async fn stop_and_release(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
        ended_by: &McpAppInitiator,
        cause: LeaseEndCause,
        end: AgentEnd,
    ) -> Result<(), StopFailure> {
        let service = self.clone();
        let id = id.clone();
        let actor = actor.clone();
        let ended_by = ended_by.clone();
        let stop = tokio::spawn(async move {
            service
                .stopping(
                    &id,
                    slot,
                    None,
                    StopBy {
                        actor: &actor,
                        ended_by: &ended_by,
                        cause,
                        end,
                    },
                    ConfirmedClose::ReleaseSlot,
                )
                .await
        });
        self.join_stop(stop).await
    }

    /// Stop one owner for a close that retires a pending mode change, as
    /// [`Self::stop_and_release`] does. The slot stays until this close's
    /// uploads are let go, so a conversation that opens again cannot have
    /// those new uploads retired by this close
    /// (`a_pending_mode_close_past_its_budget_lets_the_uploads_go_before_the_slot`).
    ///
    /// Within the budget the caller lets the uploads go, then the task
    /// releases the slot. Past the budget the caller has already answered, so
    /// the task lets the uploads go in that caller's name and only then
    /// releases the slot. Either way the uploads are let go once
    /// (`a_pending_mode_close_within_its_budget_releases_uploads_once`,
    /// `a_pending_mode_close_past_its_budget_lets_the_uploads_go`).
    /// A release that fails after the caller has gone is logged with its
    /// error: the attempt was made, and the failure is not discarded
    /// (`a_pending_mode_close_past_its_budget_still_asks_to_let_the_uploads_go_when_that_fails`).
    async fn finish_pending_close(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        actor: &ActionContext,
        ended_by: &McpAppInitiator,
        caller: &ConversationCaller,
    ) -> PendingClose {
        let (confirmed_tx, confirmed_rx) = oneshot::channel();
        // `true` once the caller has let the uploads go. `false` means this
        // task does, which is the path past the budget.
        let (handoff_tx, handoff_rx) = oneshot::channel();
        let stopping_service = self.clone();
        let releasing = self.clone();
        let stop_id = id.clone();
        let release_id = id.clone();
        let release_caller = caller.clone();
        let stop_actor = actor.clone();
        let ended_by = ended_by.clone();
        let slot_for_release = Arc::clone(&slot);
        tokio::spawn(async move {
            let stopped = stopping_service
                .stopping(
                    &stop_id,
                    slot,
                    None,
                    StopBy {
                        actor: &stop_actor,
                        ended_by: &ended_by,
                        cause: LeaseEndCause::Closed,
                        end: AgentEnd::Close,
                    },
                    ConfirmedClose::HoldSlot,
                )
                .await;
            let confirmed = stopping_service.close_releases_owner(
                &stop_id,
                &stopped,
                ConfirmedClose::HoldSlot,
                slot_for_release.resource_cleanup(),
            );
            let _ = confirmed_tx.send(stopped);
            if !confirmed {
                return;
            }
            let caller_released = handoff_rx.await.unwrap_or(false);
            if !caller_released {
                if let Err(error) = releasing
                    .release_closed_uploads(&release_id, &release_caller)
                    .await
                {
                    tracing::error!(
                        conversation_id = %release_id,
                        %error,
                        "a close confirmed after its budget could not let its uploads go"
                    );
                }
            }
            releasing.release_slot(&release_id, &slot_for_release).await;
        });
        match nessa_timer::clock::timeout(self.inner.deletion_budgets.stop, confirmed_rx).await {
            Ok(Ok(Ok(()))) => {
                let uploads = self.release_closed_uploads(id, caller).await;
                let _ = handoff_tx.send(true);
                PendingClose::Closed { uploads }
            }
            Ok(Ok(Err(error))) => PendingClose::Stopped(StopFailure::Failed(error)),
            Ok(Err(_ended)) => {
                PendingClose::Stopped(StopFailure::Failed(AgentError::CleanupUncertain))
            }
            Err(_budget) => {
                let _ = handoff_tx.send(false);
                PendingClose::Stopped(StopFailure::OverBudget)
            }
        }
    }

    /// Let go of the uploads `caller` closed `id` to hold. One release, used
    /// by the caller when the close finishes within its budget and by the
    /// carry-on when it confirms later.
    async fn release_closed_uploads(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<(), ConversationError> {
        let Some(attachments) = &self.inner.attachments else {
            return Ok(());
        };
        attachments
            .release(AttachmentRelease {
                organization_id: caller.organization_id.clone(),
                conversation_id: id.clone(),
                cause: AttachmentReleaseCause::ConversationClosed,
                initiator_principal_id: caller.principal_id.clone(),
                initiator_surface_id: caller.surface_id.clone(),
                correlation_id: caller.action_id.clone(),
            })
            .await
    }

    /// Join `stop` for at most the owner's stop budget. Past that, this
    /// answers [`StopFailure::OverBudget`] and detaches the task, which
    /// carries on until the close is confirmed
    /// (`a_stop_that_runs_past_its_budget_carries_on_and_lets_the_agent_go`).
    /// A panic, or the runtime ending the task, is cleanup unconfirmed.
    async fn join_stop(&self, stop: JoinHandle<Result<(), AgentError>>) -> Result<(), StopFailure> {
        match nessa_timer::clock::timeout(self.inner.deletion_budgets.stop, stop).await {
            Ok(Ok(stopped)) => stopped.map_err(StopFailure::Failed),
            Ok(Err(_ended)) => Err(StopFailure::Failed(AgentError::CleanupUncertain)),
            Err(_) => Err(StopFailure::OverBudget),
        }
    }

    // The registered lifetime owner must retain the same Agent/SessionManager
    // across failed evidence writes. Only deletion's explicit erasure handoff
    // consumes unsaved history; ordinary unowned release keeps its contract.
    fn close_releases_owner(
        &self,
        id: &ConversationId,
        closed: &Result<(), AgentError>,
        on_confirm: ConfirmedClose,
        resources: Option<LeaseCleanup>,
    ) -> bool {
        closed.is_ok()
            || (let_go(closed, resources)
                && (on_confirm == ConfirmedClose::EraseHistory
                    || !self.inner.ownership.get().is_some_and(|ownership| {
                        ownership
                            .coordinator
                            .active_lifetime_for_session(&conversation_session(id))
                            .is_some()
                    })))
    }

    /// Stop the agent of `slot`, however long that takes: mark it as
    /// stopping, so it takes no more work, wait for it to finish opening if
    /// it has not, end its apps by `ended_by`, and close it. Once the close
    /// is confirmed, [`ConfirmedClose::ReleaseSlot`] releases the slot.
    /// [`ConfirmedClose::HoldSlot`] leaves it, so the caller can let the
    /// uploads go before the slot is released.
    ///
    /// `submissions` is the conversation's submission lock when the caller
    /// took it to order this stop with them. It is held while the owner is
    /// marked, through an opening it waits for, and until its apps are
    /// ended; never while the agent closes, so nothing else on the
    /// conversation waits for the close
    /// (`a_send_during_a_desktop_stop_is_refused_and_the_next_opens_again`).
    async fn stopping(
        &self,
        id: &ConversationId,
        slot: Arc<Slot>,
        submissions: Option<OwnedMutexGuard<()>>,
        by: StopBy<'_>,
        on_confirm: ConfirmedClose,
    ) -> Result<(), AgentError> {
        let StopBy {
            actor,
            ended_by,
            cause,
            end,
        } = by;
        slot.stopping.store(true, Ordering::SeqCst);
        let mut submissions = submissions;
        loop {
            let ready = slot.ready.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            if let Some(value) = slot.value.get() {
                return match value {
                    Ok(live) => {
                        self.end_apps(id, live, ended_by);
                        // Its apps ended before the lock is let go of: an
                        // app's message refused by the mark finds its opening
                        // ended, and is M10
                        // (`m10_a_message_after_a_desktop_stops_mark_is_refused_and_opens_nothing`).
                        drop(submissions.take());
                        // Closed for good, it owes nothing: a turn a restart
                        // cut off, or a failure left to retry, ends with it
                        // rather than waiting unresolved for a resume that
                        // will not come
                        // (`a_close_ends_the_turns_a_restart_cut_off`).
                        let owed = if end == AgentEnd::Close {
                            live.agent.owed_turns().await
                        } else {
                            Vec::new()
                        };
                        let closed = self
                            .close_leased(live, cause, actor.clone(), end)
                            .await
                            .map(|_| ());
                        let mut decline_failure: Option<AgentError> = None;
                        if end == AgentEnd::Close {
                            for turn in owed {
                                if let Err(error) =
                                    live.agent.decline_turn(&turn, actor.clone()).await
                                {
                                    decline_failure = Some(match decline_failure {
                                        None => error.clone(),
                                        Some(first) => {
                                            first.with_independent_failure(error.clone())
                                        }
                                    });
                                    tracing::warn!(conversation_id = %id, execution_id = %turn.execution_id().as_str(), %error, "a turn the close ends could not be recorded ended; it stays marked, and the next start resumes it");
                                }
                            }
                        }
                        // Physical cleanup continues despite a historical settlement failure.
                        // Neither a successful close nor an empty owed list acknowledges it.
                        let closed = match (decline_failure, closed) {
                            (None, closed) => closed,
                            (Some(error), Ok(())) => Err(error),
                            (Some(first), Err(second)) => {
                                Err(first.with_independent_failure(second))
                            }
                        };
                        let closed = if end == AgentEnd::Close && closed.is_ok() {
                            self.forget_unfinished(id)
                                .await
                                .map_err(|error| match error {
                                    ConversationError::Storage(error) => AgentError::Storage(error),
                                    ConversationError::Agent(error) => error,
                                    error => {
                                        AgentError::Storage(StorageError::Io(error.to_string()))
                                    }
                                })
                        } else {
                            closed
                        };
                        // Owned cleanup keeps its actual evidence writer until
                        // acknowledgement. Unowned reopening, or the durable
                        // deletion's explicit erasure handoff, can relinquish
                        // an attachment after physical confirmation alone.
                        if self.close_releases_owner(id, &closed, on_confirm, live.lease.cleanup())
                        {
                            // Closed for good: whatever it was doing ended
                            // with it, so a restart has nothing to resume.
                            let _ = live.join_attachment_owner().await;
                            if on_confirm != ConfirmedClose::HoldSlot {
                                self.release_slot(id, &slot).await;
                            }
                        } else if on_confirm == ConfirmedClose::ReleaseSlot {
                            if let Some(accounted) = live.lease.accounted() {
                                if !slot.asking_again.swap(true, Ordering::SeqCst) {
                                    self.stop_again_when_accounted(
                                        id.clone(),
                                        Arc::downgrade(&slot),
                                        accounted,
                                        (cause, end),
                                    );
                                }
                            }
                        }
                        closed
                    }
                    // One rule for a failed opening: while it may still hold
                    // what it launched, its stop cannot be confirmed.
                    Err(failed) if failed.holds => Err(AgentError::CleanupUncertain),
                    Err(failure) => {
                        slot.acquisition
                            .stop(self.inner.deletion_budgets.stop)
                            .await?;
                        if let Some(switch) = &failure.pending_diagnostic {
                            self.note_switch_failure(switch, &failure.cause)
                                .await
                                .map_err(|_| AgentError::CleanupUncertain)?;
                        }
                        if on_confirm != ConfirmedClose::HoldSlot {
                            self.release_slot(id, &slot).await;
                        }
                        Ok(())
                    }
                };
            }
            ready.await;
        }
    }

    /// Close `live`'s agent under its lease for `cause`, on a task of its
    /// own: a caller that stops waiting — a budget, a dropped request — does
    /// not stop the lease's end from being recorded, the close from being
    /// confirmed, or an interrupted lease from being accounted for later.
    /// The cleanup deadline is the stop budget, the one bound this gateway
    /// already gives a stop.
    async fn close_leased(
        &self,
        live: &Arc<LiveConversation>,
        cause: LeaseEndCause,
        actor: ActionContext,
        end: AgentEnd,
    ) -> Result<CloseOutcome, AgentError> {
        let live = live.clone();
        let deadline = self.inner.deletion_budgets.stop;
        tokio::spawn(async move {
            live.lease
                .close(&live.agent, cause, actor, deadline, end)
                .await
        })
        .await
        .unwrap_or(Err(AgentError::CleanupUncertain))
    }

    /// Ask a kept stop again when the environment can account for
    /// its lease (`docs/state/services/gateway/sandbox-lost-lease.md`). The
    /// slot stays kept, and the conversation closed, until that stop
    /// confirms. Nothing is asked once the slot is gone or holds another
    /// opening. The gateway asks, not the person whose stop was kept.
    fn stop_again_when_accounted(
        &self,
        id: ConversationId,
        slot: std::sync::Weak<Slot>,
        accounted: super::EnvironmentFuture<'static, ()>,
        by: (LeaseEndCause, AgentEnd),
    ) {
        let service = self.clone();
        tokio::spawn(async move {
            let mut accounted = accounted;
            for _ in 0..KEPT_SLOT_ASKS {
                loop {
                    tokio::select! {
                        () = &mut accounted => break,
                        () = service.retired() => return,
                        () = nessa_timer::clock::sleep(KEPT_SLOT_CHECK) => {
                            if slot.strong_count() == 0 {
                                return;
                            }
                        }
                    }
                }
                let Some(slot) = slot.upgrade() else {
                    return;
                };
                let current = service.inner.conversations.lock().await.get(&id).cloned();
                if !current.is_some_and(|current| Arc::ptr_eq(&current, &slot)) {
                    return;
                }
                let Ok(actor) = ActionContext::new(
                    "gateway",
                    "lease_accounted",
                    format!("accounted-{}", Uuid::new_v4()),
                ) else {
                    return;
                };
                let (cause, end) = by;
                let stopped = service
                    .stop_and_release(
                        &id,
                        slot.clone(),
                        &actor,
                        &McpAppInitiator::System,
                        cause,
                        end,
                    )
                    .await;
                let Err(stop) = stopped else {
                    tracing::info!(conversation_id = %id, "a kept stop confirmed once its environment accounted for the lease");
                    return;
                };
                tracing::warn!(conversation_id = %id, ?stop, "a stop asked again after its environment accounted for the lease did not confirm cleanup");
                let again = slot
                    .value
                    .get()
                    .and_then(|live| live.as_ref().ok())
                    .and_then(|live| live.lease.accounted());
                let Some(again) = again else {
                    return;
                };
                accounted = again;
                nessa_timer::clock::sleep(KEPT_SLOT_ASK_AGAIN).await;
            }
        });
    }

    /// Close the agent `slot` holds, which stopped itself and waits for that
    /// close, and let the slot go so the next resolve opens the conversation
    /// again. A close that cannot be confirmed keeps the slot, stopping, and
    /// the message that asked is refused as closed.
    async fn reopen_ended(&self, id: &ConversationId, slot: Arc<Slot>, reason: Reopen) {
        let Ok(actor) = ActionContext::new(
            "gateway",
            "agent_ended",
            format!("ended-{}", Uuid::new_v4()),
        ) else {
            return;
        };
        match reason {
            Reopen::Ended => {
                tracing::warn!(conversation_id = %id, "the agent stopped itself; closing it to open the conversation again")
            }
            Reopen::ReachMoved => {
                tracing::info!(conversation_id = %id, "the chat's MCP reach moved since its agent opened; closing it to open the conversation again")
            }
        }
        // What it owed stays owed: the agent opened next resumes it.
        if let Err(stop) = self
            .stop_and_release(
                id,
                slot,
                &actor,
                &McpAppInitiator::System,
                LeaseEndCause::Stopped,
                AgentEnd::Suspend,
            )
            .await
        {
            tracing::warn!(conversation_id = %id, ?stop, "an ended agent's close did not confirm cleanup");
        }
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

/// What a pending-mode close did with the agent and its uploads.
enum PendingClose {
    /// The close confirmed within the budget. `uploads` is this caller's
    /// release, done before the slot is let go.
    Closed {
        uploads: Result<(), ConversationError>,
    },
    /// The close did not confirm within the budget, or it failed. Over budget,
    /// or failed having confirmed the cleanup it could not record
    /// ([`let_go`]), the carry-on lets the uploads go and then releases the
    /// slot; the caller lets nothing go.
    Stopped(StopFailure),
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

/// Who answered an app's review: the caller of `conversation.answer`.
/// Who answered a review: `owner` when the answer came as this computer's
/// owner's, not a granted peer's.
fn answerer_of(actor: &ActionContext, owner: bool) -> Result<ReviewAnswerer, ConversationError> {
    Ok(ReviewAnswerer {
        principal_id: PrincipalId::new(actor.principal_id())
            .map_err(|_| ConversationError::InvalidInput)?,
        surface_id: actor.surface_id().to_owned(),
        request_id: actor.request_id().to_owned(),
        owner,
    })
}

fn answerer(caller: &ConversationCaller) -> ReviewAnswerer {
    ReviewAnswerer {
        principal_id: caller.principal_id.clone(),
        surface_id: caller.surface_id.clone(),
        request_id: caller.action_id.clone(),
        owner: false,
    }
}

/// An agent slot taken for one ask. Released on drop, however the ask ends,
/// and its release wakes deletions waiting for a slot
/// (`a_slot_freed_by_an_ask_that_panicked_still_wakes_those_waiting`).
struct AgentSlot {
    permit: Option<OwnedSemaphorePermit>,
    retries: Arc<DeletionRetries>,
}
impl Drop for AgentSlot {
    fn drop(&mut self) {
        // The slot is free before anybody is told it is.
        drop(self.permit.take());
        self.retries.slot_freed();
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

/// Run the worker, and if it ever ends by panicking, say so loudly and run
/// another after [`DELETION_RETRY_DELAY`] — with every waiting deletion due,
/// since a try it had claimed died with it — rather than leave deletions
/// piling up with nobody to carry them. Ends when the worker ends as told:
/// the service retired or gone.
async fn supervise_carrying_on(
    service: Weak<Inner>,
    retries: Arc<DeletionRetries>,
    retired: watch::Receiver<bool>,
) {
    let alive = service.clone();
    let worker_retries = retries.clone();
    let worker_retired = retired.clone();
    supervise(
        retries,
        retired,
        move || alive.strong_count() > 0,
        move || {
            carry_on(
                service.clone(),
                worker_retries.clone(),
                worker_retired.clone(),
            )
        },
    )
    .await;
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

/// The one worker that carries on deletions this run left unfinished for a
/// reason it can see change, by the same path everything finishes a deletion
/// by. It wakes when something may be due and tries each deletion that is:
/// one waiting for a slot when a slot freed, spending no try; one waiting for
/// a release — a stop or a lease — only when its own timer fires — [`DELETION_ATTEMPTS`] tries,
/// [`DELETION_RETRY_DELAY`] apart and growing — never on another deletion's
/// wake (`a_lease_wait_is_not_spent_by_slots_freeing`). A deletion some other
/// attempt holds is left to it. Anything else is left for the next start.
/// Holds nothing of the service while it waits, and ends when the service is
/// retired or gone (`the_worker_carrying_deletions_on_ends_with_retirement`).
async fn carry_on(
    service: Weak<Inner>,
    retries: Arc<DeletionRetries>,
    mut retired: watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            () = retries.woken() => {}
            _ = retired.wait_for(|retired| *retired) => return,
        }
        for claim in retries.claim_due() {
            if *retired.borrow() {
                return;
            }
            let Some(inner) = service.upgrade() else {
                return;
            };
            let answer = ConversationService { inner }
                .finish_deletion_in_background(&claim.id)
                .await;
            carried(&retries, &claim, answer);
        }
    }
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

fn live_turn(snapshot: &SessionSnapshot) -> LiveTurn {
    let Some(turn) = row_turn(snapshot) else {
        return LiveTurn::default();
    };
    let running_edge = turn
        .scheduling
        .last()
        .filter(|edge| turn.result.is_none() && edge.stage == InvocationStage::Running);
    let plan = turn
        .events
        .iter()
        .rev()
        .find_map(|event| match event.update() {
            ExecutionUpdate::Plan(plan) => Some(plan),
            _ => None,
        })
        .filter(|plan| !plan.is_empty())
        .map(|plan| ListedPlan {
            completed: plan.completed(),
            in_progress: plan.in_progress(),
            total: plan.total(),
        });
    LiveTurn {
        running: running_edge.is_some(),
        since_ms: running_edge.and_then(|edge| edge.at_ms),
        plan,
        questions: Vec::new(),
        initiator: asked_of(turn).map(str::to_owned),
    }
}

/// The one turn a list row describes: the turn running now, or else the
/// newest one admitted. A turn is an invocation that runs as its own
/// execution, a steering message dispatched on its own included; one
/// injected into another execution is part of that one, and a steering
/// message not yet placed is not a turn yet.
fn row_turn(snapshot: &SessionSnapshot) -> Option<&InvocationRecord> {
    let own = |record: &&InvocationRecord| {
        record
            .scheduling
            .iter()
            .all(|edge| edge.stage != InvocationStage::Injected)
            && record.scheduling.iter().any(|edge| {
                edge.kind == InvocationKind::Queued || edge.stage == InvocationStage::Running
            })
    };
    snapshot
        .invocations
        .iter()
        .filter(own)
        .find(|record| {
            record.result.is_none()
                && record
                    .scheduling
                    .last()
                    .is_some_and(|edge| edge.stage == InvocationStage::Running)
        })
        .or_else(|| snapshot.invocations.iter().rev().find(own))
}

/// What a turn that completed said last, as the saved session records it.
///
/// A reply that calls tools is several runs of text with the tool calls
/// between them, and a list previews the last run: what the agent said when it
/// finished, not what it said it was about to do. Only text is read, never a
/// thought, and no more of it than a preview could use.
fn completed_reply(snapshot: Option<&SessionSnapshot>, execution: &str) -> Option<String> {
    let record = snapshot?
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)?;
    if !matches!(record.result, Some(Ok(ExecutionOutcome::Completed))) {
        return None;
    }
    let mut reply = String::new();
    let mut after_tool = false;
    for event in &record.events {
        match event.update() {
            ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                if after_tool {
                    reply.clear();
                    after_tool = false;
                }
                let room = MAX_TEXT.saturating_sub(reply.len());
                reply.push_str(&clipped(chunk.as_str(), room));
            }
            ExecutionUpdate::Tool(_) => after_tool = true,
            _ => {}
        }
    }
    (!reply.is_empty()).then_some(reply)
}

struct ReleaseAnswer(std::sync::Mutex<Option<OwnedMutexGuard<()>>>);

impl AfterSaveCheck for ReleaseAnswer {
    fn after_save(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + '_>> {
        Box::pin(async move {
            drop(
                self.0
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            Ok(())
        })
    }

    fn provider_operation_started(&self) {}
}

/// Whether the saved session still has a turn that names images and has not
/// settled. Such a turn is dispatched when the agent next opens, and its images
/// are read then, so its conversation's files must outlive a close that did not
/// reach the agent. Without a snapshot nothing is known, which is not the same
/// as knowing there is nothing.
/// Whether a submission offers the agent the notes waiting for a turn: a
/// person's queued message not already admitted. It is offered whether or
/// not the conversation looks idle now; the agent decides that under the
/// lock that admits the turn, so a turn that ends in between cannot leave an
/// idle admission without the notes it should take.
/// Drops one grant's admission permit after the steer is saved, then
/// compares the live revision. A match keeps that second permit until the
/// provider operation starts. Drop releases it if `steer` never asks.
struct ConfirmSavedGrant {
    hold: std::sync::Mutex<Option<RevisionHold>>,
    grants: Arc<dyn ShareGrants>,
    id: ConversationId,
    receiver: String,
    revision: u64,
}

impl AfterSaveCheck for ConfirmSavedGrant {
    fn after_save<'a>(
        &'a self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async move {
            // The permit taken before the save. Released before the
            // compare, so a change that waited on the save can land and
            // this compare can see it. The std mutex is not held across
            // the compare.
            drop(
                self.hold
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            match self
                .grants
                .hold_revision(&self.id, &self.receiver, self.revision)
                .await
            {
                Ok(again) => {
                    *self
                        .hold
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(again);
                    Ok(())
                }
                Err(ConversationError::Revoked) => Err(AfterSaveRefusal::Refused),
                Err(_) => Err(AfterSaveRefusal::Unavailable),
            }
        })
    }

    fn provider_operation_started(&self) {
        drop(
            self.hold
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take(),
        );
    }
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

mod activity;
mod event_read;
mod handoffs;
mod host_notes;
mod identity;
mod notes;
mod parking;
mod raised_access;
pub(crate) mod transcript;
use parking::ParkWhen;
mod artifact_changes;
mod library_places;
mod resumption;
mod sandboxes;
pub use activity::{Drain, GatewayActivity};
pub use artifact_changes::{ArtifactChatRow, ArtifactChatsPage};
pub use event_read::{
    event_error_code, project_events, validate_event_cursor, ConversationEventError, EventProgress,
    ThreadEvent,
};
pub use library_places::{library_place, FoldersPage, LibraryChange, NewArtifact};
pub use resumption::{FailureBackoff, FailureRetry};

mod app_calls;
pub use app_calls::{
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
