//! Authenticated commands resolve one shared Agent owner per conversation.
//! Service -> metadata_target -> metadata repository.
//! Shared Agent -> SDK session storage/provider.
//! Service::create_command -> SDK CreationCoordinator -> request control lease;
//! service/creation keeps current target deletion and the existing admission guard.
//! Service -> ConversationSummaries: what a list shows about each conversation,
//! written when a message is accepted and when a turn completes.
//! Service -> ConversationListing: one caller's conversations with their
//! summaries, read without opening any of them and without reading anybody
//! else's; the store that keeps both answers it in one question.
//! `ConversationCatalogue` reads the same metadata for a linked receiver in
//! finite creation-key pages. It owns no second copy of metadata or progress.
//! A bounded replacement projection reads independently committed SDK records;
//! EventProgress correlates semantic reader replies with their start/prior
//! checkpoint before consumers project events or retain cursor evidence.
//! broadcast observations only prompt refresh and may supply local activity.
//! Service -> ConversationAttachments: a message may refer only to images this
//! conversation uploaded, and closing the conversation lets them go.
//! Passive read admission -> current auth, durable receiver binding, then
//! metadata_target -> ownership repository. Product review notices receive its
//! ConversationMetadataReader, which exposes checked loads without the repository.
//! It refuses another target before
//! ownership, grant/source or selection is consumed. It never opens an Agent.
//! SelectReviewNotice owns checked metadata -> current recipient -> Cedar ->
//! ReviewNoticeAuditor -> ReviewNoticeAudit. Only durable acknowledgement returns
//! an opaque AuditedReviewSelection. Product owns whole-candidate revalidation
//! and UI admission; it does not reconstruct policy evidence. Composition closes
//! the auditor's admission and observes its drain in ShutdownReport; that drain
//! spans pre-policy selection and independently transferred acknowledgement.
//! `record_read` admits each physical head or page against fresh authority
//! before resolving SDK identity or opening a source.
//! Service -> ConversationFileLinkAudit: a message may also point at files on
//! this machine by path. Nothing is uploaded and nothing is held for those, so
//! what is recorded is who pointed the agent at them.
//! Model and approval choices come from the configured binding through
//! `ConversationAgents`. A mode change is serialized with turn admission:
//! repository intent -> attached Agent verification (or deferred cold choice)
//! -> ConversationModeAudit -> atomic repository result. Uncertain application
//! retires the old session and restores the last committed choice before a turn.
//! Before a model request becomes applied, `service/scheduled_messages` records
//! its causal usage-limit invalidation through `ScheduledMessageStore`. The
//! request receipt prevents a retry from invalidating a later blocked turn.
//! A retirement, or a close while a mode change is pending, whose stop runs past
//! its budget carries on until that slot is released
//! (`a_mode_retirement_past_its_budget_lets_the_agent_go`,
//! `a_pending_mode_close_past_its_budget_lets_the_agent_go`). The pending close
//! lets its uploads go before the slot
//! (`a_pending_mode_close_past_its_budget_lets_the_uploads_go_before_the_slot`).
//! Opening waits out
//! the stopped agent's history lease for at most `history_lease`
//! (`a_read_right_after_a_persons_close_is_not_busy`).
//! Archive and delete: archiving is a flag in the summary, written as a
//! person's decision and so failing visibly. Deleting runs in one order —
//! authorize, fence (a tombstone in the repository, under the creation lock),
//! stop the live agent, read the provider session from the history, ask the
//! agent to delete its own record of it (ProviderSessionErasers, the one
//! authority over which agent is asked; each agent's binding says what its
//! answer means), record (ConversationDeletionAudit), erase (uploads, the SDK
//! history under the delete's own lease, the summary), and mark the tombstone
//! erased — and audit stores are not touched
//! (`deleting_on_the_local_stores_erases_what_it_owns_and_leaves_every_audit_record`):
//!
//! ```text
//!   delete ─▶ repository.record_deletion ─▶ FenceCapture::capture
//!                                              │ the fence stays if this is refused
//!                                              ▼
//!                                          stop_slot ─▶ SessionStorage::open_existing
//!                                                           │ (read provider session)
//!                          ProviderSessionErasers ◀─────────┘
//!                                   │ settled
//!                                   ▼
//!                       ConversationDeletionAudit
//!                                   │ acknowledged
//!                                   ▼
//!   attachments.release ─ lease.erase ─ summaries.erase ─ schedule scrub ─ tombstone erased
//! ```
//!
//! Arrows are the order of calls. Uploads are released even when the record
//! is not acknowledged; the history and summary are erased only once it is.
//! The tombstone keeps what was read from the history and what became of the
//! agent's record, so a deletion that stops short — or is interrupted by the
//! gateway exiting — is carried on by a repeated delete, or by
//! `finish_deletions`, which composition runs in the background each time the
//! gateway starts. What it keeps is done once: the history is read once and
//! the agent asked until one answer settles it
//! (`a_tombstone_keeps_the_first_decision_and_reads_its_history_once`,
//! `the_agent_is_not_asked_while_the_history_is_leased_elsewhere`). The rest —
//! the deletion record, releasing uploads, erasing history and summary, and
//! blanking a scheduled continuation's prompt — is
//! repeated on each try until the tombstone is marked erased, and each is
//! idempotent: the record is acknowledged again, not written twice
//! (`a_repeated_deletion_is_acknowledged_and_a_contradicting_one_fails_closed`),
//! and erasing what is gone succeeds (`erasing_a_session_that_was_never_saved_succeeds`).
//! Once marked erased nothing is attempted again
//! (`an_unfinished_deletion_is_finished_and_recorded_when_the_gateway_starts`).
//! A deletion left unfinished for a reason the running gateway can see change
//! — every agent slot taken, the history's lease still held — is carried on
//! by that gateway, through the same finish, without waiting for a restart
//! (`a_delete_turned_away_for_want_of_an_agent_slot_is_finished_once_one_frees`).
//! Deletes of one conversation, and summary writes of one conversation, are
//! serialized per conversation (`ConversationRecords`), and a delete that waits
//! behind another attempt answers from its tombstone without one of its own.
//!
//! An MCP App's calls (#348), and its messages and model context (#390), are
//! the service's too (`service/app_calls.rs`, `docs/design/mcp-app-calls.md`):
//! each conversation's apps — their reviews, the contexts they give the
//! model with the one lock their updates take, and the lock nothing is
//! opened, held or issued past once a mount is released or the conversation
//! ended — are `app_reviews.rs`, and the ports the calls go through
//! `mcp_apps.rs`, among them `DroppedContexts`, where the apps report each
//! context they drop as they drop it. An app's message is a submission like the person's
//! (`service.rs`, `submit_as`), which decides under the submission lock
//! whether it may go and which held contexts it carries.
//!
//! Every run of a conversation's agent is under an execution lease (ADR 252),
//! recorded in its SDK stream; not the history lease above, which only
//! serializes who writes the stream. `environment.rs` is the one port below
//! the Agent, at the provider seam, and the infrastructure's in-process
//! adapter its only implementation. Opening a slot asks for the lease,
//! prepares the Agent behind the lease's fence, and records the lease before
//! the first turn; a refusal closes the Agent and fails the opening. Ending
//! the run records why first, closes the fence's events, and records how
//! cleanup went or that it was interrupted:
//!
//! ```text
//!   start_slot ─▶ open_lease ─▶ Environment::open ─▶ LeaseFence ─▶ Agent::prepare
//!                                                                     │
//!   issue: account for an earlier lease ─▶ record Issued or Refused ◀─┘
//!   close/stop ─▶ LiveLease::close ─▶ Ending ─▶ Agent::close ─▶ Ended | Interrupted
//! ```
//!
//! No surface, product method or view names the port; only composition picks
//! the adapter.
pub mod agent_profiles;
mod app_reviews;
pub mod model_accounts;
mod team_models;
mod team_turn;
pub use team_models::{PaidModel, TeamModel, TeamModels};
pub use team_turn::{
    FactsError, StampRefusal, StartRefusal, TeamTurnFacts, TeamTurnStart, TurnBy, TurnPriceStamp,
};
mod audit_records;
mod callers_run;
mod change_watch;
mod stop_fault;
/// The room an app's review takes of a view, which the schema states too.
#[cfg(any(test, feature = "test-support"))]
pub use app_reviews::MAX_APP_REVIEW_BYTES;
pub use audit_records::audit_records;
pub use change_watch::WatchRecords;
mod catalogue;
pub mod catalogue_watch;
pub use catalogue_watch::{CatalogueChangeWatch, CatalogueWatchState, WatchCatalogue};
mod access_policy;
mod agent_pages;
mod agent_tools;
pub use agent_tools::{
    derived_id, AgentToolAudit, AgentToolAuditRecord, AgentToolRequest, AgentToolSource,
    MAX_AGENT_TOOL_ADMISSIONS, MAX_EVENT_READERS,
};
mod app_call_policy;
mod app_tools;
pub(crate) use app_tools::is_app_tool;
pub use app_tools::{
    AppHoldings, CHANGE_WORKFLOWS_TOOL, LIST_RECORDS_TOOL, READ_MACHINES_TOOL, READ_RECORD_TOOL,
    READ_WORKFLOWS_TOOL, USE_MACHINES_TOOL, WRITE_RECORD_TOOL,
};
mod browser_policy;
mod browser_reads;
pub(crate) use browser_reads::{
    answer_word, audit_record, audited_answerer, remember_browser_site, with_asked, RuleScope,
};
pub use browser_reads::{
    perform_browser_tool, AuditedAnswerer, AuditedBasis, BrowserAnswer, BrowserAnswered,
    BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, BrowserCardAnswer, BrowserFailed,
    BrowserPorts, BrowserReadBridge, BrowserReadReview, BrowserTurn, CardAnswerer, ChatAccessNow,
    ReadReviewShown, ReviewChoice,
};
mod connector_use_audit;
pub use connector_use_audit::{ConnectorUseAudit, ConnectorUseAuditRecord};
mod catalogue_read;
mod changes_audit;
mod companions;
pub use changes_audit::{ChangesAudit, ChangesAuditRecord};
pub(crate) use companions::Companions;
pub use companions::{
    Companion, CompanionError, CompanionKey, CompanionOwner, CompanionViews, CompanionWords,
    CompanionsFull, KeptCompanion, LentToolNames, MAX_COMPANIONS,
};
mod drive_tools;
mod environment;
mod error;
mod error_code;
mod error_timing;
#[cfg(unix)]
mod launched_deletions;
mod live_changes;
mod refusal_causes;
#[cfg(unix)]
pub use launched_deletions::LaunchedDeletions;
mod mcp_apps;
mod metadata_target;
mod setup_steps;
pub use metadata_target::load_conversation;
mod agent_switches;
mod model_changes;
mod owner_phone_policy;
pub use metadata_target::ConversationMetadataReader;
pub use ports::{
    Catalogue, ConversationAdmissionSnapshot, ConversationAdmissionToken, ReviewNoticeClaim,
};
#[cfg(any(test, feature = "contract-tests"))]
pub mod contract_tests;
mod passive_read;
mod permission_rules;
#[cfg(any(test, feature = "contract-tests"))]
pub mod stand_ins;
pub use passive_read::AdmittedCatalogueRead;
mod local_team;
mod org_sandbox;
pub use local_team::LocalTeamRuns;
mod other_machines;
mod placement;
pub use org_sandbox::{
    OrgSandboxes, SandboxFuture, SandboxOpen, SandboxPhase, SandboxResetError, SandboxRun,
    SandboxView,
};
mod ports;
mod publish_file;
pub use publish_file::{
    artifact_kind, media_type_for, ArtifactKind, FileChunks, FolderFile, FolderFileRefusal,
    FolderFiles, FolderPath, PublishFuture,
};
mod provider_sessions;
mod record_read;
mod retries;
mod review_notice_audit;
pub(crate) mod turn_telemetry;
pub use review_notice_audit::{
    ReviewNoticeAudit, ReviewNoticeAuditCause, ReviewNoticeAuditFailure, ReviewNoticeAuditRecord,
    ReviewNoticeAuditor, ReviewNoticeClock, ReviewNoticeSleep,
};
mod review_notice_selection;
pub use review_notice_selection::{AuditedReviewSelection, SelectReviewNotice};
mod service;
#[cfg(unix)]
pub(crate) use service::reading::transcript;
mod settings_audit;
mod signed_in;
pub use settings_audit::{
    HomeAt, SettingsAudit, SettingsAuditRecord, SettingsChange, SettingsOutcome,
};
mod session_key;
mod source_permits;
pub use source_permits::{SourcePermit, SourcePermits};
mod resource_shares;
mod share_grants;
mod tool_policy;
mod usage_limit_policy;
mod window_control_audit;
pub use window_control_audit::{
    WindowControlAudit, WindowControlAuditRecord, WindowControlOutcome, WindowControlVia,
};
mod workspace_windows;
pub use crate::domain::ReceiverBinding;
pub use access_policy::{
    setting_change, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, AskedOf, AutoPickFact, CompanionOf, ConnectorFact,
    ConversationAccessPolicyEvaluator, EgressAsk, ExplainAdmission, ExplainFact,
    GrantedConversationRead, HelperSettleFact, OwnerAccess, PairedAccess, PairedParty,
    PairedRefusal, ProfileFact, RequestShape, RuleChangeActor, RuleChangeFact, RuleChangeOp,
    SandboxEgressPolicyEvaluator, SettleFact, ShareTarget, ThreadAccess, VoiceSettleFact,
    EXPLAIN_WINDOW_MS,
};
pub use catalogue::{
    CatalogueDescriptor, CatalogueEntryAccess, CatalogueEntryAdmission, CatalogueEntryAnswer,
    CatalogueHead, CatalogueKey, CataloguePage, CataloguePageRequest, CatalogueValue,
    ConversationCatalogue,
};
pub use catalogue_read::{
    CatalogueReadError, CatalogueReadFuture, CatalogueReadOperation, CatalogueReadResponse,
    CatalogueReadSource, CatalogueReadValue, ReadCatalogue,
};
pub use drive_tools::{helper_refusal, helper_tool_call};
pub use environment::{Environment, EnvironmentFuture, HeldSource, HeldSourceFailure};
pub use owner_phone_policy::{
    AdmitOwnerPhoneReader, OwnerPhoneDecision, OwnerPhoneOperation, OwnerPhonePolicyEvaluator,
    OwnerPhonePolicyFacts, OwnerPhoneReader, OwnerPhoneReceiverAuthority,
};
pub use workspace_windows::{
    CommandRefusal, FocusedConversation, WindowFocus, WindowFocusHold, WindowSlot,
    WorkspaceWindows, MAX_WINDOW_COMMANDS,
};
// Input resolution holds a lease on every host, independently of composition.
pub use environment::LeaseHold;
pub use environment::{
    EnvironmentDeclaration, EnvironmentLease, GrantedTerms, LeaseRelease, LeaseScope,
};
pub use error::{
    ConversationError, DeletionFailures, LibraryRefusal, RuleBasisRefusal, StopFailure,
};
pub use error_code::{agent_exit, error_code};
pub use error_timing::comes_before_the_work;
pub use live_changes::{LiveChangePublisher, LiveChanges};
pub use mcp_apps::{
    ContextDrop, DroppedContexts, HeldResource, McpAppAsk, McpAppAudit, McpAppAuditPhase,
    McpAppAuditRecord, McpAppError, McpAppFailure, McpAppFuture, McpAppInitiator, McpAppOutcome,
    McpAppPorts, McpAppRef, McpAppWithdrawal, McpApps, ResourceTickets, TicketEnd, TicketRefusal,
    TrustNotKept, TrustedApps, MAX_HELD_RESOURCE_BYTES, MAX_HELD_TICKETS,
    RESOURCE_TICKET_LIFETIME_MS,
};
pub use nessa_agent_engine::handles::{ReviewError, SendError};
pub use passive_read::access_refusal;
pub use passive_read::{AdmitPassiveRead, PassiveRead, PassiveReadGrants, ReceiverAuthority};
pub use refusal_causes::{refusal_causes, trace_refusal_causes};
pub use setup_steps::{Sending as SetupSending, SetupEnd, SetupOpening, SetupStep, SetupSteps};
pub use stop_fault::{StopCause, StopFault};
// Composed only by the Unix gateway (`composition/local_auth.rs`).
pub use app_call_policy::{
    admit_app_question, message_skips_review, AppCallPolicyEvaluator, AppQuestion,
    UnreviewedMessage,
};
pub use browser_policy::{
    open_browser_bridge, recheck_browser_send, BridgeRefusal, BrowserDecision, BrowserFacts,
    BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview, BrowserSend, BrowserUse,
    OpenBrowserBridge,
};
pub use other_machines::{AskForPlace, OtherMachines, PlaceRefused, PlacedThread};
pub use placement::{ConversationPlaces, Environments, PlacementError, SandboxEnvironments};
#[cfg(unix)]
pub(crate) use service::tools::browser_act::{site_host, BrowserRequest};
pub use service::tools::browser_act::{
    BrowserAgentFeed, BrowserAgentSignal, EffectLink, EffectLinkFault,
};
// For the paired environment adapter, which lives with the Unix-only SSH one.
pub use agent_pages::{
    AgentPages, AgentPublish, AgentPublished, NotPublished, PageAccessAsk, ReadyToPublish,
    PUBLISH_PAGE_TOOL,
};
pub use agent_switches::{
    ConversationAgentSwitch, ConversationAgentSwitchState, SelectionRecord, SwitchAuditPhase,
    SwitchOrigin,
};
pub use app_reviews::ReviewAnswerer;
pub use drive_tools::MAX_ADMITTED_POLICIES;
pub use drive_tools::{DriveAuthority, DriveToolAudit, DriveToolAuditRecord, DriveTools};
pub use model_changes::{
    ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState,
    ConversationModelSelection, ModelRecovery,
};
pub use nessa_conversation_core::decision_helper::EasyChoices;
pub use nessa_conversation_core::decision_voice_lease;
pub use nessa_conversation_core::selection::Cause as SwitchFailureCause;
pub use permission_rules::{
    rule_principal, ListedPermissionRule, PermissionRuleCatalog, PermissionRulePolicyEvaluator,
    PermissionRuleUnavailable, PublishedReview, RememberedRules, ReviewBoard, RuleCatalogError,
    RuleChange, RulePrincipal, RuleSettlement, RuleSubject, StoredPermissionRule,
    MAX_WAITING_REVIEWS,
};
pub use ports::{
    can_show_anyway, AnswerAttempt, AttachmentRelease, AttachmentReleaseCause, ChangeCursor,
    Changed, ChangedConversations, ConversationAttachments, ConversationCreation,
    ConversationCreationAudit, ConversationCreationAuditRecord, ConversationCreationCause,
    ConversationCreationDisposition, ConversationCreations, ConversationDeletionAudit,
    ConversationDeletionAuditRecord, ConversationDeletionCause, ConversationFileLinkAudit,
    ConversationFileLinkAuditRecord, ConversationFileLinkCause, ConversationFileLinkState,
    ConversationFuture, ConversationListing, ConversationModeApplication, ConversationModeAudit,
    ConversationModeAuditPhase, ConversationModeRequest, ConversationModeRequestState,
    ConversationOwnershipState, ConversationRepository, ConversationSummaries, CreationCount,
    DecisionChangeRecord, DecisionLogPage, DecisionsRead, DueScreeningAsk, HeldRange,
    HeldRangeError, HelperConversationBinding, HelperNoteRulePointer, HelperNoteWrite,
    HelperSettingsChange, HelperSettingsFlags, HelperSettingsKey, HelperTurnKind,
    ListedConversation, ListedConversations, ObservationCursor, ObservedConversations,
    OwedHelperTurn, OwedHelperTurns, OwnerTransfer, ProjectRuleWrite, ProjectRuleWriteOutcome,
    ReopenReturnedAsk, RuleQuestionResolution, RuntimeReadiness, SentFrom, SettledChoice,
    StoredDecisionLogRow, StoredHelperNote, StoredHelperNotes, StoredHelperQueue,
    StoredHelperSettings, StoredProjectRule, StoredProjectRuleHistoryEntry,
    StoredProjectRuleProposal, StoredRuleQuestion, StoredRuleSource, SubmittedArtifact,
    SubmittedFile, SubmittedImage, SubmittedMessage, SubmittedPersonWords, SubmittedUpload,
    SurfaceCause, SurfaceScreeningUpdate, UnfinishedDeletions, UnfinishedMark, UnfinishedTurns,
    VoiceLeaseAuthority, WaitingAutoPick, WaitingPersonAsk,
};
pub use ports::{ConversationTurnOriginAudit, ConversationTurnOriginAuditRecord};
pub use ports::{
    NamedFileFound, NamedFileNudgeAudit, NamedFileNudgeAuditRecord, NamedFileNudgeDecision,
    NAMED_FILE_NUDGE_SURFACE,
};
pub use provider_sessions::{
    ProviderSessionEraser, ProviderSessionErasers, ProviderSessionHandler,
};
pub use record_read::{
    PrincipalRecordReadSource, PrincipalRecordScope, ReadRecords, RecordHead, RecordReadError,
    RecordReadFuture, RecordReadLease, RecordReadOperation, RecordReadResponse, RecordReadSource,
    RecordReadValue, DISCOVERY_STEPS_PER_READ, READ_WORK_BUDGET,
};
pub use resource_shares::{
    AgentBilling, AgentBillings, HeldOrgLink, IssueShareAdmission, OrgLinkShares, OrgLinkStore,
    OrgQualifiedShareSubject, ReceivedCursor, ResourceShare, ResourceShareChange,
    ResourceShareReceipt, ResourceShareTransition, ResourceShares, ShareAnswer, ShareAsk,
    SharedTarget, MAX_RECEIVED_PAGE, MAX_RESOURCE_SHARES,
};
pub use service::ObservationPage;
pub use service::TurnOutcomeWrite;
pub use service::{
    artifact_view, library_place, AppArtifactSave, Arrival, ArtifactAdmission, ArtifactChatRow,
    ArtifactChatsPage, ArtifactIndexEntry, ArtifactListing, ArtifactReach, ArtifactRevise,
    EditArtifactError, FoldersPage, LibraryChange, NewArtifact, PlanWriteError, PublishFileError,
    PublishOver, PublishedFileAnswer, MAX_APP_ARTIFACT_BYTES, MAX_DOCUMENT_BYTES, PUBLISH_READ,
};
pub use service::{
    cut_decision_reason, fold_overview, is_against_recommendation, DecisionAgentGuess,
    DecisionDayBucket, DecisionExplainOutcome, DecisionLogEntry, DecisionLogPageResult,
    DecisionOverview, DecisionOverviewTotals, DecisionProjectSummary, DecisionRecentActor,
    DecisionRecentRow, DecisionRuleQuestionView, ProjectOverviewMeta, MAX_DECISION_TAUGHT_BYTES,
    MAX_LOG_LIMIT, MAX_OVERVIEW_PROJECTS, MAX_OVERVIEW_RECENT, OVERVIEW_DAYS,
};
pub use service::{
    event_error_code, project_events, validate_event_cursor, ConversationEventError, EventProgress,
    ThreadEvent,
};
pub use service::{
    format_stale_rule_basis, DecisionExplainedEvent, DecisionHelperHook, DecisionScreenInput,
    DecisionScreenOutcome, HelperNotesEditInput, HelperProposeRuleInput, ProjectRuleProposalView,
    ProjectRulesRead, RuleChangeNotice, RuleChangeOutcome, RuleChangeRequest, RuleConfirmedEvent,
    DECISION_SCREEN_TOOL, HELPER_LIST_PROJECT_ARTIFACTS_TOOL, HELPER_NOTES_EDIT_TOOL,
    HELPER_PROPOSE_RULE_TOOL, HELPER_READ_CHAT_TOOL, HELPER_READ_PROJECT_ARTIFACT_TOOL,
    HELPER_READ_PROJECT_CONTEXT_TOOL, MAX_CHAT_READ_TURNS, PROJECT_RULES_TOOL,
    RULE_QUESTION_CONFIRM_LABEL, RULE_QUESTION_DECLINE_LABEL, RULE_QUESTION_ONCE_LABEL,
};
pub use service::{
    AccessRequestOutcome, ChainEnd, Device, ProjectThread, ProjectThreads, ProjectThreadsAsked,
    ThreadStart, TurnChain, TurnOrigin, TurnReading, ACCESS_ABOVE_CALLER, ASK_OWNER_TOOL,
    EDIT_ARTIFACT_TOOL, EVENT_SURFACE_PREFIX, LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL,
    LIST_THREADS_TOOL, MAX_EARLIER_TURNS, MAX_PROJECT_THREADS, MAX_TURN_HOPS,
    MOST_TURNS_WITHOUT_PERSON, OWN_WORDS_ONLY, PLACE_REFUSED, POST_MESSAGE_TOOL, PUBLISH_FILE_TOOL,
    READ_ARTIFACT_TOOL, READ_CHANGES_TOOL, READ_TURN_TOOL, REPLY_TO_ARTIFACT_COMMENT_TOOL,
    REQUEST_ACCESS_TOOL, SET_CHANGE_GUIDE_TOOL, UPDATE_PLAN_TOOL, WAITS_FOR_PERSON,
    WORKFLOW_SURFACE_PREFIX,
};
pub use service::{
    AgentBrief, AgentPlace, AwaitedTurn, ChannelError, ChannelFolders, ChannelListing,
    ChannelStore, ChannelWork, ChannelWorkStore, ChannelWorkStores, Continuation,
    ConversationAgent, ConversationAgentFuture, ConversationAgentSource, ConversationAgents,
    ConversationCaller, ConversationDeletionBudgets, ConversationDependencies, ConversationLimits,
    ConversationService, CopyRefusal, DeletionsLeft, Drain, FailureBackoff, FailureRetry,
    FolderPack, FolderRefusal, GatewayActivity, HistoryGeneration, HomeBoxHold, HomeBoxes,
    HostNoteError, HostNoteGate, HostNoteVerdicts, McpAppCall, McpAppContextUpdate, McpAppMessage,
    McpAppRead, McpAppResource, NotLeft, OwnerTransferred, PendingReport, PersonMessage,
    PinnedStart, PlaceWrite, PlacedChannel, PlanToken, PreferenceCommandOutcome,
    PreferenceCommandReceipt, PreferenceReading, PreferenceUpdate, ProjectNoticeStore,
    QuestionChoiceInput, ReadOpening, ReconcileRetry, RecordedPreference, ReplyStyleStore,
    ReportRegistration, RequestedAgent, RequestedConversation, ScheduleActor, ScheduleDraft,
    ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage, ScheduledMessageStore,
    SeedChunk, SeedState, SelectionChange, SelectionRequest, StartableAgents, StepAgentStore,
    SubmissionMode, ThreadReport, ThreadReportStore, ThreadTurn, TransferredWork, TurnStanding,
    UnsettledEnable, UsageLimitSnapshot, WaitingNotice, MAX_APP_CALLS, MAX_LISTED_CONVERSATIONS,
    MAX_RESOURCE_META_BYTES,
};
pub use service::{
    ArtifactCommentsView, ArtifactRepliesView, ArtifactRow, ArtifactText, ArtifactsPage,
    CommentAnswer, CommentAsk, CommentReader, LibraryAsk, LibraryCursor, LibraryPage, LibraryReach,
    LibraryRow, LibrarySort, ReadArtifactError, ShownThread, LIBRARY_APPS, LIBRARY_FACETS,
    LIBRARY_KINDS_ARTIFACTS, LIBRARY_KINDS_CHATS, LIBRARY_SCAN_BUDGET, OPENED_MARK_FORWARD_MS,
    OWNER_ARTIFACT_READ, SHARE_READ,
};
pub use service::{ChangePage, ListChange, ListChanges, ListScope};
pub use service::{ChangesFailure, ConversationChanges};
pub use service::{CommandStanding, LinkOrgError, SharedRefusal, SharedUse, SharedWork};
pub use service::{ConversationFolder, TerminalOrigin, TerminalPlace};
pub use service::{
    ConversationProfiles, ListedConnector, ListedProfile, ProfileTarget, RegistryApplied,
    RegistryCaller, TeamRegistryError,
};
pub use service::{DecisionForCall, VoiceRead, VoiceReadAnswer, VoiceReadFailure};
pub use service::{
    DirectoryToolAnswer, DirectoryToolRequest, FolderGrantError, FolderUser,
    MAX_DIRECTORY_LIST_ENTRIES, MAX_DIRECTORY_READ_BYTES, MAX_DIRECTORY_WRITE_BYTES,
};
pub use service::{ExportAdmission, ExportHoldFailure, OpenPreparation, FENCE_LEASE_MS};
pub use service::{
    PaneConversation, WindowControlError, WindowControlled, WindowReading, WindowTarget,
    WINDOW_ANSWER_TIMEOUT,
};
pub use service::{PrincipalActivity, PrincipalAdmission, PrincipalUsage, Unfenced};
pub use service::{SharedChats, MAX_SHARED_CHATS};
pub use service::{SubmissionSettled, SubmittedCommand, CREATE_STEP};
#[cfg(test)]
pub(crate) use service::{MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS};
pub use session_key::conversation_session;
pub use share_grants::{
    binding_of, note_candidates, paired_facts, paired_owner_may, GrantHeld, GrantLogEntry,
    GrantLogPlace, GrantLogRead, GrantUse, GrantedShare, HeldGrant, Reader, ResourceKind,
    RevisionHold, ShareConversation, ShareGrant, ShareGrantChange, ShareGrantList,
    ShareGrantReceipt, ShareGrantTransition, ShareGrants, GRANT_LOG_RETAINED,
    MAX_DRIVE_GRANTS_PER_CONVERSATION, MAX_POLICY_REVISION, MAX_SHARE_GRANTS_PER_CONVERSATION,
};
mod sign_in_reports;
pub use sign_in_reports::{AgentSignInReports, TurnSignIn};
pub use tool_policy::{ToolDecision, ToolInitiator, ToolPolicyEvaluator, ToolPolicyUnavailable};
pub use usage_limit_policy::{
    UsageLimitPreferenceDecision, UsageLimitPreferenceFacts, UsageLimitPreferenceGrant,
    UsageLimitPreferencePolicyEvaluator,
};

#[cfg(test)]
#[path = "../../tests/conversation/application.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/conversation/projection.rs"]
mod projection_tests;

#[cfg(test)]
#[path = "../../tests/conversation/reorder.rs"]
mod reorder_tests;

#[cfg(test)]
#[path = "../../tests/conversation/attachments.rs"]
mod attachment_tests;

#[cfg(test)]
#[path = "../../tests/conversation/linked_files.rs"]
mod linked_file_tests;

#[cfg(test)]
#[path = "../../tests/conversation/turn_origin_records.rs"]
mod turn_origin_record_tests;

#[cfg(test)]
#[path = "../../tests/conversation/listing.rs"]
mod listing_tests;

#[cfg(test)]
#[path = "../../tests/conversation/local_golden.rs"]
mod local_golden_tests;

#[cfg(test)]
#[path = "../../tests/conversation/leases.rs"]
mod lease_tests;

mod input_files;
pub use input_files::{ConversationInputFiles, InputFileDelivery};
pub use input_files::{InputFileAudit, InputFileStage};
#[cfg(any(unix, test, feature = "test-support"))]
pub use input_files::{LocalInputFile, LocalInputFilePlacement};
pub mod background_tasks;

pub mod answer_pages;
mod linked_folders;
pub(crate) use linked_folders::{carry_out, fit_one_list};
pub use linked_folders::{
    inside, is_link_of, link_of, Asked, FarFolders, FolderAsk, FolderAskEnd, FolderAsks,
    FolderRequest, LinkedFolder, FOLDER_ASK_WAIT, LINKED_FOLDER_TOOL, MAX_FOLDER_ANSWER_BYTES,
    MAX_FOLDER_REQUEST_BYTES, MAX_FOLDER_WHY_CHARS, NOT_AWAY,
};
mod directory_grants;
pub use directory_grants::{
    Decided, DirectoryAccess, DirectoryAnswerer, DirectoryApproval, DirectoryCall, DirectoryChange,
    DirectoryCommand, DirectoryDecisionRecord, DirectoryDenialReason, DirectoryEntry,
    DirectoryFiles, DirectoryGrantStore, DirectoryOperation, DirectoryPolicyAnswer,
    DirectoryPolicyError, DirectoryPolicyEvaluator, DirectoryStoreError, DirectoryTarget,
    WalkRefusal, WalkedPath, MAX_PENDING_DIRECTORY_RECORDS,
};
