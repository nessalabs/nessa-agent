pub mod agent_profiles;
mod app_reviews;
#[cfg(any(test, feature = "test-support"))]
pub use app_reviews::{AppReviews, ReviewAnswer, ALLOW, DENY};
pub mod model_accounts;
mod team_models;
mod team_turn;
pub use team_models::{PaidModel, TeamModel, TeamModels};
pub use team_turn::{
    FactsError, StampRefusal, StartRefusal, TeamTurnFacts, TeamTurnStart, TurnBy, TurnPriceStamp,
};
mod audit_records;
mod call_reach;
mod callers_run;
mod change_watch;
mod stop_fault;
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
    answer_word, audit_record, audited_answerer, remember_browser_site, RuleScope,
};
pub use browser_reads::{
    perform_browser_tool, with_asked, AuditedAnswerer, AuditedBasis, BrowserAnswer,
    BrowserAnswered, BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, BrowserCardAnswer,
    BrowserFailed, BrowserPorts, BrowserReadBridge, BrowserReadReview, BrowserTurn, CardAnswerer,
    ChatAccessNow, ReadReviewShown, ReviewChoice,
};
mod connector_use_audit;
pub use connector_use_audit::{ConnectorUseAudit, ConnectorUseAuditRecord};
mod catalogue_read;
mod changes_audit;
mod chat_services;
mod companions;
pub use changes_audit::{ChangesAudit, ChangesAuditRecord};
pub use chat_services::{ChatServices, Still, StillFuture, SERVICES_VIEW};
pub(crate) use companions::Companions;
pub use companions::{
    Companion, CompanionError, CompanionKey, CompanionOwner, CompanionViews, CompanionWords,
    CompanionsFull, KeptCompanion, LendsEverywhere, LentToolNames, PlacedCompanion, SetterSignIn,
    MAX_COMPANIONS, MOST_BESIDE,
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
mod chat_setups;
mod other_machines;
mod placement;
mod working_copies;
pub use org_sandbox::{
    OrgSandboxes, SandboxFuture, SandboxOpen, SandboxPhase, SandboxResetError, SandboxRun,
    SandboxView,
};
mod ports;
mod saved_start;
pub use saved_start::{
    AskedStart, AskedVersion, ChosenStart, ExactVersion, SavedStart, SavedStartProblem,
    SavedStarts, ToldStart,
};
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
    ReviewNoticeAuditor,
};
mod review_notice_selection;
pub use review_notice_selection::{AuditedReviewSelection, SelectReviewNotice};
mod service;
#[cfg(unix)]
pub use service::reading::transcript;
#[cfg(any(test, feature = "test-support"))]
pub use service::{
    project_notice_delivery_id_for_test, report_outcomes_for_test, report_text_for_test, TestWriter,
};
mod screen_asks;
pub use screen_asks::{
    ChatScreenOffers, NotAsked, OfferedScreen, ScreenAsks, ScreenReach, ScreenSlot, ScreenTurn,
    SubmittedScreen, MAX_SCREEN_ASKS, MAX_SCREEN_TURNS,
};
mod screen_use_audit;
pub use screen_use_audit::{
    ScreenClickRecord, ScreenUseAudit, ScreenUseAuditRecord, ScreenUseOutcome,
};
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
pub use agent_pages::{
    AgentPages, AgentPublish, AgentPublished, NotPublished, PageAccessAsk, ReadyToPublish,
    PUBLISH_PAGE_TOOL,
};
pub use agent_switches::{
    ConversationAgentSwitch, ConversationAgentSwitchState, SelectionRecord, SwitchAuditPhase,
    SwitchOrigin,
};
pub use app_call_policy::{
    admit_app_question, message_skips_review, AppCallPolicyEvaluator, AppQuestion,
    UnreviewedMessage,
};
pub use app_reviews::ReviewAnswerer;
pub use browser_policy::{
    open_browser_bridge, recheck_browser_send, BridgeRefusal, BrowserDecision, BrowserFacts,
    BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview, BrowserSend, BrowserUse,
    OpenBrowserBridge,
};
pub use call_reach::{asked_about, call_reach};
pub use catalogue::{
    CatalogueDescriptor, CatalogueEntryAccess, CatalogueEntryAdmission, CatalogueEntryAnswer,
    CatalogueHead, CatalogueKey, CataloguePage, CataloguePageRequest, CatalogueValue,
    ConversationCatalogue,
};
pub use catalogue_read::{
    CatalogueReadError, CatalogueReadFuture, CatalogueReadOperation, CatalogueReadResponse,
    CatalogueReadSource, CatalogueReadValue, ReadCatalogue,
};
pub use chat_setups::{ChatSetups, SetupAnswerAsk, SetupOutcome};
pub use drive_tools::MAX_ADMITTED_POLICIES;
pub use drive_tools::{helper_refusal, helper_tool_call};
pub use drive_tools::{DriveAuthority, DriveToolAudit, DriveToolAuditRecord, DriveTools};
pub use environment::LeaseHold;
pub use environment::{Environment, EnvironmentFuture, HeldSource, HeldSourceFailure};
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
    McpAppPorts, McpAppRef, McpAppWithdrawal, McpApps, Redemption, ResourceTicketRedeemer,
    ResourceTickets, TicketEnd, TicketRefusal, TrustNotKept, TrustedApps, MAX_HELD_RESOURCE_BYTES,
    MAX_HELD_TICKETS, RESOURCE_TICKET_LIFETIME_MS,
};
pub use model_changes::{
    ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState,
    ConversationModelSelection, ModelRecovery,
};
pub use nessa_agent_engine::handles::{ReviewError, SendError};
pub use nessa_conversation_core::decision_helper::EasyChoices;
pub use nessa_conversation_core::decision_voice_lease;
pub use nessa_conversation_core::selection::Cause as SwitchFailureCause;
pub use other_machines::{AskForPlace, OtherMachines, PlaceRefused, PlacedThread};
pub use owner_phone_policy::{
    AdmitOwnerPhoneReader, OwnerPhoneDecision, OwnerPhonePolicyEvaluator, OwnerPhonePolicyFacts,
    OwnerPhoneReader, OwnerPhoneReceiverAuthority,
};
pub use passive_read::access_refusal;
pub use passive_read::{AdmitPassiveRead, PassiveRead, PassiveReadGrants, ReceiverAuthority};
pub use permission_rules::{
    rule_principal, standing_principal, ListedPermissionRule, OwnCall, PermissionRuleCatalog,
    PermissionRulePolicyEvaluator, PermissionRuleUnavailable, PublishedReview, RememberedRules,
    ReviewBoard, RuleCatalogError, RuleChange, RuleDraft, RulePrincipal, RuleSettlement,
    StoredPermissionRule, MAX_WAITING_REVIEWS,
};
pub use placement::{ConversationPlaces, Environments, PlacementError, SandboxEnvironments};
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
    ReopenReturnedAsk, RuleQuestionResolution, RuntimeReadiness, SentFrom, SettledChoice, SideChat,
    StoredDecisionLogRow, StoredHelperNote, StoredHelperNotes, StoredHelperQueue,
    StoredHelperSettings, StoredProjectRule, StoredProjectRuleHistoryEntry,
    StoredProjectRuleProposal, StoredRuleQuestion, StoredRuleSource, SubmittedArtifact,
    SubmittedFile, SubmittedImage, SubmittedMessage, SubmittedPersonWords, SubmittedUpload,
    SurfaceCause, SurfaceScreeningUpdate, UnfinishedDeletions, UnfinishedMark, UnfinishedTurns,
    VoiceLeaseAuthority, WaitingAutoPick, WaitingPersonAsk,
};
pub use ports::{
    CardText, CardTexts, NamedFileFound, NamedFileNudgeAudit, NamedFileNudgeAuditRecord,
    NamedFileNudgeDecision, TextOnCard, NAMED_FILE_NUDGE_SURFACE,
};
pub use ports::{ConversationTurnOriginAudit, ConversationTurnOriginAuditRecord};
pub use provider_sessions::{
    ProviderSessionEraser, ProviderSessionErasers, ProviderSessionHandler,
};
pub use record_read::{
    PrincipalRecordReadSource, PrincipalRecordScope, ReadRecords, RecordHead, RecordReadError,
    RecordReadFuture, RecordReadLease, RecordReadOperation, RecordReadResponse, RecordReadSource,
    RecordReadValue, DISCOVERY_STEPS_PER_READ, READ_WORK_BUDGET,
};
pub use refusal_causes::{refusal_causes, trace_refusal_causes};
pub use resource_shares::{
    AgentBilling, AgentBillings, HeldOrgLink, IssueShareAdmission, OrgLinkShares, OrgLinkStore,
    OrgQualifiedShareSubject, ReceivedCursor, ResourceShare, ResourceShareChange,
    ResourceShareReceipt, ResourceShareTransition, ResourceShares, ShareAnswer, ShareAsk,
    SharedTarget, MAX_RECEIVED_PAGE, MAX_RESOURCE_SHARES,
};
#[cfg(unix)]
pub use service::tools::browser_act::{site_host, BrowserRequest};
pub use service::tools::browser_act::{
    BrowserAgentFeed, BrowserAgentSignal, EffectLink, EffectLinkFault,
};
pub use service::ObservationPage;
pub use service::TurnOutcomeWrite;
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
    format_stale_rule_basis, rule_told_to_agent, DecisionExplainedEvent, DecisionHelperHook,
    DecisionScreenInput, DecisionScreenOutcome, HelperNotesEditInput, HelperProposeRuleInput,
    ProjectRuleProposalView, ProjectRulesRead, RuleChangeNotice, RuleChangeOutcome,
    RuleChangeRequest, RuleConfirmedEvent, DECISION_SCREEN_TOOL,
    HELPER_LIST_PROJECT_ARTIFACTS_TOOL, HELPER_NOTES_EDIT_TOOL, HELPER_PROPOSE_RULE_TOOL,
    HELPER_READ_CHAT_TOOL, HELPER_READ_PROJECT_ARTIFACT_TOOL, HELPER_READ_PROJECT_CONTEXT_TOOL,
    MAX_CHAT_READ_TURNS, PROJECT_RULES_TOOL, RULE_QUESTION_CONFIRM_LABEL,
    RULE_QUESTION_DECLINE_LABEL, RULE_QUESTION_ONCE_LABEL,
};
pub use service::{
    AccessRequestOutcome, ChainEnd, Device, ProjectThread, ProjectThreads, ProjectThreadsAsked,
    ThreadStart, TurnChain, TurnOrigin, TurnReading, ACCESS_ABOVE_CALLER, ASK_OWNER_TOOL,
    CHANGE_BOOKMARKS_TOOL, CLICK_TOOL, EDIT_ARTIFACT_TOOL, EVENT_SURFACE_PREFIX,
    LIST_ARTIFACTS_TOOL, LIST_ARTIFACT_COMMENTS_TOOL, LIST_THREADS_TOOL, LOAD_SKILL_TOOL,
    LOOK_TOOL, MAX_EARLIER_TURNS, MAX_PROJECT_THREADS, MAX_TURN_HOPS, MOST_TURNS_WITHOUT_PERSON,
    OWN_WORDS_ONLY, PLACE_REFUSED, POST_MESSAGE_TOOL, PUBLISH_FILE_TOOL, READ_ARTIFACT_TOOL,
    READ_BOOKMARKS_TOOL, READ_CHANGES_TOOL, READ_FIELD_TOOL, READ_TURN_TOOL,
    REPLY_TO_ARTIFACT_COMMENT_TOOL, REQUEST_ACCESS_TOOL, SCREEN_LOOK_TIMEOUT, SCREEN_MISSED,
    SCREEN_OFFERED_ALL, SCREEN_OFFERED_POINT, SCREEN_SHOWN, SCREEN_TOOLS, SET_CHANGE_GUIDE_TOOL,
    SET_TIMER_TOOL, SHOW_CARD_TOOL, SHOW_INVESTIGATION_TOOL, SHOW_NUMBER_TOOL, SHOW_VIEW_TOOL,
    TYPE_TEXT_TOOL, WAITS_FOR_PERSON, WORKFLOW_SURFACE_PREFIX,
};
pub use service::{
    AgentBrief, AgentPlace, AwaitedTurn, BackgroundTasksWiring, BrowserActsWiring,
    BrowserReadsWiring, CardsWiring, ChannelError, ChannelFolders, ChannelListing, ChannelStore,
    ChannelWork, ChannelWorkStore, ChannelWorkStores, ChannelsWiring, ChatPartsBuilt,
    ChatPartsWiring, Continuation, ConversationAgent, ConversationAgentFuture,
    ConversationAgentSource, ConversationAgents, ConversationCaller, ConversationDeletionBudgets,
    ConversationDependencies, ConversationLimits, ConversationService, ConversationWiring,
    CopyRefusal, DeletionsLeft, DirectoryAccessWiring, Drain, FailureBackoff, FailureRetry,
    FolderPack, FolderRefusal, GatewayActivity, HistoryGeneration, HomeBoxHold, HomeBoxes,
    HostNoteError, HostNoteGate, HostNoteVerdicts, McpAppCall, McpAppContextUpdate, McpAppMessage,
    McpAppRead, McpAppResource, NotLeft, OwnerTransferred, OwnershipWiring, PendingReport,
    PersonMessage, PinnedStart, PlaceWrite, PlacedChannel, PlanToken, PreferenceCommandOutcome,
    PreferenceCommandReceipt, PreferenceReading, PreferenceUpdate, ProjectFolder,
    ProjectNoticeStore, QuestionChoiceInput, ReadOpening, ReconcileRetry, RecordedPreference,
    ReplyStyleStore, ReportRegistration, RequestedAgent, RequestedConversation, ScheduleActor,
    ScheduleDraft, ScheduleSettlement, ScheduledCommandEvidence, ScheduledMessage,
    ScheduledMessageStore, SeedChunk, SeedState, SelectionChange, SelectionRequest, SetupChange,
    SharedUseWiring, StartableAgents, StepAgentStore, SubmissionMode, ThreadReport,
    ThreadReportStore, ThreadTurn, TransferredWork, TurnStanding, UnfinishedTurnsWiring,
    UnsettledEnable, UsageLimitSnapshot, WaitingNotice, APP_ARTIFACT_READS, MAX_APP_CALLS,
    MAX_LISTED_CONVERSATIONS, MAX_RESOURCE_META_BYTES, OWNER_ARTIFACT_READ, SHARE_READ,
};
pub use service::{
    AppArtifactSave, Arrival, ArtifactRevise, PlanWriteError, ScorecardChanges,
    ScorecardLongestWait, ScorecardMore, ScorecardOverview, ScorecardPart, ScorecardRule,
    ScorecardRuleState, ScorecardRuleUse, ScorecardRulesSummary, ScorecardSpot, ScorecardStanding,
    ScorecardSteer, ScorecardSteerAsk, ScorecardSteerOrigin, ScorecardSteerPlace,
    ScorecardSteerSend, ScorecardTestsStand, ScorecardTestsState, ScorecardTimeSpent,
    ScorecardToolAsk, ScorecardToolFailure, ScorecardToolGroup, ScorecardToolGroupKind,
    ScorecardToolNotRunBy, ScorecardToolRun, ScorecardToolRunEnd, ScorecardToolSection,
    ScorecardToolSectionId, ScorecardToolShow, SessionCostReader, SteerOriginKind, TimerPressError,
    ViewWrite, ViewWriteError, GRANT_READER_SURFACE, MAX_APP_ARTIFACT_BYTES,
};
pub use service::{AwaitedReview, ChangePage, ListChange, ListChanges, ListScope, OpenRow};
pub use service::{ChangesFailure, ConversationChanges};
pub use service::{
    CommandStanding, LendsSteady, LinkOrgError, SharedRefusal, SharedUse, SharedWork,
};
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
pub use service::{
    ScreenUseError, ScreenUsed, SCREEN_CLICK_TIMEOUT, SCREEN_READ_TIMEOUT, SCREEN_TYPE_TIMEOUT,
};
pub use service::{SharedChats, MAX_SHARED_CHATS};
pub use service::{SubmissionSettled, SubmittedCommand, CREATE_STEP};
#[cfg(test)]
pub(crate) use service::{MAX_DECISION_CURSOR_CHARS, MAX_DECISION_PROJECT_ID_CHARS};
pub use session_key::conversation_session;
pub use setup_steps::{Sending as SetupSending, SetupEnd, SetupOpening, SetupStep, SetupSteps};
pub use share_grants::{
    binding_of, note_candidates, paired_facts, paired_owner_may, GrantHeld, GrantLogEntry,
    GrantLogPlace, GrantLogRead, GrantUse, GrantedShare, HeldGrant, Reader, ResourceKind,
    RevisionHold, ShareConversation, ShareGrant, ShareGrantChange, ShareGrantList,
    ShareGrantReceipt, ShareGrantTransition, ShareGrants, GRANT_LOG_RETAINED,
    MAX_DRIVE_GRANTS_PER_CONVERSATION, MAX_POLICY_REVISION, MAX_SHARE_GRANTS_PER_CONVERSATION,
};
pub use stop_fault::{StopCause, StopFault};
pub use working_copies::{
    AskForBase, AskForWork, AskToSetBack, AskedTurn, AsksToCombine, Base, BaseRefused,
    DatabaseOutcome, StillOpen, WorkCarried, WorkChange, WorkInCopy, WorkOutcome, WorkStanding,
    WorkStart, WorkingCopies,
};
pub use workspace_windows::{
    CommandRefusal, FocusedConversation, WindowFocus, WindowFocusHold, WindowSlot,
    WorkspaceWindows, MAX_WINDOW_COMMANDS,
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
