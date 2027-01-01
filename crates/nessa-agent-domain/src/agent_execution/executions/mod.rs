//! Execution identities, output values, and pending invocation scheduling rules.
//! Sessions, tools, and reviews use identities to correlate their state; the
//! application owns running work and effects around the pending queue.
//!
//! ```text
//! sessions + tools + permissions --> execution values
//! application runner --> invocation queue --> execution identity
//! ```
//!
//! Arrows indicate dependencies on domain values and scheduling decisions.
pub mod aggregates;
pub mod entities;
mod error;
pub mod value_objects;
pub use aggregates::InvocationQueue;
#[doc(hidden)]
pub use aggregates::InvocationQueueUndo;
pub use entities::{InvocationHistory, InvocationHistoryError, InvocationObservation};
pub use error::SchedulingError;
pub use value_objects::{
    AgentSource, ExecutionId, ExecutionOutcome, FinishReason, GrantInitiator, HostTurnFacts,
    Initiation, Initiator, InvocationCancellation, InvocationCancellationError, InvocationKind,
    InvocationStage, MessageChunk, MessageId, MessageKind, ModelChannel, PermissionFact,
    PromptUsage, QueueMutation, QueueOrderChange, QueueOrderError, QueueRemovalCause,
    ReportedUsage, Resumption, SchedulingCause, SchedulingInitiator, SchedulingTransition,
    SchedulingTransitionError, SharedInitiator, SubmissionMode, ToolChecking, ToolFact,
    ToolProgress, TurnIdentity, UsageCost,
};
#[doc(hidden)]
pub use value_objects::{TurnObservations, TurnUsage};

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub use value_objects::MESSAGE_CLONES;
