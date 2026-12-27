use crate::artifact_readers::ArtifactReach;
use crate::artifacts::store_error;
use crate::ChatArtifacts;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Marked, OpenedMark};
use nessa_chat_ports::{ChatArtifactAction, ChatCaller, ChatPortError};

pub const OPENED_MARK_FORWARD_MS: u64 = 60_000;

impl ChatArtifacts {
    pub async fn artifact_opened(
        &self,
        caller: &ChatCaller,
        reach: &ArtifactReach,
        artifact: &ArtifactId,
    ) -> Result<bool, ChatPortError> {
        let _admission = self.facts().admit().await?;
        caller.actor()?;
        let store = self.artifacts()?;
        self.reached_artifact(ChatArtifactAction::ArtifactRead, reach, caller, *artifact)
            .await?;
        let marked = store
            .mark_opened(OpenedMark {
                person: caller.principal_id.as_str().to_owned(),
                artifact: *artifact,
                at_ms: self.facts().now_ms(),
                forward_ms: OPENED_MARK_FORWARD_MS,
            })
            .await
            .map_err(store_error)?;
        Ok(marked == Marked::Written)
    }
}
