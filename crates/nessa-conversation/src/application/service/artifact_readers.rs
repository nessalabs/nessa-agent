use super::artifact_library::{Admissions, Reached};
use super::artifacts::store_error;
use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::{application::AccessAction, domain::ConversationRefusal};
use nessa_artifacts::application::{Artifact, ArtifactVersion};
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, PublishedFile};

impl ConversationService {
    pub async fn readable_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        caller.actor()?;
        let store = self.artifacts()?;
        let artifact = store
            .artifact(id)
            .await
            .map_err(store_error)?
            .ok_or(ConversationError::ArtifactNotFound)?;
        let mut unsure = match self.owned_reach(caller, &artifact.owner, &mut Admissions::default())
        {
            Reached::By(_) => return Ok(artifact),
            Reached::Unsure => true,
            Reached::Not => false,
        };
        for link in store.chats(id).await.map_err(store_error)? {
            let Some(record) =
                load_conversation(self.inner.metadata.as_ref(), &link.conversation).await?
            else {
                continue;
            };
            match self.access().admit_to(
                AccessAction::ArtifactRead,
                &record,
                &caller.organization_id,
                &caller.principal_id,
            ) {
                Ok(()) => return Ok(artifact),
                Err(ConversationRefusal::Unavailable) => unsure = true,
                Err(_) => {}
            }
        }
        Err(if unsure {
            ConversationError::Unavailable
        } else {
            ConversationError::ArtifactNotFound
        })
    }

    pub async fn readable_artifact_version(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
        version: u32,
    ) -> Result<(Artifact, ArtifactVersion, Vec<u8>), ConversationError> {
        let artifact = self.readable_artifact(caller, id).await?;
        let (version, bytes) = self
            .artifacts()?
            .read(
                id,
                version,
                0,
                usize::try_from(PublishedFile::MAX_BYTES).unwrap_or(usize::MAX),
            )
            .await
            .map_err(store_error)?;
        Ok((artifact, version, bytes))
    }
}
