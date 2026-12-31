//! The session manager: one local session, its saved evidence and its writer lease.
//! What is saved, and the rules saved history keeps, are in nessa-agent-ports.
//!
//! SessionManager owns local session identity, saved evidence, and the storage lease.
//! Hosts can use [`SessionManager::prepare_for_lease_record`] to record a refused
//! lease before an Agent exists. This shares the evidence preparation owner while
//! preserving saved provider identity and queue state. Ordinary Agent preparation
//! still owns provider restoration; both intents flush retained writes before
//! reloading the history.
//!
//! ```text
//! Agent -> SessionManager -> SessionStorageLease -> storage adapter
//! Agent lifecycle -> AttachmentLease -> provider cleanup + protective writer lease
//! SessionManager -> SessionSnapshot + ordered SessionChange decisions
//!                + session-scoped SessionSaveGeneration
//!                  (record position/ordinal or one snapshot revision)
//!                + injected MessageCommitClock -> deadline wake
//!                -> SessionStorageLease
//! ```
//! Arrows show coordination and retained evidence. Provider-private execution
//! state stays with the provider; snapshots never replay prompts automatically.
//!
//! The manager records live dispatch ownership immediately before provider polling;
//! queued admission and imported history cannot authorize new observations.
//! Ordinary output authority ends when its observation loop ends; retained IDs
//! allow only correlated trailing permission cancellation. Confirmed panic cleanup
//! drains already-ready evidence before retiring that authority.
//! Attachment ownership survives initialization failure and Agent drop until
//! cleanup is confirmed; supervised retry requires the runtime to remain alive.
//! Initialization transfers the attachment to Agent's lifecycle coordinator.
//! Provider settlement facts are retained separately from local receipt failures.

pub(crate) mod attachment;
mod manager;

#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use manager::probe::{ProbedEvidence, SessionManagerProbe};
pub(crate) use manager::{AttachedProvider, AttachmentOpenFailureSource, NoteIntake};
pub use manager::{LeaseCommit, LeaseRecordError, NoteRecordError, NoteWithdrawal, SessionManager};
#[cfg(test)]
use nessa_agent_ports::agent_execution::sessions::queue_validation;
use nessa_agent_ports::agent_execution::sessions::{
    app_sources, artifacts, authorship, handoffs, notes, steering_position, turn_outcomes,
};
#[doc(hidden)]
pub use nessa_agent_ports::agent_execution::sessions::{
    committed_changes, plans, posts, records, storage, validation, views, CommittedTransactionState,
};
pub use nessa_agent_ports::agent_execution::sessions::{
    is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, ArtifactValueError,
    CancellationDecision, ChangeWatchError, ChangeWatchState, CommittedChangeWatch,
    CommittedCompleteness, CommittedEvent, CommittedEventCursor, CommittedEventData,
    CommittedEventPage, CommittedEventReader, CommittedFreshness, CommittedGap, CommittedGapReason,
    CommittedHandoff, CommittedSession, CommittedStatus, CommittedTranscript, CommittedViewState,
    CurrentLease, CurrentLeaseState, DeclineDecision, EnvironmentFetchRefusal, EnvironmentPath,
    EventFuture, EventRead, EventReadError, EventReadLimits, EventStart, FetchOutcome,
    FetchRefusalReason, HandoffId, HandoffIntent, HandoffKind, HandoffRecord, HostMark,
    HostTurnOutcome, InvocationCancellationEvent, InvocationRecord, InvocationSchedulingEvent,
    LeaseRecord, LeaseWrite, LeaseWriteRefusal, MessageCommitClock, MessageCommitSleep,
    NoteCandidates, NoteDelivery, NoteId, NoteIdentity, NoteRecord, NoteRequest, NoteRetiredRecord,
    NoteRetirement, NoteRetirementReason, NoteState, NoteText, NoteValueError, PlanRecord,
    PlanRecordError, PlanSteps, PlanValueError, PostRecord, PostRecordError, PostText,
    PostValueError, ProviderContext, PublishedFile, QueueHistoryRecord, RuntimeMessageCommitClock,
    SessionChange, SessionLoad, SessionLoadState, SessionSaveBackend, SessionSaveGeneration,
    SessionSaveReceipt, SessionSaveUnit, SessionSnapshot, SessionStorage, SessionStorageLease,
    ShownArtifacts, SteeringFailure, StorageError, StorageFuture, StorageShutdownFailure,
    StreamIncarnation, SubmissionAcknowledgement, SubmissionEffect, TurnOffers, TurnOutcomeError,
    TurnOutcomeRecord, UnknownApp, UnreadablePart, ViewPressRefused, ViewRecordError,
};
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use nessa_agent_ports::agent_execution::sessions::{
    QUEUE_REPLAY_CALLS, SNAPSHOT_ACCOUNTING_CALLS, VALIDATION_CALLS,
};
