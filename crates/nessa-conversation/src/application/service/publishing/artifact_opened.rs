use super::super::{ConversationCaller, ConversationError, ConversationService};
use super::artifact_readers::ArtifactReach;
use super::artifacts::store_error;
use crate::application::AccessAction;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Marked, OpenedMark};

pub const OPENED_MARK_FORWARD_MS: u64 = 60_000;

impl ConversationService {
    pub async fn artifact_opened(
        &self,
        caller: &ConversationCaller,
        reach: &ArtifactReach,
        artifact: &ArtifactId,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        self.reached_artifact(AccessAction::ArtifactRead, reach, caller, *artifact)
            .await?;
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
