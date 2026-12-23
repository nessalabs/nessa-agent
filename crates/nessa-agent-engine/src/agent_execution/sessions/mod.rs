//! `committed_changes` owns payloadless interest independent of save bindings,
//! writer leases and receiver progress. RecordStorage closes interest before
//! shutdown joins. `events` owns immutable semantic pages and the reader port;
//! storage adapters replay decisions without acquiring execution authority.
//! Queue evidence follows the same consistency boundary as pending dispatch:
//! ```text
//! Agent scheduler -> InvocationQueue -> actual membership/order changes
//!                 -> SessionManager -> SessionSnapshot.queue_history
//! snapshot queue history -> replayed InvocationQueue -> complete-order validation
//! invocation scheduling -> correlated checkpoint -> lifecycle/cause validation
//! ```
//! Arrows show ownership and validation flow. Local queue selection is saved
//! before another command can reorder the remainder; it is not provider dispatch.
//!
//! SessionSnapshot::submission_effect joins the saved input with actual queue
//! admission, confirmed injection or the scheduler's failed steering attempt.
//! SessionManager owns local session identity, saved evidence, and the storage lease.
//! InvocationRecord.decline retains original preparation and audit acknowledgement;
//! the same semantic writer/validator and checkpoint codec own both. No empty
//! owed-work observation can acknowledge that separate receipt.
//! Hosts can use [`SessionManager::prepare_for_lease_record`] to record a refused
//! lease before an Agent exists. This shares the evidence preparation owner while
//! preserving saved provider identity and queue state. Ordinary Agent preparation
//! still owns provider restoration; both intents flush retained writes before
//! reloading the history.
//! Explicit model/configuration controls retain before/after settings and their
//! original actor through semantic records. `model_change` is the last model
//! operation's recovery evidence; `current_configuration` is the latest setting
//! used for restoration, including later approval and effort controls.
//!
//! ```text
//! Agent -> SessionManager -> SessionStorageLease -> storage adapter
//! Agent lifecycle -> AttachmentLease -> provider cleanup + protective writer lease
//! SessionManager -> SessionSnapshot + ordered SessionChange decisions
//!                + session-scoped SessionSaveGeneration
//!                  (record position/ordinal or one snapshot revision)
//!                + injected MessageCommitClock -> deadline wake
//!                -> SessionStorageLease
//!                       |-> validation -> domain InvocationHistory / permission rules
//!                                      |-> retention -> live controller limits
//! ```
//! Arrows show coordination and retained evidence. Provider-private execution
//! state stays with the provider; snapshots never replay prompts automatically.
//! ProviderContext retains the native ID and admission watermark in one value.
//! Fresh publication excludes only the already-terminal invocation prefix;
//! pending admissions count even when they precede attachment completion.
//! Semantic changes and checkpoints validate this same boundary.
//! CommittedTranscript -> records::continuation -> reversible records transitions
//!                     -> validation::observations + retention::intervals
//!                     -> existing domain history/queue and live controller limits
//! The continuation retains derived indices/accounting; read publication creates
//! one immutable full snapshot. Receiver guard Drop reverses only staged changes.
//! Validation checks cross-record evidence at the application boundary, including
//! custom storage adapters, before opening a provider or accepting observations.
//! Per-invocation output accounting bounds saved observations independently from
//! transient adapter queues; the same borrowed check precedes live event copies.
//! Retention validation reuses live admission on the least-retained history that
//! observations allow: later cancellations prove pending lifetimes, while absent
//! answer observations cannot prove concurrency. Mandatory answer audit stays separate.
//! The manager records live dispatch ownership immediately before provider polling;
//! queued admission and imported history cannot authorize new observations.
//! Ordinary output authority ends when its observation loop ends; retained IDs
//! allow only correlated trailing permission cancellation. Confirmed panic cleanup
//! drains already-ready evidence before retiring that authority.
//! Attachment ownership survives initialization failure and Agent drop until
//! cleanup is confirmed; supervised retry requires the runtime to remain alive.
//! Initialization transfers the attachment to Agent's lifecycle coordinator.
//! Provider settlement facts are retained separately from local receipt failures.
//! Streaming text is live output until the fixed deadline, size/count cadence,
//! or a tool/review/terminal or settlement save.
//! A process failure may lose unfinished text. Consequential changes require saved
//! evidence; snapshots expose only committed state. Adapters choose its encoding.
//! `app_sources` owns which apps a message may name: MCP tool calls the
//! session recorded before it, asked at admission and of restored history.
//! `handoffs` owns forks, restarts, and agent switches: the point after which
//! the agent runs in a native session that has not seen the turns before it,
//! the turn that takes it, and the earlier turns that turn is given.
//! `steering_position` owns where a steered message stands in its target turn:
//! taken at admission from the target's saved events, and read once from saved
//! history for restoration, replay, `app_sources` and provider correlation
//! evidence.

mod app_sources;
mod authorship;
pub use app_sources::UnknownApp;
mod artifacts;
pub(crate) mod attachment;
#[doc(hidden)]
pub mod committed_changes;
#[cfg(feature = "contract-tests")]
#[doc(hidden)]
pub mod contract_tests;
// Immutable committed event DTOs and the observation port; no execution authority.
mod events;
pub use events::{
    CommittedEvent, CommittedEventCursor, CommittedEventData, CommittedEventPage,
    CommittedEventReader, CommittedGap, CommittedGapReason, EventFuture, EventRead, EventReadError,
    EventReadLimits, EventStart,
};
mod fetches;
mod handoffs;
mod leases;
mod manager;
mod message_commit_clock;
mod notes;
#[doc(hidden)]
pub mod plans;
mod turn_outcomes;
pub use committed_changes::{ChangeWatchError, ChangeWatchState, CommittedChangeWatch};
#[doc(hidden)]
pub mod records;
mod retained;
mod retention;
mod runtime_commit_clock;
mod steering_position;
#[cfg(test)]
#[path = "../../../tests/application/agent_execution/sessions/support.rs"]
mod test_support;
// Queue membership is replayed separately from provider/lifecycle scheduling.
mod queue_validation;
pub mod storage;
mod transcript;
pub use transcript::{
    CommittedCompleteness, CommittedFreshness, CommittedStatus, CommittedTranscript,
    CommittedViewState,
};
#[doc(hidden)]
pub mod validation;
pub use artifacts::{
    is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, ArtifactValueError,
    LeaseWrite, LeaseWriteRefusal, PublishedFile, ShownArtifacts,
};
pub use fetches::{EnvironmentFetchRefusal, EnvironmentPath, FetchOutcome, FetchRefusalReason};
pub use handoffs::{CommittedHandoff, HandoffId, HandoffIntent, HandoffKind, HandoffRecord};
pub use leases::{CurrentLease, CurrentLeaseState, LeaseRecord};
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub use manager::probe::{ProbedEvidence, SessionManagerProbe};
pub(crate) use manager::{AttachedProvider, AttachmentOpenFailureSource, NoteIntake};
pub use manager::{LeaseCommit, LeaseRecordError, NoteRecordError, NoteWithdrawal, SessionManager};
pub use message_commit_clock::{MessageCommitClock, MessageCommitSleep};
pub use notes::{
    HostMark, NoteCandidates, NoteDelivery, NoteId, NoteIdentity, NoteRecord, NoteRequest,
    NoteRetiredRecord, NoteRetirement, NoteRetirementReason, NoteState, NoteText, NoteValueError,
};
pub use plans::{PlanRecord, PlanRecordError, PlanSteps, PlanValueError};
pub use runtime_commit_clock::RuntimeMessageCommitClock;
pub use storage::{
    CancellationDecision, CommittedSession, DeclineDecision, InvocationCancellationEvent,
    InvocationRecord, InvocationSchedulingEvent, ProviderContext, QueueHistoryRecord,
    SessionChange, SessionLoad, SessionLoadState, SessionSaveBackend, SessionSaveGeneration,
    SessionSaveReceipt, SessionSaveUnit, SessionSnapshot, SessionStorage, SessionStorageLease,
    SteeringFailure, StorageError, StorageFuture, StorageShutdownFailure, StreamIncarnation,
    SubmissionAcknowledgement, SubmissionEffect, UnreadablePart,
};
pub use turn_outcomes::{HostTurnOutcome, TurnOutcomeError, TurnOutcomeRecord};

#[doc(hidden)]
pub use transcript::CommittedTransactionState;

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use retained::SNAPSHOT_ACCOUNTING_CALLS;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use validation::VALIDATION_CALLS;
