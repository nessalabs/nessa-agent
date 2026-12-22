use super::artifact_comments::CommentReader;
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
use nessa_auth::{application::owner_moves::OwnersSteady, domain::AppNamespace};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, PublishedFile};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactReach {
    Chat(ConversationId, CommentReader),
    Artifact,
}

#[must_use = "a change is admitted only while this is held"]
pub(super) struct ArtifactAdmission {
    _steady: OwnersSteady,
}

impl ConversationService {
    pub(super) fn may_on_owned(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
    ) -> Result<bool, ConversationError> {
        self.may_through(action, caller, &AppNamespace::DEFAULT, owner)
    }

    pub(super) fn may_through(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        app: &AppNamespace,
        owner: &ArtifactOwner,
    ) -> Result<bool, ConversationError> {
        let decision = self.inner.access_policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: app,
            },
            action,
            resource: AccessResource::Artifact {
                owner: &owner.owner,
                app_namespace: &owner.app,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        match decision {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    pub(super) async fn artifact_there(
        &self,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        self.artifacts()?
            .artifact(id)
            .await
            .map_err(store_error)?
            .ok_or(ConversationError::ArtifactNotFound)
    }

    pub(super) async fn reached_artifact(
        &self,
        action: AccessAction,
        reach: &ArtifactReach,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        match reach {
            ArtifactReach::Chat(chat, reader) => {
                let record = load_conversation(self.inner.metadata.as_ref(), chat)
                    .await?
                    .ok_or(ConversationError::NotFound)?;
                if *reader == CommentReader::Checked {
                    self.access().admit_to(
                        action,
                        &record,
                        &caller.organization_id,
                        caller.answerer(),
                    )?;
                }
                self.linked_artifact(chat, id).await
            }
            ArtifactReach::Artifact => self.artifact_reached(action, caller, id).await,
        }
    }

    async fn artifact_reached(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        caller.actor()?;
        let artifact = self.artifact_there(id).await?;
        let mut unsure = match self.may_on_owned(action, caller, &artifact.owner) {
            Ok(true) => return Ok(artifact),
            Ok(false) => false,
            Err(_) => true,
        };
        for link in self.artifacts()?.chats(id).await.map_err(store_error)? {
            let Some(record) =
                load_conversation(self.inner.metadata.as_ref(), &link.conversation).await?
            else {
                continue;
            };
            match self.access().admit_to(
                action,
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

    pub(super) async fn admit_artifact_change(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<ArtifactAdmission, ConversationError> {
        let steady = self.inner.owner_moves.steady().await;
        self.admit_owned(action, caller, id, &steady).await?;
        Ok(ArtifactAdmission { _steady: steady })
    }

    pub(super) async fn admit_owned(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        id: ArtifactId,
        steady: &OwnersSteady,
    ) -> Result<(), ConversationError> {
        let artifact = self.settled_artifact(caller, id, steady).await?;
        if self.may_on_owned(action, caller, &artifact.owner)? {
            Ok(())
        } else {
            Err(ConversationError::ArtifactNotFound)
        }
    }

    pub(super) async fn admit_comment(
        &self,
        reach: &ArtifactReach,
        caller: &ConversationCaller,
        id: ArtifactId,
        steady: &OwnersSteady,
    ) -> Result<Artifact, ConversationError> {
        if *reach == ArtifactReach::Artifact {
            caller.actor()?;
            self.settled_artifact(caller, id, steady).await?;
        }
        self.reached_artifact(AccessAction::ArtifactComment, reach, caller, id)
            .await
    }

    pub(super) async fn settled_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
        _steady: &OwnersSteady,
    ) -> Result<Artifact, ConversationError> {
        let artifact = self.artifact_there(id).await?;
        let Some(chat) = &artifact.made_in else {
            return Ok(artifact);
        };
        match load_conversation(self.inner.metadata.as_ref(), chat).await? {
            Some(record) if record.owner() != &artifact.owner.owner => {
                self.move_artifacts(caller, chat, record.owner()).await?;
                self.artifact_there(id).await
            }
            _ => Ok(artifact),
        }
    }

    pub async fn readable_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        self.artifact_reached(AccessAction::ArtifactRead, caller, id)
            .await
    }

    pub async fn read_artifact_file(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
        file: &PublishedFile,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, ConversationError> {
        self.readable_artifact(caller, id).await?;
        let store = self.artifacts()?;
        let versions = store.versions(id).await.map_err(store_error)?;
        let version = versions
            .iter()
            .find(|version| &version.file == file)
            .ok_or(ConversationError::ArtifactNotFound)?;
        store
            .read(id, version.number, offset, max_bytes)
            .await
            .map(|(_, bytes)| bytes)
            .map_err(store_error)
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
