use std::sync::Arc;

use async_trait::async_trait;

use nessa_auth_ports::domain::{AppNamespace, OrganizationId, Owner};
use nessa_conversation::application::{
    AccessDecision, AccessDenial, EgressAsk, SandboxEgressPolicyEvaluator,
};
use nessa_sandbox::application::{EgressCandidate, EgressError, EgressHostPolicy, EgressVerdict};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxConversation {
    pub owner: Owner,
    pub app_namespace: AppNamespace,
    pub deleted: bool,
}

#[async_trait]
pub trait SandboxConversations: Send + Sync + 'static {
    async fn conversation(
        &self,
        conversation: &str,
    ) -> Result<Option<SandboxConversation>, EgressError>;
}

pub struct CedarEgressHosts {
    organization: OrganizationId,
    conversations: Arc<dyn SandboxConversations>,
    policy: Arc<dyn SandboxEgressPolicyEvaluator>,
}

impl CedarEgressHosts {
    pub fn new(
        organization: OrganizationId,
        conversations: Arc<dyn SandboxConversations>,
        policy: Arc<dyn SandboxEgressPolicyEvaluator>,
    ) -> Self {
        Self {
            organization,
            conversations,
            policy,
        }
    }
}

#[async_trait]
impl EgressHostPolicy for CedarEgressHosts {
    async fn decide(
        &self,
        conversation: &str,
        candidate: &EgressCandidate,
    ) -> Result<EgressVerdict, EgressError> {
        let Some(facts) = self.conversations.conversation(conversation).await? else {
            return Ok(EgressVerdict::NoConversation);
        };
        let decision = self.policy.evaluate_egress(&EgressAsk {
            organization: &self.organization,
            owner: &facts.owner,
            app_namespace: &facts.app_namespace,
            deleted: facts.deleted,
            host: candidate.host.as_str(),
            port: candidate.port,
            origin: candidate.origin.as_str(),
        });
        Ok(match decision {
            AccessDecision::Allow { policies } => EgressVerdict::Allowed { policies },
            AccessDecision::Deny(AccessDenial::Forbidden { policies }) => {
                EgressVerdict::Forbidden { policies }
            }
            AccessDecision::Deny(AccessDenial::NotPermitted) => EgressVerdict::NotPermitted,
            AccessDecision::Deny(AccessDenial::Unavailable) => EgressVerdict::Unavailable,
        })
    }
}
