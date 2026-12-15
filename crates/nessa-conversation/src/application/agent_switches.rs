//! Handoffs to a different model or agent. The SDK history owns whether
//! the switch happened (its handoff record); this journal owns the matching
//! committed agent and model, and which agent the next opening runs.
//! `docs/design/conversation-handoffs.md`.
use super::{
    ConversationError, ConversationModelApplication, ConversationModelRequest,
    ConversationModelRequestState,
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::providers::ProviderIdentity;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationAgentSwitchState {
    /// Admitted, and not settled: the next opening runs the requested agent.
    Pending,
    /// The history recorded the switch, and the conversation runs the
    /// requested agent from now on.
    Applied,
    /// The history did not record it, and the conversation stays on the
    /// agent it ran on.
    NotApplied,
}

/// One admitted switch, as it was asked for, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationAgentSwitch {
    pub conversation_id: ConversationId,
    pub organization_id: OrganizationId,
    pub request_id: String,
    pub initiator_principal_id: PrincipalId,
    pub initiator_surface_id: String,
    pub origin: SwitchOrigin,
    pub prior_mode: ConversationApprovalMode,
    pub target_mode: ConversationApprovalMode,
    pub failure_code: Option<ConversationErrorCode>,
    pub prior_identity: ProviderIdentity,
    pub catalog_identity: ProviderIdentity,
    pub requested_identity: Option<ProviderIdentity>,
    pub prior_agent: AgentId,
    pub prior_model: ConversationModelId,
    pub requested_agent: AgentId,
    pub requested_model: ConversationModelId,
    pub state: ConversationAgentSwitchState,
    pub requested_at_ms: u64,
}
impl ConversationAgentSwitch {
    /// Whether `other` asks for the same switch: a retry of this request.
    pub fn same_request(&self, other: &Self) -> bool {
        self.origin == other.origin
            && self.conversation_id == other.conversation_id
            && self.organization_id == other.organization_id
            && self.request_id == other.request_id
            && self.initiator_principal_id == other.initiator_principal_id
            && self.initiator_surface_id == other.initiator_surface_id
            && self.prior_identity == other.prior_identity
            && self.catalog_identity == other.catalog_identity
            && (self.origin != SwitchOrigin::SetModelFallback
                || self.requested_identity == other.requested_identity)
            && self.requested_agent == other.requested_agent
            && self.requested_model == other.requested_model
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchOrigin {
    SwitchAgent,
    SetModelDirect,
    SetModelFallback,
}

impl SwitchOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SwitchAgent => "switch_agent",
            Self::SetModelDirect => "set_model_direct",
            Self::SetModelFallback => "set_model_fallback",
        }
    }
}

impl ConversationAgentSwitch {
    pub fn bind_target(&self, target: ProviderIdentity) -> Result<Self, ConversationError> {
        if self.state != ConversationAgentSwitchState::Pending
            || target.model_id() != self.requested_model.as_str()
            || self
                .requested_identity
                .as_ref()
                .is_some_and(|bound| bound != &target)
        {
            return Err(ConversationError::ApprovalModeUncertain);
        }
        Ok(Self {
            requested_identity: Some(target),
            ..self.clone()
        })
    }

    pub fn valid_target(&self) -> bool {
        if self.prior_identity.model_id() != self.prior_model.as_str()
            || self.catalog_identity.model_id() != self.requested_model.as_str()
            || self
                .requested_identity
                .as_ref()
                .is_some_and(|target| target.model_id() != self.requested_model.as_str())
            || (self.requested_identity.is_none()
                && (self.origin == SwitchOrigin::SetModelFallback
                    || self.state == ConversationAgentSwitchState::Applied))
            || (self.target_mode != self.prior_mode
                && self.target_mode != ConversationApprovalMode::Ask)
        {
            return false;
        }
        let same = self.prior_agent == self.requested_agent;
        match self.origin {
            SwitchOrigin::SwitchAgent => !same,
            SwitchOrigin::SetModelDirect | SwitchOrigin::SetModelFallback => {
                same && self.prior_model != self.requested_model
            }
        }
    }

    pub fn agrees_with(&self, model: &ConversationModelRequest) -> bool {
        self.origin == SwitchOrigin::SetModelFallback
            && self.valid_target()
            && self.conversation_id == model.conversation_id
            && self.organization_id == model.organization_id
            && self.request_id == model.request_id
            && self.initiator_principal_id == model.initiator_principal_id
            && self.initiator_surface_id == model.initiator_surface_id
            && self.prior_identity == model.prior_identity
            && self.requested_identity.as_ref() == Some(&model.requested_identity)
            && self.prior_agent == model.agent
            && self.prior_model == model.prior_model
            && self.prior_mode == model.prior_approval_mode
            && self.requested_model == model.requested_model
            && self.requested_at_ms == model.requested_at_ms
            && matches!(
                model.application,
                Some(ConversationModelApplication::Refused(_))
            )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionRecord {
    Native(ConversationModelRequest),
    Switch(
        ConversationAgentSwitch,
        Option<Box<ConversationModelRequest>>,
    ),
}

impl SelectionRecord {
    pub fn resolve(
        model: Option<ConversationModelRequest>,
        switch: Option<ConversationAgentSwitch>,
    ) -> Result<Option<Self>, ConversationError> {
        match (model, switch) {
            (None, None) => Ok(None),
            (Some(m), None) if m.state != ConversationModelRequestState::HandedOff => {
                Ok(Some(Self::Native(m)))
            }
            (None, Some(s)) if s.valid_target() && s.origin != SwitchOrigin::SetModelFallback => {
                Ok(Some(Self::Switch(s, None)))
            }
            (Some(m), Some(s))
                if m.state == ConversationModelRequestState::HandedOff && s.agrees_with(&m) =>
            {
                Ok(Some(Self::Switch(s, Some(Box::new(m)))))
            }
            _ => Err(ConversationError::Metadata),
        }
    }

    pub fn switch(self) -> Option<ConversationAgentSwitch> {
        match self {
            Self::Switch(s, _) => Some(s),
            Self::Native(_) => None,
        }
    }

    pub fn native(self) -> Option<ConversationModelRequest> {
        match self {
            Self::Native(m) => Some(m),
            Self::Switch(_, _) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchAuditPhase {
    Requested,
    PriorStopped,
    Opened,
    Verified,
    HistorySaved,
    Applied,
    NotApplied,
}
