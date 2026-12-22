use super::artifacts::store_error;
use super::{supervised, ConversationService};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessResource, ConversationCaller, ConversationError,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

impl ConversationService {
    pub async fn unpublish(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        supervised(async move { service.unpublish_admitted(id, caller, artifact).await }).await
    }

    async fn unpublish_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        let _admission = self.admit().await?;
        let admitted = self
            .admit_change(AccessAction::ArtifactUnpublish, &id, &caller)
            .await?;
        let record = &admitted.record;
        let store = self.artifacts()?;
        let at_ms = self.inner.clock.unix_milliseconds();
        if store
            .artifact(artifact)
            .await
            .map_err(store_error)?
            .is_none()
        {
            return store
                .delete(artifact, actor, at_ms)
                .await
                .map(drop)
                .map_err(store_error);
        }
        let listed = match self.linked_artifact(&id, artifact).await {
            Err(ConversationError::ArtifactNotFound) => {
                return store
                    .unlink(artifact, id, actor, at_ms)
                    .await
                    .map(drop)
                    .map_err(store_error);
            }
            listed => listed?,
        };
        let ask = AccessAsk {
            resource: AccessResource::Artifact {
                owner: &listed.owner.owner,
                app_namespace: &listed.owner.app,
            },
            ..AccessAsk::person_in(
                AccessAction::ArtifactEdit,
                record,
                &caller.organization_id,
                &caller.principal_id,
                record.app_namespace(),
            )
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => {
                let removed = store
                    .delete(artifact, actor, at_ms)
                    .await
                    .map_err(store_error)?;
                for chat in removed.outcome.chats {
                    self.inner.live_changes.publish(&chat);
                }
            }
            AccessDecision::Deny(crate::application::AccessDenial::Unavailable) => {
                return Err(ConversationError::Unavailable)
            }
            AccessDecision::Deny(_) => {
                store
                    .unlink(artifact, id.clone(), actor, at_ms)
                    .await
                    .map_err(store_error)?;
                self.inner.live_changes.publish(&id);
            }
        }
        Ok(())
    }
}
