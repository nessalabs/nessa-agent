//! The agent runtime other programs embed.
//!
//! ```text
//! nessa-sdk ──▶ nessa-agent-engine ───────────────────────────────┐
//!     └───────▶ nessa-acp, nessa-mcp-client, nessa-session-store ──┴──▶ nessa-agent-ports ──▶ nessa-agent-domain
//!     └───────▶ nessa-session-records, which nessa-session-store uses too ──▶ nessa-agent-ports
//!                    nessa-mcp-client ──▶ nessa-mcp-protocol ──▶ nessa-agent-domain
//! ```
//!
//! Arrows mean "depends on". A program that runs an agent needs the names at the
//! root: [`AgentBuilder`] puts one together, and [`Agent`], [`Turn`] and
//! [`Reviews`] are what it holds.
//!
//! Each module is a topic for a host that brings parts of its own. It joins what
//! the crates below say about the topic, so a caller never needs to know which of
//! them holds a name. The builder is the only code this crate has.
//!
//! What only the engine may make, because it states that the engine did
//! something, is not here:
//! ```compile_fail
//! use nessa_sdk::runner;
//! ```
//! ```compile_fail
//! use nessa_sdk::providers::ProviderSessionControls;
//! ```
#![deny(missing_docs)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(all(feature = "acp", feature = "sessions"))]
mod adapters;
#[cfg(all(feature = "acp", feature = "sessions"))]
mod builder;

#[cfg(all(feature = "acp", feature = "sessions"))]
pub use adapters::vendors::*;
#[cfg(all(feature = "acp", feature = "sessions"))]
pub use adapters::AgentProgram;
#[cfg(all(feature = "acp", feature = "sessions"))]
pub use builder::AgentBuilder;
pub use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
pub use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, EffortLevels};
pub use nessa_agent_engine::handles::{
    About, Actor, Aftermath, Agent, AgentParts, Applied, Close, CloseError, CloseReport,
    EvidenceFault, Holds, HostTurn, InputRefusal, InvalidActor, Leftover, Models, NewTurn, Owed,
    Permission, Phase, ProviderFault, ProviderNotUsed, Question, Queue, QueueError, Recovery,
    RecoveryError, Resume, Review, ReviewError, ReviewId, Reviews, SendError, Settings,
    SettingsError, Stage, StartError, StartFault, State, Steered, StopError, Stopped, Turn,
    TurnError, TurnEvent, TurnFault, Unfinished, UsageLimit,
};
pub use nessa_agent_ports::agent_execution::providers::ApprovalMode;

/// For a host: how an agent program started, failed or ended, its usage limits, and what a saved
/// session still owes.
pub mod agents {
    pub use nessa_agent_engine::agent_execution::agents::{
        ended_turns, finished_turn_ids, owed_turn_ids, resumed_request, resumed_turn_id,
        AccountPlan, AgentError, AgentExit, AgentFuture, AgentStartupContext, AgentStartupPhase,
        AgentStartupStep, AttachmentFailureCode, AttachmentPhase, Close, EndedTurns,
        OwnedCleanupScope, OwnedLifetime, Phase, ProviderDiagnostic, Stage, UsageLimit,
        UsageLimitKind, UsageLimitProvider, UsageLimitRecovery,
    };
}

/// For a host: files an agent hands over.
pub mod artifacts {
    pub use nessa_agent_domain::agent_execution::artifacts::{
        ArtifactName, ArtifactReplacement, ArtifactValueError, EnvironmentPath, PublishedFile,
    };
}

/// For a host: creating and changing a session once, however often it is asked.
pub mod commands {
    pub use nessa_agent_engine::agent_execution::commands::{
        CreationBinding, CreationCoordinator, CreationFailure, CreationFuture,
        CreationInitializationFailure, CreationReceipt, CreationStage, CreationStorage,
        CreationStorageError, CreationStorageLease, CreationTarget, CreationTaskFault,
        MutationBinding, MutationCoordinator, MutationFailure, MutationOperation, MutationOutcome,
        MutationPlan, MutationReceipt, MutationStage, MutationTarget,
    };
}

/// For a host: one turn, from its submission to its outcome.
pub mod executions {
    pub use nessa_agent_domain::agent_execution::{
        executions::{
            AgentSource, ExecutionId, ExecutionOutcome, GrantInitiator, HostTurnFacts, Initiation,
            Initiator, InvocationCancellation, InvocationCancellationError, InvocationKind,
            InvocationQueue, InvocationStage, MessageChunk, MessageId, MessageKind, QueueMutation,
            QueueOrderChange, QueueOrderError, QueueRemovalCause, Resumption, SchedulingCause,
            SchedulingError, SchedulingInitiator, SchedulingTransition, SchedulingTransitionError,
            SharedInitiator, SubmissionMode, ToolChecking,
        },
        ExecutionError,
    };
    pub use nessa_agent_engine::agent_execution::executions::{
        AdmissionAuditCause, AdmissionAuditStage, AdmissionNotice, AdmittedQuestion,
        AfterSaveCheck, AfterSaveRefusal, AttachmentAuditCause, AttachmentAuditRecord,
        AttachmentAuditStage, ConfigurationControlRecord, ConfigurationControlRequest,
        ConfigurationControlStage, EffortChangeOutcome, EffortChangeStage, EffortLevelChange,
        EffortLevelChangeRecord, ExecutionAudit, ExecutionAuditRecord, ExecutionController,
        ExecutionEvent, ExecutionRequest, ExecutionUpdate, LateProviderResultRecord,
        NativeHooksLaunchCause, NativeHooksLaunchRecord, PermissionAuthoritySource, PlanProgress,
        QueueAdmissionRecord, QueueOrderCause, QueueOrderRecord, QueueSettlementRecord,
        SessionClosureRecord, SteeringAcknowledgementRecord, SteeringAuditCause,
        SteeringAuditStage, Submitter, TurnResumption, TurnResumptionRecord,
        UntestedVersionLaunchRecord,
    };
}

/// For a host: watching a turn and refusing its tool calls.
pub mod hooks {
    pub use nessa_agent_engine::agent_execution::hooks::{
        HookError, HookFailure, InvocationContext, InvocationHook, InvocationObservationWindow,
        ObservationKind, PhrasePresence, ProposedToolCall, ToolRefusal, ToolVerdict,
    };
}

/// For a host: what an agent's program may reach while it runs.
pub mod leases {
    pub use nessa_agent_domain::agent_execution::leases::{
        AgentWork, CleanupDecision, CommandExit, CommandOutput, CommandRefusal, CommandTerms,
        CommandWork, EndDecision, EnvironmentRef, Lease, LeaseCleanup, LeaseDeadline,
        LeaseEndCause, LeaseError, LeaseGrants, LeaseId, LeasePhase, LeaseRefusal, LeaseRevision,
        LeaseTerms, LeaseWork, PeerEnvironment, SandboxProfile, SandboxProfiles, SshDestination,
    };
}

/// For a host: the values of MCP apps.
pub mod mcp_apps {
    pub use nessa_agent_domain::mcp_apps::{
        ListedTool, McpAppError, ToolHints, ToolUi, UiCsp, UiPermissions, UiResource,
        UiResourceUri, UiVisibility, APP_MIME_TYPE, EXTENSION, MAX_CSP_SOURCES, MAX_UI_HTML_BYTES,
        MAX_UI_URI_BYTES,
    };
}

/// For a host: what an agent asks of MCP servers, whoever answers.
pub mod mcp_servers {
    pub use nessa_agent_ports::agent_execution::mcp_servers::{
        configuration_problem, reaches_server, server_name_unacceptable, Bearer, BodyRead,
        CallGate, ForwardedResults, GrantedSession, HeaderWait, HttpBody, HttpChunks, HttpExchange,
        HttpFailure, HttpMethod, HttpRequest, HttpResponse, ListedPages, McpConfigured,
        McpDeclaredUis, McpError, McpInput, McpOnceOpener, McpOpener, McpOutput, McpOverStreams,
        McpOwner, McpServerLaunch, McpServerProblem, McpServerSet, McpSessionCalls,
        NoAuthorization, OpenMcpSession, RemoteAuthorization, RemoteMcpServer, RemoteMcpUrl,
        RemoteUrlProblem, StandInGrant, StandInGrants, StandInSessions, StdioMcpServer,
        INITIALIZE_TIMEOUT, MAX_FORWARDED_RESULTS, MAX_MCP_SERVERS, MAX_MCP_SERVER_ARGS,
        MAX_MCP_SERVER_ARG_BYTES, MAX_MCP_SERVER_NAME_BYTES, MCP_SESSION_VARIABLE, REQUEST_TIMEOUT,
    };
}

/// For a host: the `PATH` it starts its own programs with.
pub mod search_path {
    pub use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
}

/// For a host: skills that MCP servers publish.
pub mod mcp_skills {
    pub use nessa_agent_domain::mcp_skills::{
        DirectoryChild, FrontmatterValue, McpSkillError, SkillCatalog, SkillDefinition,
        SkillDigest, SkillEntry, SkillFile, SkillFileUri, SkillFrontmatter, SkillName,
        SkillResourceEntry, SkillResources, SkillUri, SkillsCapability, EXTENSION,
    };
}

/// For a host: models, their limits, and the catalog that lists them.
pub mod models {
    pub use nessa_agent_domain::{
        effective_capabilities::value_objects::{
            BindingRestrictions, CapabilityError, CapabilityRequirement, EffectiveCapabilities,
            Modality,
        },
        model_metadata::{
            aggregates::Catalog,
            entities::ModelMetadata,
            value_objects::{
                EffortLevel, EffortLevels, ImageInputLimits, ImageInputViolation, Modalities,
                ModelDescription, ModelFeatures, ModelKey, ModelProvider, OfferedEffortLevels,
            },
            MetadataError,
        },
    };
    pub use nessa_agent_ports::{
        dto::EffectiveCapabilitiesDto,
        dto::{
            ImageInputLimitsDto, KnowledgeCutoffDto, ModalitiesDto, ModelMetadataDto, ReasoningDto,
        },
        model_catalog::{CatalogError, ModelCatalog, ModelChoices},
        model_metadata_json::{load_catalog, CatalogDocument, LoadCatalogError},
    };
}

/// For a host: what an agent may do, and asking a person.
pub mod permissions {
    pub use nessa_agent_domain::agent_execution::permissions::{
        wait_ms, CallPlaces, CustomPermissionCancellationReason, DeadlineDenyPreference,
        DeadlineReason, LastingChoices, PendingQuestion, PendingReview, PermissionApplicationId,
        PermissionAuthority, PermissionAuthorityError, PermissionCancellationReason,
        PermissionCancellationReasonView, PermissionDeadlinePolicy, PermissionDeadlineSettlement,
        PermissionDecision, PermissionEffect, PermissionId, PermissionOfferPolicy,
        PermissionOption, PermissionOptionId, PermissionOptions, PermissionRequest,
        PermissionReviewDeadline, PermissionScope, PermissionScopeView, PermissionSessionId,
        PermissionStateView, PermissionToolClass, RefusalOutcome, ReviewContent, ReviewDecline,
        ReviewDeclineId, ReviewDeclineReason, ReviewDeclineStage, ReviewedCall, RuleSubject,
        TurnStanding, MAX_OPEN_REVIEWS, MAX_PERMISSION_DEADLINE, STANDARD_ALLOW_REASON,
        STANDARD_DENY_REASON, STANDARD_STOP_REASON,
    };
    pub use nessa_agent_ports::agent_execution::permissions::{
        is_remember_option, once_option, ActionContext, ApprovalAttribution, ApprovalBasis,
        ApprovalModeSnapshot, ApprovalRuleReference, CancellationOrigin, ConfiguredRefusal,
        DeclinedReview, HookRefusal, IdlePermissionRules, IdleReviewNotices, PermissionAnswer,
        PermissionAnswerDelivery, PermissionAnswerRecord, PermissionCaller, PermissionCancellation,
        PermissionCancellationRequest, PermissionResolution, PermissionRules,
        PermissionSelectionState, QuestionAnswer, QuestionAnswerRecord, QuestionRefusalRecord,
        RefusedAsk, RememberError, RememberRequest, ReviewDeclineRecord, ReviewNotice,
        ReviewNotices, SettledRule, StopKind, REMEMBER_ALLOW,
    };
}

/// For a host: what is sent to an agent.
pub mod prompts {
    pub use nessa_agent_domain::agent_execution::prompts::{
        AppModelContext, ArtifactAsk, ArtifactId, ArtifactShown, CarriedHistory, CarriedTurn,
        ImageReference, LinkedFile, McpAppSource, MessageSender, NoteAuthor, NoteContext,
        PersonWords, ProjectRuleContext, PromptContribution, PromptContributionView, PromptSource,
        PromptSourceKind, PromptText, SystemPrompt, SystemPromptBuilder, UploadedFileReference,
        UserMessage, ViewId, ViewPress, ViewVersion,
    };
}

/// For a host: the port an agent program implements.
pub mod providers {
    pub use nessa_agent_ports::agent_execution::providers::{
        AgentProgram, AgentProvider, ApprovalMode, ApprovalModeChoice, BothContexts, BoundProgram,
        CleanupFuture, CleanupReport, CloseOutcome, CompactionReportingCapability,
        CredentialEnvironment, ElicitationForwardingCapability, EndOfRun, ExecutableUse,
        ExecutableUseAdmissionFailure, ExecutableUseAdmissionOwner, ExecutableUseError,
        ExecutableUseGuard, ExecutableUseSnapshot, ExecutionEventStream, ExecutionReport,
        ExecutionReportSource, HarnessCleanupFuture, HarnessControl, HarnessHost,
        HarnessHostIdentity, HarnessLaunch, HarnessMcpRelay, HarnessProcess, HereLaunch,
        ImageInputRefusal, IncomingElicitationCapability, InputFileFuture, InputFileResolver, Line,
        ModelChange, ModelChangeCause, ModelChangeEffect, ModelChangeRecord, ModelChangeRefusal,
        ModelChangeTiming, ModelConfiguration, ModelSwitchReportingCapability,
        NativeExecutionHandoff, NativeHookSuppressionCapability, NativeHooksSwitch,
        ObservationFailure, ObservationFailureCause, OpenCredentialSource, OpenCredentials,
        OpenedProviderSession, OperationCapabilities, PermissionDeferralCapability,
        PermissionDenialCapability, PolicyCloseSessionCapability, PolicyEndTurnCapability,
        PreToolPolicyCapability, PreparedInputFile, ProcessAdmission, PromptUsage, ProviderCleanup,
        ProviderCompactionReportingCapability, ProviderExecutionFuture, ProviderExecutionReply,
        ProviderIdentity, ProviderInputFuture, ProviderModelSwitchReportingCapability,
        ProviderObservationFuture, ProviderOpenControl, ProviderOpenError, ProviderOpenFuture,
        ProviderOpenRequest, ProviderOperationCapabilities, ProviderOperationFailure,
        ProviderOperationFuture, ProviderOperationResult, ProviderOperationStage,
        ProviderPermissionDeferralCapability, ProviderSession, ProviderSessionBackend,
        ProviderSessionDeleter, ProviderSessionDeletion, ProviderSessionDeletionFuture,
        ProviderSessionState, ReportedVersion, ResourceCleanup, SessionCloseOwnership,
        SessionCloseRequest, SessionConfigurationKind, SessionConfigurationRecord, SessionLine,
        SteeringOutcome, TurnStopCleanup, UserFileError, UserImageError, UserImageFuture,
        UserImageSource, VersionFit,
    };
}

/// For a host: questions an agent asks a person.
pub mod questions {
    pub use nessa_agent_domain::agent_execution::questions::{
        AcceptedAnswer, AgentQuestion, AnswerOption, AnswerShape, Question, QuestionCancellation,
        QuestionChoice, QuestionId, QuestionRefusalReason, QuestionResponse, MAX_KEY_BYTES,
        MAX_OPEN_ASK_COST, MAX_OPEN_QUESTIONS, MAX_TEXT_BYTES,
    };
}

/// For a host: a session's history, and the port its storage implements.
pub mod sessions {
    pub use nessa_agent_domain::agent_execution::sessions::{
        AttachmentCause, ExecutionFinish, ExecutionSession, ExecutionSessionId, ProviderContext,
        ProviderContextAdmissionError, ProviderContextEvidenceError, ProviderContextRecord,
        SessionClosure, SessionClosureResult, SessionId, ViewBody, ViewIntent, ViewRecord,
        ViewRefused, ViewStanding,
    };
    pub use nessa_agent_engine::agent_execution::sessions::{
        is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource,
        ArtifactValueError, CancellationDecision, ChangeWatchError, ChangeWatchState,
        CommittedChangeWatch, CommittedCompleteness, CommittedEvent, CommittedEventCursor,
        CommittedEventData, CommittedEventPage, CommittedEventReader, CommittedFreshness,
        CommittedGap, CommittedGapReason, CommittedHandoff, CommittedSession, CommittedStatus,
        CommittedTranscript, CommittedViewState, CurrentLease, CurrentLeaseState, DeclineDecision,
        EnvironmentFetchRefusal, EnvironmentPath, EventFuture, EventRead, EventReadError,
        EventReadLimits, EventStart, FetchOutcome, FetchRefusalReason, HandoffId, HandoffIntent,
        HandoffKind, HandoffRecord, HostMark, HostTurnOutcome, InvocationCancellationEvent,
        InvocationRecord, InvocationSchedulingEvent, LeaseCommit, LeaseRecord, LeaseRecordError,
        LeaseWrite, LeaseWriteRefusal, MessageCommitClock, MessageCommitSleep, NoteCandidates,
        NoteDelivery, NoteId, NoteIdentity, NoteRecord, NoteRecordError, NoteRequest,
        NoteRetiredRecord, NoteRetirement, NoteRetirementReason, NoteState, NoteText,
        NoteValueError, NoteWithdrawal, PlanRecord, PlanRecordError, PlanSteps, PlanValueError,
        PostRecord, PostRecordError, PostText, PostValueError, PublishedFile, QueueHistoryRecord,
        RuntimeMessageCommitClock, SessionChange, SessionLoad, SessionLoadState, SessionManager,
        SessionSaveBackend, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit,
        SessionSnapshot, SessionStorage, SessionStorageLease, ShownArtifacts, SteeringFailure,
        StorageError, StorageFuture, StorageShutdownFailure, StreamIncarnation,
        SubmissionAcknowledgement, SubmissionEffect, TurnOutcomeError, TurnOutcomeRecord,
        UnknownApp, UnreadablePart, ViewRecordError,
    };
}

/// For a host: agents that start agents.
pub mod subagents {
    pub use nessa_agent_domain::agent_execution::subagents::{
        AbsenceAudit, AbsenceProof, AgentLifetimeId, ApprovalPolicy, ChildPage, ChildView,
        CloseAdmission, CloseCompletion, CloseCompletionRow, CloseEvidenceDetail, CloseOperationId,
        DeliveryState, Dispatch, EvidenceFact, HostActor, Initiator, KnownMilestone, LifetimeCause,
        LifetimeRow, LifetimeState, ModelChoice, OwnershipError, OwnershipEvidence, OwnershipGraph,
        OwnershipMeaning, OwnershipSnapshot, PhysicalFact, PolicyRead, ReportId, ReportRow,
        ResourceObservationAudit, SettlementProof, SettlementRow, SpawnAdmission, SpawnBinding,
        SpawnOrigin, SpawnProgress, SpawnRequestId, SpawnRow, TaskDigest, TaskReceiptId,
        UnboundRootSettlement, MAX_DEPTH, MAX_LABEL_BYTES, MAX_READ_PAGE,
    };
    pub use nessa_agent_engine::agent_execution::subagents::{
        BindResourcesFailure, BindResourcesRefusal, ChildFactory, ChildResources, CloseCommand,
        InitialSubmit, LiveCapacity, LiveRoom, MemoryOwnershipStore, OwnershipAudit,
        OwnershipCoordinator, OwnershipDependencies, OwnershipFailure, OwnershipStore, PortFailure,
        PrepareFailure, PrepareRequest, PreparedChild, ResourceReport, SpawnCommand, SpawnReceipt,
    };
}

/// For a host: the tools an agent calls, and what they answer.
pub mod tools {
    pub use nessa_agent_domain::agent_execution::tools::{
        FileLocation, FilePath, McpCallArguments, McpTool, ToolCall, ToolCallId, ToolCallInput,
        ToolCallUpdate, ToolContent, ToolContentView, ToolKind, ToolObservation, ToolStatus,
        MAX_MCP_ARGUMENTS_BYTES, MAX_MCP_NAME_BYTES, MAX_STRUCTURED_RESULT_BYTES,
        MAX_TOOL_INPUT_BYTES,
    };
    pub use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
}

/// For a host: the port that records what a turn did and how long it took.
pub mod traces {
    pub use nessa_agent_ports::agent_execution::traces::{
        AttributeValue, ContentCapture, FinishReason, GenAiSpan, LocalTraceStore, ModelChannel,
        PermissionFact, ReportedUsage, SpanExporter, SpanStatus, ToolFact, ToolProgress,
        TraceRecorder, TurnIdentity,
    };
}

/// For a host: dates, addresses, digests and media types.
pub mod values {
    pub use nessa_agent_domain::common::value_objects::{
        Date, DateError, ImageMediaType, ImageMediaTypeError, MediaType, MediaTypeError,
        Sha256Digest, Sha256DigestError, TokenLimits, TokenLimitsError, Url, UrlError,
    };
}

/// For a host: the time every deadline is a moment on.
pub mod clock {
    pub use nessa_agent_ports::clock::{
        process_unix_ms, Clock, ClockInstant, ClockSleep, RuntimeClock,
    };
}

/// For a host: what it attached to its caller, kept by work the engine starts itself.
pub mod host_context {
    pub use nessa_agent_ports::host_context::{
        carried, CarriedContext, HostContext, NoHostContext,
    };
}

/// For a host: starting supervised local programs through a caller-owned port.
pub mod local_programs {
    #[cfg(feature = "test-support")]
    pub use nessa_agent_ports::local_programs::contract_tests::{
        local_programs_contract, REPORTER,
    };
    #[cfg(feature = "test-support")]
    pub use nessa_agent_ports::local_programs::stand_in::StandInPrograms;
    pub use nessa_agent_ports::local_programs::{LocalPrograms, ProgramStart};
}

/// For a host: agent programs over the Agent Client Protocol.
#[cfg(feature = "acp")]
pub mod acp {
    pub use nessa_acp::{binding, sessions, vendors};
}

/// For a host: the process scope it supervises for an agent program that runs elsewhere.
#[cfg(feature = "acp")]
pub mod harness_process {
    pub use nessa_acp::harness_process::spawn_held_std;
    pub use nessa_acp::harness_process::SupervisedHarness;
}

/// For a host: the folders an agent program may use.
#[cfg(feature = "acp")]
pub mod workspace_paths {
    pub use nessa_acp::workspace_paths::{FilesystemPaths, UnresolvedPaths, WorkspacePaths};
}

/// For a host: the MCP client.
#[cfg(feature = "mcp")]
pub mod mcp {
    pub use nessa_mcp_client::{
        answered_protocol_version, configuration_problem, reaches_server, Bearer, CallGate,
        ExperimentalEvent, ExperimentalEventsBatch, ExperimentalEventsError,
        ExperimentalEventsPoll, HeaderWait, HttpBody, HttpChunks, HttpExchange, HttpFailure,
        HttpMethod, HttpRequest, HttpResponse, ListedPages, McpConfigured, McpDeclaredUis,
        McpError, McpInput, McpOnceOpener, McpOpener, McpOutput, McpOverStreams, McpOwner,
        McpServerLaunch, McpServerSet, McpServers, McpSession, McpSessionCalls, NoAuthorization,
        OpenMcpSession, RemoteAuthorization, RemoteMcpServer, RemoteMcpUrl, RemoteUrlProblem,
        SessionClaims, VerifiedSkillFile, INITIALIZE_TIMEOUT, MCP_SESSION_VARIABLE,
        NEWEST_INITIALIZE_VERSION, PROTOCOL_VERSIONS, REQUEST_TIMEOUT,
    };
}

/// For a host: what a session's saved records say, and the stores that keep them.
#[cfg(feature = "sessions")]
pub mod session_storage {
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub mod queued_turn {
        pub use nessa_agent_ports::agent_execution::sessions::queued_turn::{
            dispatch, dispatched, waiting,
        };
    }
    pub use nessa_session_records::{
        physical_record_schema, CommittedChanges, OpenRecordStream, RecordReadStatus,
        RecordStreamFuture, RecordStreamIdentity, RecordStreams, TranscriptCheckpoint,
        TranscriptError, TranscriptFold, TranscriptTransaction, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
        MAX_TRANSCRIPT_CHECKPOINT_CHUNK_BYTES,
    };
    #[cfg(feature = "test-support")]
    pub use nessa_session_records::{
        ROLE_COPYING_SESSION_BATCH, UNMARKED_SESSION_BATCH, UNMARKED_SESSION_CHECKPOINT,
    };
    pub use nessa_session_store::{
        pack_history, unpack_history, unpack_history_as, HistoryCopyError, HistoryFileError,
        InMemoryStorage, NessaRecordSource, RecordStorage, RuntimeMessageCommitClock,
        SqliteOwnershipStore,
    };
}

#[cfg(all(doctest, feature = "acp", feature = "sessions"))]
#[doc = include_str!("../../../docs/guides/embed-an-agent.md")]
mod embedding_guide {}
