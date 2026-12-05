use std::sync::Arc;

use nessa_auth::domain::{AppNamespace, OrganizationId, Owner};
use nessa_conversation::application::{AccessDecision, EgressAsk, SandboxEgressPolicyEvaluator};
use nessa_sandbox::application::{EgressCandidate, EgressError, EgressHostPolicy};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxConversation {
    pub owner: Owner,
    pub app_namespace: AppNamespace,
    pub deleted: bool,
}

pub trait SandboxConversations: Send + Sync + 'static {
    fn conversation(&self, conversation: &str) -> Result<Option<SandboxConversation>, EgressError>;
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

impl EgressHostPolicy for CedarEgressHosts {
    fn admits(&self, conversation: &str, candidate: &EgressCandidate) -> Result<bool, EgressError> {
        let Some(facts) = self.conversations.conversation(conversation)? else {
            return Ok(false);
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
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(nessa_conversation::application::AccessDenial::Unavailable) => {
                Err(EgressError(
                    "the sandbox egress policy could not decide".to_owned(),
                ))
            }
            AccessDecision::Deny(_) => Ok(false),
        }
    }
}
