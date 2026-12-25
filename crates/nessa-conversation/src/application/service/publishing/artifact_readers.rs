use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use super::artifact_comments::CommentReader;
use super::artifacts::store_error;
use crate::{
    application::{
        AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
        RequestShape,
    },
    domain::ConversationRefusal,
};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_artifacts::application::{Artifact, ArtifactOwner, ArtifactVersion};
use nessa_auth::{
    application::{app_credential::is_app_principal, owner_moves::OwnersSteady},
    domain::AppNamespace,
};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactReach {
    Chat(ConversationId, CommentReader),
    Artifact,
}

#[must_use = "a change is admitted only while this is held"]
pub struct ArtifactAdmission {
    _steady: OwnersSteady,
}

impl ConversationService {
    pub(in crate::application::service) fn may_on_owned(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
    ) -> Result<bool, ConversationError> {
        self.may_through(action, caller, &AppNamespace::DEFAULT, owner)
    }

    pub(in crate::application::service) fn may_through(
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

    pub(in crate::application::service) async fn artifact_there(
        &self,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        self.artifacts()?
            .artifact(id)
            .await
            .map_err(store_error)?
            .ok_or(ConversationError::ArtifactNotFound)
    }

    pub(in crate::application::service) async fn reached_artifact(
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
        self.admit_to_artifact(action, caller, artifact).await
    }

    async fn admit_to_artifact(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        artifact: Artifact,
    ) -> Result<Artifact, ConversationError> {
        let mut unsure = match self.may_on_owned(action, caller, &artifact.owner) {
            Ok(true) => return Ok(artifact),
            Ok(false) => false,
            Err(_) => true,
        };
        for link in self
            .artifacts()?
            .chats(artifact.id)
            .await
            .map_err(store_error)?
        {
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

    pub(in crate::application::service) async fn admit_artifact_change(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<ArtifactAdmission, ConversationError> {
        let steady = self.inner.owner_moves.steady().await;
        self.admit_owned(action, caller, id, &steady).await?;
        Ok(ArtifactAdmission { _steady: steady })
    }

    pub(in crate::application::service) async fn admit_artifact_deletion(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<ArtifactAdmission, ConversationError> {
        let action = AccessAction::ArtifactDelete;
        if !is_app_principal(&caller.principal_id) {
            return self.admit_artifact_change(action, caller, id).await;
        }
        let steady = self.inner.owner_moves.steady().await;
        let (artifact, behind) = self.artifact_as_owned(id, &steady).await?;
        let made_in = artifact
            .made_in
            .as_ref()
            .ok_or(ConversationError::ArtifactNotFound)?;
        self.admit_chat_of_link(action, caller, made_in)
            .await
            .map_err(|error| match error {
                ConversationError::NotFound | ConversationError::Deleted => {
                    ConversationError::ArtifactNotFound
                }
                error => error,
            })?;
        self.settle(caller, behind, &artifact.owner).await?;
        Ok(ArtifactAdmission { _steady: steady })
    }

    pub(in crate::application::service) async fn admit_owned(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        id: ArtifactId,
        steady: &OwnersSteady,
    ) -> Result<(), ConversationError> {
        let (artifact, behind) = self.artifact_as_owned(id, steady).await?;
        if !self.may_on_owned(action, caller, &artifact.owner)? {
            return Err(ConversationError::ArtifactNotFound);
        }
        self.settle(caller, behind, &artifact.owner).await
    }

    pub(in crate::application::service) async fn admit_comment(
        &self,
        reach: &ArtifactReach,
        caller: &ConversationCaller,
        id: ArtifactId,
        steady: &OwnersSteady,
    ) -> Result<Artifact, ConversationError> {
        if *reach != ArtifactReach::Artifact {
            return self
                .reached_artifact(AccessAction::ArtifactComment, reach, caller, id)
                .await;
        }
        caller.actor()?;
        let (artifact, behind) = self.artifact_as_owned(id, steady).await?;
        let artifact = self
            .admit_to_artifact(AccessAction::ArtifactComment, caller, artifact)
            .await?;
        self.settle(caller, behind, &artifact.owner).await?;
        Ok(artifact)
    }

    pub(in crate::application::service) async fn artifact_as_owned(
        &self,
        id: ArtifactId,
        _steady: &OwnersSteady,
    ) -> Result<(Artifact, Option<ConversationId>), ConversationError> {
        let mut artifact = self.artifact_there(id).await?;
        let Some(chat) = artifact.made_in.clone() else {
            return Ok((artifact, None));
        };
        match load_conversation(self.inner.metadata.as_ref(), &chat).await? {
            Some(record) if record.owner() != &artifact.owner.owner => {
                artifact.owner.owner = record.owner().clone();
                Ok((artifact, Some(chat)))
            }
            _ => Ok((artifact, None)),
        }
    }

    async fn settle(
        &self,
        caller: &ConversationCaller,
        behind: Option<ConversationId>,
        owner: &ArtifactOwner,
    ) -> Result<(), ConversationError> {
        match behind {
            Some(chat) => self.move_artifacts(caller, &chat, &owner.owner).await,
            None => Ok(()),
        }
    }

    pub async fn artifact_through(
        &self,
        reach: &ArtifactReach,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        self.reached_artifact(AccessAction::ArtifactRead, reach, caller, id)
            .await
    }

    pub async fn readable_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        self.artifact_reached(AccessAction::ArtifactRead, caller, id)
            .await
    }

    pub async fn editable_artifact(
        &self,
        caller: &ConversationCaller,
        id: ArtifactId,
    ) -> Result<(Artifact, ArtifactAdmission), ConversationError> {
        caller.actor()?;
        let admitted = self
            .admit_artifact_change(AccessAction::ArtifactEdit, caller, id)
            .await?;
        Ok((self.artifact_there(id).await?, admitted))
    }

    pub fn may_edit_artifacts_of(
        &self,
        caller: &ConversationCaller,
        owner: &ArtifactOwner,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        if self.may_on_owned(AccessAction::ArtifactEdit, caller, owner)? {
            Ok(())
        } else {
            Err(ConversationError::ArtifactNotFound)
        }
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
