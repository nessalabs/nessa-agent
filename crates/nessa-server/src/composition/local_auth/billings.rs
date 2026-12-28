use crate::{
    agents::{
        application::{AgentCredentialKind, AgentCredentialSource},
        infrastructure::LaunchedAgentCredentials,
    },
    conversation::application::{AgentBilling, AgentBillings},
};
use nessa_agent_launch::spec::LaunchAgent;
use nessa_auth::{
    application::ports::AccessError,
    domain::{Owner, OwnerRef},
};
use nessa_session_view::domain::ConversationId;
use nessa_types::agents::AgentId;
use std::sync::Arc;

pub(super) struct LaunchBillings {
    pub(super) credentials: Arc<LaunchedAgentCredentials>,
    pub(super) team_egress: bool,
}

impl AgentBillings for LaunchBillings {
    fn billing(
        &self,
        conversation: Option<&ConversationId>,
        owner: &Owner,
        agent: AgentId,
    ) -> Result<AgentBilling, AccessError> {
        let billed = |kind: Option<AgentCredentialKind>| match kind {
            Some(AgentCredentialKind::ApiKey) => AgentBilling::ApiKey,
            Some(AgentCredentialKind::OAuthToken) | None => AgentBilling::Subscription,
        };
        if let Some(started) = conversation.and_then(|conversation| {
            self.credentials
                .started_with(&conversation.to_string(), agent)
        }) {
            return Ok(billed(started));
        }
        if self.team_egress
            && matches!(owner.subject(), OwnerRef::Group(_))
            && LaunchAgent::of(agent).is_some()
        {
            return Ok(AgentBilling::ApiKey);
        }
        match self.credentials.read(agent) {
            Ok(credential) => Ok(billed(credential.map(|credential| credential.kind()))),
            Err(_) => Err(AccessError::Unavailable),
        }
    }
}
