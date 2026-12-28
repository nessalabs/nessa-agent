use async_trait::async_trait;
use nessa_agent_launch::protocol::Payer;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::ConversationId;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

pub const MAX_TEAM_MODELS: usize = 512;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamModel {
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub display_name: String,
}

#[derive(Clone, Copy, Debug)]
pub struct PaidModel<'a> {
    pub organization: &'a OrganizationId,
    pub payer: &'a Payer,
    pub agent: AgentId,
    pub model: &'a ConversationModelId,
}

#[async_trait]
pub trait TeamModels: Send + Sync {
    async fn list(
        &self,
        organization: &OrganizationId,
        agent: AgentId,
        payer: Option<&Payer>,
    ) -> Result<Vec<TeamModel>, TeamStoreError>;

    async fn offers(&self, paid: PaidModel<'_>) -> bool;

    async fn record_refusal(
        &self,
        paid: PaidModel<'_>,
        conversation: &ConversationId,
        initiator: &ActionContext,
    ) -> Result<(), TeamStoreError>;
}
