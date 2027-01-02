//! Execution requests and projections connect adapters to domain session state.
//! The controller owns review-input pairing and resource limits, while the domain
//! owns admission, observations, and permission transitions. The mandatory audit
//! port retains queue order, session closure, and permission evidence independently
//! of events.
//! The controller reserves admitted question IDs until execution settlement.
//! Shared identity limits keep live admission and restored observations consistent.
//!
//! ```text
//! adapter --> ExecutionController --> domain session
//!                 |
//!                 +--> AdmittedQuestion --> asked/closed events and answer audit
//!                 +--> ReviewDeclineRecord --> selected and delivery audit
//!                 +--> ExecutionEvent
//! Agent / adapter --> ExecutionAudit --> host-owned durable sink
//! SessionLifecycle --> immutable AttachmentAuditRecord --> ExecutionAudit
//! Agent native controls --> ConfigurationControlRecord --> ExecutionAudit
//! ```
//!
//! Arrows mean calling the controller or domain, and constructing an event from
//! the accepted domain transition. No transport lives in this module.
//! Attachment records are issued only by the lifecycle owner; sinks inspect their
//! published fields without assembling transition facts themselves.

pub(crate) mod audit;
mod controller;
#[doc(hidden)]
pub use controller::MAX_TOOLS;
pub(crate) use controller::{
    HistoricalReviewCost, RetentionControllerUndo, MAX_EXECUTION_PERMISSIONS,
};
pub(crate) mod configuration;
mod events;
#[doc(hidden)]
pub mod limits;
mod permission_authority;
mod question;
pub use configuration::{
    ConfigurationControlRecord, ConfigurationControlRequest, ConfigurationControlStage,
};
mod request;
mod submission;
pub use crate::agent_execution::permissions::PermissionAnswerBasis;
pub use audit::{
    AdmissionAuditCause, AdmissionAuditStage, AttachmentAuditCause, AttachmentAuditRecord,
    AttachmentAuditStage, EffortChangeOutcome, EffortChangeStage, EffortLevelChange,
    EffortLevelChangeRecord, ExecutionAudit, ExecutionAuditRecord, LateProviderResultRecord,
    NativeHooksLaunchCause, NativeHooksLaunchRecord, QueueAdmissionRecord, QueueOrderCause,
    QueueOrderRecord, QueueSettlementRecord, SessionClosureRecord, SteeringAcknowledgementRecord,
    SteeringAuditCause, SteeringAuditStage, TurnResumption, TurnResumptionRecord,
    UntestedVersionLaunchRecord,
};
pub use controller::ExecutionController;
pub use events::{ExecutionEvent, ExecutionUpdate, PlanProgress};
pub use permission_authority::PermissionAuthoritySource;
pub use question::AdmittedQuestion;
pub use request::ExecutionRequest;
pub use submission::{AdmissionNotice, AfterSaveCheck, AfterSaveRefusal};

pub use nessa_agent_domain::agent_execution::executions::SubmissionMode;
