use super::artifacts::store_error;
use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::AccessAction;
use nessa_artifacts::application::{Marked, OpenedMark};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

pub const OPENED_MARK_FORWARD_MS: u64 = 60_000;

impl ConversationService {
    pub async fn artifact_opened(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRead,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        self.linked_artifact(id, *artifact).await?;
        let marked = store
            .mark_opened(OpenedMark {
                person: caller.principal_id.as_str().to_owned(),
                artifact: *artifact,
                at_ms: self.inner.clock.unix_milliseconds(),
                forward_ms: OPENED_MARK_FORWARD_MS,
            })
            .await
            .map_err(store_error)?;
        Ok(marked == Marked::Written)
    }
}
