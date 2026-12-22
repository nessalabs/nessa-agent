use super::artifact_library::{Admissions, Reached};
use super::artifacts::store_error;
use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::{
    application::{
        AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
        RequestShape,
    },
    domain::ConversationRefusal,
};
use nessa_artifacts::application::{Artifact, ArtifactOwner, ArtifactVersion};
use nessa_auth::domain::AppNamespace;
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

    pub async fn editable_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        let artifact = self.readable_artifact(caller, id).await?;
        self.may_edit_artifacts_of(caller, &artifact.owner)?;
        Ok(artifact)
    }

    pub fn may_read_artifacts_of(
        &self,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        match self.owned_reach(caller, owner, &mut Admissions::default()) {
            Reached::By(_) => Ok(()),
            Reached::Unsure => Err(ConversationError::Unavailable),
            Reached::Not => Err(ConversationError::ArtifactNotFound),
        }
    }

    pub fn may_edit_artifacts_of(
        &self,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        match self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::ArtifactEdit,
            resource: AccessResource::Artifact {
                owner: &owner.owner,
                app_namespace: &owner.app,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        }) {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Err(ConversationError::ArtifactNotFound),
        }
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
