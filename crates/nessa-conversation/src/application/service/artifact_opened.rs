use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::{AccessAction, Marked, OpenedMark};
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
        let index = self
            .inner
            .artifact_listing
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRead,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let marked = index
            .store()
            .mark_opened(OpenedMark {
                person: caller.principal_id.as_str().to_owned(),
                conversation: id.to_string(),
                artifact: artifact.to_string(),
                at_ms: self.inner.clock.unix_milliseconds(),
                forward_ms: OPENED_MARK_FORWARD_MS,
            })
            .await?;
        Ok(marked == Marked::Written)
    }
}
