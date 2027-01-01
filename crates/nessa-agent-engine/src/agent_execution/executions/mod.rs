//! Who submits an execution.
//! Requests, events, audit records and the controller are in nessa-agent-ports.

mod submitter;
#[doc(hidden)]
pub use nessa_agent_ports::agent_execution::executions::{limits, MAX_TOOLS};
pub use nessa_agent_ports::agent_execution::executions::{
    AdmissionAuditCause, AdmissionAuditStage, AdmissionNotice, AdmittedQuestion, AfterSaveCheck,
    AfterSaveRefusal, AttachmentAuditCause, AttachmentAuditRecord, AttachmentAuditStage,
    ConfigurationControlRecord, ConfigurationControlRequest, ConfigurationControlStage,
    EffortChangeOutcome, EffortChangeStage, EffortLevelChange, EffortLevelChangeRecord,
    ExecutionAudit, ExecutionAuditRecord, ExecutionController, ExecutionEvent, ExecutionRequest,
    ExecutionUpdate, LateProviderResultRecord, NativeHooksLaunchCause, NativeHooksLaunchRecord,
    PermissionAnswerBasis, PermissionAuthoritySource, PlanProgress, QueueAdmissionRecord,
    QueueOrderCause, QueueOrderRecord, QueueSettlementRecord, SessionClosureRecord,
    SteeringAcknowledgementRecord, SteeringAuditCause, SteeringAuditStage, SubmissionMode,
    TurnResumption, TurnResumptionRecord, UntestedVersionLaunchRecord,
};
pub use submitter::Submitter;
