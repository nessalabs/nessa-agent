//! Correlated native model choices. The SDK owns native application evidence;
//! this journal owns the matching committed conversation selection.
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::selection::Cause;
use nessa_conversation_core::ConversationId;
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::providers::ProviderIdentity;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::ConversationModelChangeEffect;
use nessa_types::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationModelSelection {
    pub model: ConversationModelId,
    pub approval_mode: ConversationApprovalMode,
    pub effect: ConversationModelChangeEffect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationModelRequestState {
    Pending,
    Applied,
    NotApplied,
    HandedOff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationModelApplication {
    Applied(ConversationModelSelection),
    Refused(Cause),
    Uncertain(Cause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelRecovery {
    PriorVerified,
    RequestedCommitted,
}

/// The exact admitted intent and its independently observed native outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationModelRequest {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub request_id: String,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub agent: AgentId,
    pub terminal_failure_code: Option<ConversationErrorCode>,
    pub recovery: Option<ModelRecovery>,
    pub prior_identity: ProviderIdentity,
    pub requested_identity: ProviderIdentity,
    pub prior_model: ConversationModelId,
    pub prior_approval_mode: ConversationApprovalMode,
    pub requested_model: ConversationModelId,
    pub state: ConversationModelRequestState,
    pub application: Option<ConversationModelApplication>,
    pub requested_at_ms: u64,
}

impl ConversationModelRequest {
    pub fn observed(
        &self,
        application: ConversationModelApplication,
    ) -> Result<Self, super::ConversationError> {
        use ConversationModelApplication::{Applied, Refused, Uncertain};
        let recovery = match (&self.application, &application) {
            (None, _) => None,
            (Some(existing), _) if existing == &application => return Ok(self.clone()),
            (Some(Uncertain(_)), Applied(_)) => Some(ModelRecovery::RequestedCommitted),
            (Some(Uncertain(cause)), Refused(saved)) if cause == saved => {
                Some(ModelRecovery::PriorVerified)
            }
            _ => return Err(super::ConversationError::RequestConflict),
        };
        Ok(Self {
            application: Some(application),
            recovery,
            ..self.clone()
        })
    }
}
