//! Agent is the public entry point for invocation, hooks, observations, and controls.
//!
//! ```text
//! caller -> supervised initialization -> Agent
//!              |-> AgentInitializationError -> attachment cleanup retry
//! Agent -> SessionManager -> SessionStorageLease
//!       |-> AgentProvider -> provider session + event reader
//!       |-> saved submission identity -> shared retry receipt
//!       |-> supervised direct invocation / bounded queue -> invocation hooks
//!       |-> queue settlement -> bounded audit observation -> original work retirement
//!                                                        |-> receipt publication
//!       |-> control admission -> provider acknowledgement -> local validation / saved receipt
//!       |                        |-> pending wait interrupted by shared stop
//!       |-> SessionLifecycle -> work permits / work generations
//!                              |-> attachment generation / active dispatch
//!                              |-> owner-issued attachment audit records + evidence ledger
//!                              |                   |-> shared bounded AuditObserver
//!                              |-> cleanup joins physical result + bounded evidence slots
//!                              |-> shared stop -> cleanup attempts / retained lease
//!       |-> historical decline -> saved original preparation -> terminal edge
//!                                |-> idempotent audit -> saved acknowledgement
//!       |-> AgentCloseReport -> same close transaction cleanup + scheduling evidence
//!                              |-> optional owned-lifetime seal read before admission
//!       |-> event subscribers
//! ```
//! Arrows show calls. Agent drains provider events and saves evidence before
//! publishing observations. Error preflight bounds adapter diagnostics before
//! retention while preserving lifecycle decisions. [`ProviderDiagnostic`]
//! retains bounded provider prose separately from the numeric provider code;
//! neither diagnostic text nor its presence grants lifecycle authority.
//! Provider and storage adapters remain injected.
//! `models` owns acknowledged live model binding changes. The scheduler excludes
//! new admission while a control is verified and persisted; the active native
//! turn and stable trace port retain their identities. Model-change factories
//! normalize all acknowledged settings for restoration under the same fence.
//! The lifecycle coordinator alone opens/closes admission. Supervised submission
//! owners retain work permits through evidence and receipt settlement. Their original
//! queue permit and invocation slot retire before receipt publication. Waiting
//! callers own no dispatch authority. Attachment generation and admission work generation
//! remain distinct: new queued input may be stopped without restoring a provider.

mod agent;
mod attachment;
mod attachment_evidence;
mod audit_observation;
mod closing;
mod coordination;
mod initialization;
pub(crate) mod lifecycle;
mod live_events;
mod message;
mod reading;
mod recovery;
mod resumption;
mod scheduling;
mod stopping;
mod submissions;

pub(crate) use agent::{Agent, WeakAgent};
pub(crate) use attachment::{AttachmentAuthorization, AttachmentRequest, AttachmentWait};
pub(crate) use closing::AgentCloseReport;
pub use closing::Close;
pub(crate) use initialization::AgentInitializationError;
pub(crate) use lifecycle::Stopped;
pub(crate) use live_events::{Fed, TurnFeed};
pub(crate) use message::Followed;
pub(crate) use nessa_agent_ports::agent_execution::agents::saved_turns::MessageRecord;
#[doc(hidden)]
pub use nessa_agent_ports::agent_execution::agents::DiagnosticTreeLimits;
pub use nessa_agent_ports::agent_execution::agents::{
    ended_turns, finished_turn_ids, lifetime_disposition, owed_turn_ids, resumed_request,
    resumed_turn_id, AccountPlan, AgentError, AgentExit, AgentFuture, AgentStartupContext,
    AgentStartupPhase, AgentStartupStep, AttachmentFailure, AttachmentFailureCode, AttachmentPhase,
    AttachmentStatus, EndedTurns, LifetimeDisposition, OwnedCleanupScope, OwnedLifetime,
    ProviderDiagnostic, UsageLimit, UsageLimitKind, UsageLimitProvider, UsageLimitRecovery,
};
use nessa_agent_ports::agent_execution::agents::{saved_resumption, saved_turns};
pub use reading::{Phase, Stage};
pub(crate) use recovery::{NextRun, RecoveryFailure};
pub(crate) use scheduling::{
    AdmissionEvidence, AdmissionEvidenceFailure, QueueAdmission, QueueRemoval, QueueReorder,
    SteeringDelivery, SteeringEvidence,
};
pub(crate) use stopping::StopFailure;
pub use stopping::StoppedTurn;
pub(crate) use submissions::Settlement;

#[cfg(any(test, feature = "test-support"))]
#[path = "../../../tests/application/agent_execution/agents/calls.rs"]
#[allow(missing_docs)]
mod calls;
mod models;
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub mod inside {
    pub use super::{
        agent::Agent,
        attachment::{AttachmentRequest, AttachmentWait},
        resumption::{OwedTurn, Resumed},
        scheduling::{AdmissionEvidence, QueueAdmission, QueueRemoval, SteeringDelivery},
    };
}
#[cfg(test)]
pub(crate) use resumption::{Declined, OwedTurn, Resumed};
