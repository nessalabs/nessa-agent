//! What is saved of a session, the port it is saved through, and the rules saved
//! history keeps. The engine's SessionManager decides when.
//!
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
//! InvocationRecord.decline retains original preparation and audit acknowledgement;
//! the same semantic writer/validator and checkpoint codec own both. No empty
//! owed-work observation can acknowledge that separate receipt.
//! Explicit model/configuration controls retain before/after settings and their
//! original actor through semantic records. `model_change` is the last model
//! operation's recovery evidence; `current_configuration` is the latest setting
//! used for restoration, including later approval and effort controls.
//!
//! ```text
//! SessionStorageLease <- SessionSnapshot + ordered SessionChange decisions
//!                        + session-scoped SessionSaveGeneration
//!                          (record position/ordinal or one snapshot revision)
//! saved history -> validation -> domain InvocationHistory / permission rules
//!                            |-> retention -> live controller limits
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

#[doc(hidden)]
pub mod app_sources;
#[doc(hidden)]
pub mod authorship;
pub use app_sources::UnknownApp;
#[doc(hidden)]
pub mod artifacts;
#[doc(hidden)]
pub mod committed_changes;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod events;
pub use events::{
    CommittedEvent, CommittedEventCursor, CommittedEventData, CommittedEventPage,
    CommittedEventReader, CommittedGap, CommittedGapReason, EventFuture, EventRead, EventReadError,
    EventReadLimits, EventStart,
};
mod fetches;
#[doc(hidden)]
pub mod handoffs;
#[doc(hidden)]
pub mod leases;
mod message_commit_clock;
#[doc(hidden)]
pub mod notes;
#[doc(hidden)]
pub mod plans;
#[doc(hidden)]
pub mod posts;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod queued_turn;
#[doc(hidden)]
pub mod turn_outcomes;
pub mod views;
pub use committed_changes::{ChangeWatchError, ChangeWatchState, CommittedChangeWatch};
#[doc(hidden)]
pub mod queue_validation;
#[doc(hidden)]
pub mod records;
#[doc(hidden)]
pub mod retained;
#[doc(hidden)]
pub mod retention;
mod runtime_commit_clock;
#[doc(hidden)]
pub mod steering_position;
pub mod storage;
#[cfg(test)]
#[path = "../../../tests/application/agent_execution/sessions/support.rs"]
mod test_support;
mod transcript;
pub use transcript::{
    CommittedCompleteness, CommittedFreshness, CommittedStatus, CommittedTranscript,
    CommittedViewState,
};
#[doc(hidden)]
pub mod validation;
pub use artifacts::{
    is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, ArtifactValueError,
    LeaseWrite, LeaseWriteRefusal, PublishedFile, ShownArtifacts, TurnOffers,
};
pub use fetches::{EnvironmentFetchRefusal, EnvironmentPath, FetchOutcome, FetchRefusalReason};
pub use handoffs::{CommittedHandoff, HandoffId, HandoffIntent, HandoffKind, HandoffRecord};
pub use leases::{CurrentLease, CurrentLeaseState, LeaseRecord};
pub use message_commit_clock::{MessageCommitClock, MessageCommitSleep};
pub use notes::{
    HostMark, NoteCandidates, NoteDelivery, NoteId, NoteIdentity, NoteRecord, NoteRequest,
    NoteRetiredRecord, NoteRetirement, NoteRetirementReason, NoteState, NoteText, NoteValueError,
};
pub use plans::{PlanRecord, PlanRecordError, PlanSteps, PlanValueError};
pub use posts::{PostRecord, PostRecordError, PostText, PostValueError};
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
pub use views::{ViewPressRefused, ViewRecordError};

#[doc(hidden)]
pub use transcript::CommittedTransactionState;

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use queue_validation::QUEUE_REPLAY_CALLS;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use retained::SNAPSHOT_ACCOUNTING_CALLS;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use validation::VALIDATION_CALLS;
