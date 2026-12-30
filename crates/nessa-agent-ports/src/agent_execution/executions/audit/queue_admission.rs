use super::{AdmissionAuditCause, AdmissionAuditStage};
use crate::agent_execution::permissions::ActionContext;
use crate::agent_execution::providers::{ApprovalMode, ProviderIdentity};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, SubmissionMode};
use nessa_agent_domain::agent_execution::prompts::ViewPress;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;

/// Attributed evidence that the SDK accepted responsibility for one input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueAdmissionRecord {
    session_id: SessionId,
    execution_id: ExecutionId,
    mode: SubmissionMode,
    actor: ActionContext,
    before: AdmissionAuditStage,
    after: AdmissionAuditStage,
    cause: AdmissionAuditCause,
    approval_mode: Option<ApprovalMode>,
    effort_level: Option<EffortLevel>,
    admission_generation: Option<String>,
    model: Option<ProviderIdentity>,
    press: Option<ViewPress>,
}
impl QueueAdmissionRecord {
    /// Describe caller-attributed ownership after the receipt has been installed.
    pub fn submitted(
        session_id: SessionId,
        execution_id: ExecutionId,
        mode: SubmissionMode,
        actor: ActionContext,
    ) -> Self {
        Self {
            session_id,
            execution_id,
            mode,
            actor,
            before: AdmissionAuditStage::Unowned,
            after: AdmissionAuditStage::Owned,
            cause: AdmissionAuditCause::Submitted,
            approval_mode: None,
            effort_level: None,
            admission_generation: None,
            model: None,
            press: None,
        }
    }
    /// Attach the provider preset and Agent-instance generation that governed
    /// admission. Generation zero says attachment had not yet been verified.
    pub(crate) fn with_approval_context(
        mut self,
        approval_mode: Option<ApprovalMode>,
        admission_generation: String,
    ) -> Self {
        self.approval_mode = approval_mode;
        self.admission_generation = Some(admission_generation);
        self
    }
    /// Exact configured provider/model identity captured at input admission.
    /// This remains the admitted choice even if native configuration changes later.
    pub fn model(&self) -> Option<&ProviderIdentity> {
        self.model.as_ref()
    }
    pub(crate) fn with_model(mut self, model: ProviderIdentity) -> Self {
        self.model = Some(model);
        self
    }
    /// The button of a view this input pressed.
    pub fn press(&self) -> Option<&ViewPress> {
        self.press.as_ref()
    }
    pub(crate) fn with_press(mut self, press: Option<ViewPress>) -> Self {
        self.press = press;
        self
    }
    /// Attach the reasoning effort level in force at admission.
    pub(crate) fn with_effort_level(mut self, effort_level: Option<EffortLevel>) -> Self {
        self.effort_level = effort_level;
        self
    }
    /// Approval preset of the attachment that accepted this input. A live
    /// change on that attachment is recorded here, including when close
    /// detaches it before this record is written. Work accepted while nothing
    /// is attached records the binding's preset, which the next attachment
    /// opens at. A turn still queued when its attachment is replaced runs at
    /// the new attachment's preset, which this record does not name.
    pub fn approval_mode(&self) -> Option<ApprovalMode> {
        self.approval_mode
    }
    /// Reasoning effort level in force when this input was admitted
    /// (`Settings::effort`).
    /// `None` means no level is sent and the agent keeps its own default. A
    /// turn still queued when its attachment is replaced starts at the new
    /// attachment's level, which this record does not name.
    pub fn effort_level(&self) -> Option<&EffortLevel> {
        self.effort_level.as_ref()
    }
    /// Agent-instance and provider-generation correlation at admission.
    pub fn admission_generation(&self) -> Option<&str> {
        self.admission_generation.as_deref()
    }
    /// Local session that owns the receipt.
    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }
    /// Stable execution correlation supplied by the caller.
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }
    /// Delivery mode whose immutable intent was saved.
    pub fn mode(&self) -> SubmissionMode {
        self.mode
    }
    /// Verified caller attribution.
    pub fn actor(&self) -> &ActionContext {
        &self.actor
    }
    /// Ownership before the transition.
    pub fn before(&self) -> AdmissionAuditStage {
        self.before
    }
    /// Ownership after the transition.
    pub fn after(&self) -> AdmissionAuditStage {
        self.after
    }
    /// Typed transition cause.
    pub fn cause(&self) -> AdmissionAuditCause {
        self.cause
    }
}
