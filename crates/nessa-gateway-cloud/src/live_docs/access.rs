use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::ArtifactStore;
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator, RequestShape,
};
use nessa_docs::application::{self as docs, DocAccess};
use nessa_docs::domain::{Caller, DocId};
use std::sync::Arc;

pub struct ArtifactAccess {
    store: ArtifactStore,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
}

impl ArtifactAccess {
    pub fn new(store: ArtifactStore, policy: Arc<dyn ConversationAccessPolicyEvaluator>) -> Self {
        Self { store, policy }
    }
}

#[async_trait]
impl DocAccess for ArtifactAccess {
    async fn may(&self, doc: &DocId, caller: &Caller, ask: docs::AccessAsk) -> Option<bool> {
        let (Ok(id), Ok(principal)) = (
            ArtifactId::parse(doc.as_str()),
            PrincipalId::new(caller.author.person.as_str()),
        ) else {
            return Some(false);
        };
        let artifact = match self.store.artifact(id).await {
            Ok(Some(artifact)) => artifact,
            Ok(None) => return Some(false),
            Err(error) => {
                tracing::warn!(%doc, %error, "who may open a live document is not known");
                return None;
            }
        };
        let decision = self.policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization,
                principal: &principal,
                app_namespace: &caller.app,
            },
            action: match ask {
                docs::AccessAsk::Read => AccessAction::ArtifactRead,
                docs::AccessAsk::Write => AccessAction::ArtifactEdit,
            },
            resource: AccessResource::Artifact {
                owner: &artifact.owner.owner,
                app_namespace: &artifact.owner.app,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Some(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => None,
            AccessDecision::Deny(_) => Some(false),
        }
    }
}
