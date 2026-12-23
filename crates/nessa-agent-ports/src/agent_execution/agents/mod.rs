//! What went wrong with an agent, and what is known about its attachment.

mod attachment;
mod error;
mod error_limits;
#[doc(hidden)]
pub mod faults;
mod lifetime;
#[doc(hidden)]
pub mod saved_resumption;
#[doc(hidden)]
pub mod saved_turns;
mod usage_limit;

pub use attachment::{
    AgentExit, AttachmentFailure, AttachmentFailureCode, AttachmentPhase, AttachmentStatus,
};
pub use error::{
    AgentError, AgentFuture, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
    ProviderDiagnostic,
};
#[doc(hidden)]
pub use error_limits::DiagnosticTreeLimits;
pub use lifetime::{lifetime_disposition, LifetimeDisposition, OwnedCleanupScope, OwnedLifetime};
pub(crate) use saved_resumption::validate_saved_resumption;
pub use saved_resumption::{
    ended_turns, finished_turn_ids, owed_turn_ids, resumed_request, resumed_turn_id, EndedTurns,
};
pub(crate) use saved_turns::stopped_owed;
pub use usage_limit::{
    AccountPlan, UsageLimit, UsageLimitKind, UsageLimitProvider, UsageLimitRecovery,
};
