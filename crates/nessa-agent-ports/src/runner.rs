//! What only the engine may use, and tests that play the engine.
//!
//! These state that the engine did something, or act on a provider for it, so a
//! host must not reach them. The engine is another crate, so they cannot be
//! private; `nessa-sdk` leaves this module out of what it re-exports, and the
//! architecture check refuses any other crate that names it.
use crate::agent_execution::{
    agents::{
        AgentError, AttachmentFailure, AttachmentFailureCode, AttachmentPhase, AttachmentStatus,
    },
    executions::{QueueAdmissionRecord, TurnResumption, TurnResumptionRecord},
    permissions::{ActionContext, HookRefusal, PermissionAnswerFailure, PermissionSelectionState},
    providers::{ApprovalMode, ProviderIdentity},
    sessions::{SessionLoad, SessionSaveGeneration, SessionSnapshot, StorageError},
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, SchedulingCause},
    permissions::RefusalOutcome,
    prompts::ViewPress,
    sessions::{AttachmentCause, SessionId},
};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
#[cfg(feature = "test-support")]
use {
    crate::agent_execution::{
        permissions::{ApprovalAttribution, PermissionResolution},
        tools::ToolReviewInput,
    },
    nessa_agent_domain::agent_execution::{
        permissions::PermissionRequest, sessions::ExecutionSessionId,
    },
};

pub use crate::agent_execution::{
    executions::{audit::AttachmentTransition, configuration::ConfigurationControl},
    permissions::approval::cap_hook_reason,
    providers::session::{validate_configured_input, ProviderSessionControls},
};

/// The refusal the engine applied for a hook, with the outcome it applied.
pub fn applied_refusal(
    index: Option<usize>,
    reason: impl Into<String>,
    outcome: RefusalOutcome,
) -> HookRefusal {
    HookRefusal::applied(index, reason, outcome)
}

/// A failed answer, and what the engine knows about the option it named.
pub fn answer_failure(
    error: AgentError,
    selection: PermissionSelectionState,
) -> PermissionAnswerFailure {
    PermissionAnswerFailure::new(error, selection)
}

/// The lifecycle's current attachment phase, with the diagnostics that match it.
pub fn attachment_status(
    phase: AttachmentPhase,
    failure: Option<AttachmentFailure>,
    evidence_failure: Option<AttachmentFailure>,
) -> AttachmentStatus {
    AttachmentStatus::new(phase, failure, evidence_failure)
}

/// Why the attachment of one generation failed.
pub fn attachment_failure(
    code: AttachmentFailureCode,
    generation: u64,
    cause: AttachmentCause,
    error: AgentError,
) -> AttachmentFailure {
    AttachmentFailure::new(code, generation, cause, error)
}

/// `record` with the settings that governed the admission it states.
pub fn admitted_with(
    record: QueueAdmissionRecord,
    approval_mode: Option<ApprovalMode>,
    admission_generation: String,
    effort_level: Option<EffortLevel>,
    model: ProviderIdentity,
    press: Option<ViewPress>,
) -> QueueAdmissionRecord {
    record
        .with_approval_context(approval_mode, admission_generation)
        .with_effort_level(effort_level)
        .with_model(model)
        .with_press(press)
}

/// What the engine did with an owed turn. `cause` is the ending it stopped
/// with, `dispatched` whether the provider had been given it, `submitted_by` its
/// original caller and `resumed_by` the host's verified actor for this resume.
pub fn turn_resumption(
    session_id: SessionId,
    execution_id: ExecutionId,
    cause: SchedulingCause,
    dispatched: bool,
    submitted_by: ActionContext,
    resumed_by: ActionContext,
    resumption: TurnResumption,
) -> TurnResumptionRecord {
    TurnResumptionRecord::new(
        session_id,
        execution_id,
        cause,
        dispatched,
        submitted_by,
        resumed_by,
        resumption,
    )
}

/// The checked history of an unfinished load too, which
/// [`SessionLoad::into_published`] refuses. Only an exact retry of the original
/// save may use it.
pub fn checked_load(
    load: SessionLoad,
    id: &SessionId,
) -> Result<(Option<SessionSnapshot>, SessionSaveGeneration), StorageError> {
    load.into_checked(id)
}

/// The checked continuation of an unfinished load too, which
/// [`SessionLoad::into_published`] refuses. Only an exact retry of the original
/// save may use it.
pub fn checked_load_continuation(
    load: SessionLoad,
    id: &SessionId,
) -> Result<
    (
        crate::agent_execution::sessions::records::continuation::Continuation,
        SessionSaveGeneration,
    ),
    StorageError,
> {
    load.into_checked_continuation(id)
}

/// A review's answer as the controller records it, for a test that plays the
/// provider. Production code gets one from the controller.
#[cfg(feature = "test-support")]
pub fn permission_resolution(
    session_id: ExecutionSessionId,
    request: PermissionRequest,
    input: ToolReviewInput,
    attribution: ApprovalAttribution,
) -> Result<PermissionResolution, AgentError> {
    PermissionResolution::new(session_id, request, input, attribution)
}
