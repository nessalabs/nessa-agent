use crate::artifact_comments::CommentReader;
use crate::artifacts::{app_from_namespace, store_error};
use crate::ChatArtifacts;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, PublishedFile};
use nessa_artifacts::application::{Artifact, ArtifactOwner, ArtifactVersion};
use nessa_auth_ports::application::app_credential::is_app_principal;
use nessa_chat_ports::{ChatArtifactAction, ChatCaller, ChatOwnersSteady, ChatPortError};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArtifactReach {
    Chat(ConversationId, CommentReader),
    Artifact,
}

#[must_use = "a change is admitted only while this is held"]
pub struct ArtifactAdmission {
    _steady: ChatOwnersSteady,
}

impl ChatArtifacts {
    pub(crate) fn may_on_owned(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        owner: &ArtifactOwner,
    ) -> Result<bool, ChatPortError> {
        self.facts().may_on_artifact(
            action,
            caller,
            None,
            &owner.owner,
            app_from_namespace(&owner.app),
        )
    }

    pub(crate) fn may_through(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        owner: &ArtifactOwner,
    ) -> Result<bool, ChatPortError> {
        let app = app_from_namespace(&owner.app);
        self.facts()
            .may_on_artifact(action, caller, app, &owner.owner, app)
    }

    pub(crate) async fn artifact_there(&self, id: ArtifactId) -> Result<Artifact, ChatPortError> {
        self.artifacts()?
            .artifact(id)
            .await
            .map_err(store_error)?
            .ok_or(ChatPortError::ArtifactNotFound)
    }

    pub(crate) async fn reached_artifact(
        &self,
        action: ChatArtifactAction,
        reach: &ArtifactReach,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ChatPortError> {
        match reach {
            ArtifactReach::Chat(chat, reader) => {
                if *reader == CommentReader::Checked {
                    self.facts().admit_chat(action, chat, caller, true).await?;
                } else {
                    self.facts()
                        .conversation_owner(chat)
                        .await?
                        .ok_or(ChatPortError::NotFound)?;
                }
                self.linked_artifact(chat, id).await
            }
            ArtifactReach::Artifact => self.artifact_reached(action, caller, id).await,
        }
    }

    async fn artifact_reached(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ChatPortError> {
        caller.actor()?;
        let artifact = self.artifact_there(id).await?;
        self.admit_to_artifact(action, caller, artifact).await
    }

    async fn admit_to_artifact(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        artifact: Artifact,
    ) -> Result<Artifact, ChatPortError> {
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
            match self
                .facts()
                .admit_chat(action, &link.conversation, caller, false)
                .await
            {
                Ok(_) => return Ok(artifact),
                Err(ChatPortError::Unavailable) => unsure = true,
                Err(
                    ChatPortError::NotFound | ChatPortError::Deleted | ChatPortError::Unauthorized,
                ) => {}
                Err(error) => return Err(error),
            }
        }
        Err(if unsure {
            ChatPortError::Unavailable
        } else {
            ChatPortError::ArtifactNotFound
        })
    }

    pub(crate) async fn admit_artifact_change(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<ArtifactAdmission, ChatPortError> {
        let steady = self.facts().owners_steady().await;
        self.admit_owned(action, caller, id, &steady).await?;
        Ok(ArtifactAdmission { _steady: steady })
    }

    pub(crate) async fn admit_artifact_deletion(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<ArtifactAdmission, ChatPortError> {
        let action = ChatArtifactAction::ArtifactDelete;
        if !is_app_principal(&caller.principal_id) {
            return self.admit_artifact_change(action, caller, id).await;
        }
        let steady = self.facts().owners_steady().await;
        let (artifact, behind) = self.artifact_as_owned(id, &steady).await?;
        let made_in = artifact
            .made_in
            .as_ref()
            .ok_or(ChatPortError::ArtifactNotFound)?;
        self.admit_chat_of_link(action, caller, made_in)
            .await
            .map_err(|error| match error {
                ChatPortError::NotFound | ChatPortError::Deleted | ChatPortError::Unauthorized => {
                    ChatPortError::ArtifactNotFound
                }
                error => error,
            })?;
        self.settle(caller, behind, &artifact.owner).await?;
        Ok(ArtifactAdmission { _steady: steady })
    }

    pub(crate) async fn admit_owned(
        &self,
        action: ChatArtifactAction,
        caller: &ChatCaller,
        id: ArtifactId,
        steady: &ChatOwnersSteady,
    ) -> Result<(), ChatPortError> {
        let (artifact, behind) = self.artifact_as_owned(id, steady).await?;
        if !self.may_on_owned(action, caller, &artifact.owner)? {
            return Err(ChatPortError::ArtifactNotFound);
        }
        self.settle(caller, behind, &artifact.owner).await
    }

    pub(crate) async fn admit_comment(
        &self,
        reach: &ArtifactReach,
        caller: &ChatCaller,
        id: ArtifactId,
        steady: &ChatOwnersSteady,
    ) -> Result<Artifact, ChatPortError> {
        if *reach != ArtifactReach::Artifact {
            return self
                .reached_artifact(ChatArtifactAction::ArtifactComment, reach, caller, id)
                .await;
        }
        caller.actor()?;
        let (artifact, behind) = self.artifact_as_owned(id, steady).await?;
        let artifact = self
            .admit_to_artifact(ChatArtifactAction::ArtifactComment, caller, artifact)
            .await?;
        self.settle(caller, behind, &artifact.owner).await?;
        Ok(artifact)
    }

    pub(crate) async fn artifact_as_owned(
        &self,
        id: ArtifactId,
        _steady: &ChatOwnersSteady,
    ) -> Result<(Artifact, Option<ConversationId>), ChatPortError> {
        let mut artifact = self.artifact_there(id).await?;
        let Some(chat) = artifact.made_in.clone() else {
            return Ok((artifact, None));
        };
        match self.facts().conversation_owner(&chat).await? {
            Some(record) if record.owner != artifact.owner.owner => {
                artifact.owner.owner = record.owner;
                Ok((artifact, Some(chat)))
            }
            _ => Ok((artifact, None)),
        }
    }

    async fn settle(
        &self,
        caller: &ChatCaller,
        behind: Option<ConversationId>,
        owner: &ArtifactOwner,
    ) -> Result<(), ChatPortError> {
        match behind {
            Some(chat) => self.move_artifacts(caller, &chat, &owner.owner).await,
            None => Ok(()),
        }
    }

    pub async fn artifact_through(
        &self,
        reach: &ArtifactReach,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ChatPortError> {
        self.reached_artifact(ChatArtifactAction::ArtifactRead, reach, caller, id)
            .await
    }

    pub async fn readable_artifact(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<Artifact, ChatPortError> {
        self.artifact_reached(ChatArtifactAction::ArtifactRead, caller, id)
            .await
    }

    pub async fn editable_artifact(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
    ) -> Result<(Artifact, ArtifactAdmission), ChatPortError> {
        caller.actor()?;
        let admitted = self
            .admit_artifact_change(ChatArtifactAction::ArtifactEdit, caller, id)
            .await?;
        Ok((self.artifact_there(id).await?, admitted))
    }

    pub fn may_edit_artifacts_of(
        &self,
        caller: &ChatCaller,
        owner: &ArtifactOwner,
    ) -> Result<(), ChatPortError> {
        caller.actor()?;
        if self.may_on_owned(ChatArtifactAction::ArtifactEdit, caller, owner)? {
            Ok(())
        } else {
            Err(ChatPortError::ArtifactNotFound)
        }
    }

    pub async fn read_artifact_file(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
        file: &PublishedFile,
        offset: u64,
        max_bytes: usize,
    ) -> Result<Vec<u8>, ChatPortError> {
        self.readable_artifact(caller, id).await?;
        let store = self.artifacts()?;
        let versions = store.versions(id).await.map_err(store_error)?;
        let version = versions
            .iter()
            .find(|version| &version.file == file)
            .ok_or(ChatPortError::ArtifactNotFound)?;
        store
            .read(id, version.number, offset, max_bytes)
            .await
            .map(|(_, bytes)| bytes)
            .map_err(store_error)
    }

    pub async fn readable_artifact_version(
        &self,
        caller: &ChatCaller,
        id: ArtifactId,
        version: u32,
    ) -> Result<(Artifact, ArtifactVersion, Vec<u8>), ChatPortError> {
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
