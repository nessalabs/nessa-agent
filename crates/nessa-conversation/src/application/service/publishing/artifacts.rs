use super::super::chat_ports::{app_of_namespace, from_port_error, ChatFactsHost};
use super::super::{load_conversation, supervised, ConversationService};
use crate::application::{
    AccessAction, AttachmentRelease, AttachmentReleaseCause, ConversationCaller, ConversationError,
    FolderFiles, HeldRange, HeldRangeError, RequestedConversation,
};
use crate::domain::{ChannelId, Conversation, ConversationDeletion};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_engine::agent_execution::sessions::SessionManager;
use nessa_agent_ports::agent_execution::{
    commands::CreationFailure,
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, PublishedFile},
};
use nessa_artifacts::{application::Written, domain::CommentAuthor};
use nessa_auth::domain::{Owner, PrincipalId};
use nessa_chat_ports::{
    ChatAppArtifactSave, ChatCaller, ChatDeleted, ChatDeletionDisposition, ChatFacts, ChatParts,
    ChatPortError, ChatRevise, ChatRevisePreflight, ChatWritten, DisabledChatParts, OwnerChanged,
    ProjectLeft, ReadHeldBytes,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::ConversationView;
use nessa_types::app_identity::ExtensionAppId;
use std::sync::Arc;

pub const MAX_APP_ARTIFACT_BYTES: usize = 8 * 1024;
const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
const APP_ARTIFACT_TYPES: [&str; 2] = ["text/markdown", "text/plain"];

#[derive(Debug)]
pub enum ReadFolderFileError {
    Elsewhere,
    NoFolder,
    Folder(crate::application::FolderFileRefusal),
    Unavailable,
}

impl ReadFolderFileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Elsewhere => "elsewhere",
            Self::NoFolder => "no_folder",
            Self::Folder(refusal) => refusal.code(),
            Self::Unavailable => "publish_unavailable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRevise {
    pub artifact: ArtifactId,
    pub base_version: u32,
    pub digest: String,
    pub size: u64,
    pub replace: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppArtifactSave {
    pub app: ExtensionAppId,
    pub person: PrincipalId,
    pub name: String,
    pub media_type: String,
    pub content: Vec<u8>,
}

impl AppArtifactSave {
    pub fn checked(&self) -> Result<(ArtifactName, MediaType), ConversationError> {
        let name =
            ArtifactName::new(self.name.clone()).map_err(|_| ConversationError::InvalidInput)?;
        if !APP_ARTIFACT_TYPES.contains(&self.media_type.as_str())
            || self.content.is_empty()
            || self.content.len() > MAX_APP_ARTIFACT_BYTES
        {
            return Err(ConversationError::InvalidInput);
        }
        let media_type =
            MediaType::parse(&self.media_type).map_err(|_| ConversationError::InvalidInput)?;
        Ok((name, media_type))
    }
}

fn written_from_port(written: ChatWritten) -> Written {
    Written {
        id: written.id,
        version: written.version,
        change: written.change,
        added: written.added,
    }
}

impl ConversationService {
    pub fn facts(&self) -> Arc<dyn ChatFacts> {
        Arc::new(ChatFactsHost::new(self.inner.clone()))
    }

    pub fn bind_chat_parts(&self, parts: Arc<dyn ChatParts>) {
        let _ = self.parts.set(parts);
    }

    pub fn disable_artifacts(&self) {
        let _ = self.parts.set(Arc::new(DisabledChatParts));
    }

    pub(in crate::application::service) fn chat_parts(
        &self,
    ) -> Result<&Arc<dyn ChatParts>, ConversationError> {
        self.parts.get().ok_or(ConversationError::MethodUnavailable)
    }

    pub(in crate::application::service) fn folder_files(&self) -> Option<Arc<dyn FolderFiles>> {
        self.inner.publishing.folder_files.get().cloned()
    }

    pub fn bind_folder_files(&self, files: Arc<dyn FolderFiles>) {
        let _ = self.inner.publishing.folder_files.set(files);
    }

    pub async fn read_folder_file(
        &self,
        source: &crate::application::AgentToolSource,
        path: &str,
        most: usize,
    ) -> Result<Vec<u8>, ReadFolderFileError> {
        let files = self
            .folder_files()
            .ok_or(ReadFolderFileError::Unavailable)?;
        let folder = match self
            .conversation_folder(&source.source)
            .await
            .map_err(|_| ReadFolderFileError::Unavailable)?
        {
            super::super::ConversationFolder::Folder(folder) => folder,
            super::super::ConversationFolder::Elsewhere => {
                return Err(ReadFolderFileError::Elsewhere)
            }
            super::super::ConversationFolder::Missing => return Err(ReadFolderFileError::NoFolder),
        };
        let too_large = || ReadFolderFileError::Folder(crate::application::FolderFileRefusal::TooLarge);
        let mut file = files
            .open(&folder, path)
            .await
            .map_err(ReadFolderFileError::Folder)?;
        if file.size > most as u64 {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = file.chunks.next().await.map_err(ReadFolderFileError::Folder)? {
            if bytes.len() + chunk.len() > most {
                return Err(too_large());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    pub(in crate::application::service) async fn admit_chat_of_link(
        &self,
        action: AccessAction,
        caller: &ConversationCaller,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), chat)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            action,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        Ok(())
    }

    pub(in crate::application::service) fn bind_shown_artifacts(
        &self,
        id: &ConversationId,
        manager: &SessionManager,
    ) {
        if let Some(parts) = self.parts.get() {
            if let Some(shown) = parts.shown_artifacts(id) {
                manager.bind_shown_artifacts(shown);
            }
        }
    }

    pub(in crate::application::service) async fn show_artifacts(
        &self,
        id: &ConversationId,
        view: &mut ConversationView,
    ) {
        if let Some(parts) = self.parts.get() {
            parts.show_in_view(id, view).await;
        }
    }

    pub(in crate::application::service) async fn release_artifacts(
        &self,
        record: &Conversation,
        deletion: &ConversationDeletion,
        by: &ActionContext,
    ) -> Result<(), ConversationError> {
        let parts = self.chat_parts()?;
        let event = ChatDeleted {
            conversation: record.id().clone(),
            owner: record.owner().clone(),
            app: app_of_namespace(record.app_namespace()),
            disposition: if deletion.takes_artifacts() {
                ChatDeletionDisposition::DeleteArtifacts
            } else {
                ChatDeletionDisposition::KeepArtifacts
            },
            by: by.clone(),
            requested_at_ms: deletion.requested_at_ms(),
        };
        parts.chat_deleted(&event).await.map_err(from_port_error)
    }

    pub(in crate::application::service) async fn move_artifacts(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        to: &Owner,
    ) -> Result<(), ConversationError> {
        let parts = self.chat_parts()?;
        let event = OwnerChanged {
            conversation: id.clone(),
            to: to.clone(),
            by: caller.actor()?,
            moved_at_ms: self.inner.clock.unix_milliseconds(),
        };
        parts.owner_changed(&event).await.map_err(from_port_error)
    }

    pub(in crate::application::service) async fn empty_project(
        &self,
        caller: &ConversationCaller,
        channel: &ChannelId,
    ) -> Result<(), ConversationError> {
        if channel.is_default() {
            return Ok(());
        }
        let parts = self.chat_parts()?;
        let event = ProjectLeft {
            project_id: channel.as_str().to_owned(),
            by: caller.actor()?,
            left_at_ms: self.inner.clock.unix_milliseconds(),
        };
        parts.leave_project(&event).await.map_err(from_port_error)
    }

    pub(in crate::application::service) async fn delete_owned_artifacts(
        &self,
        caller: &ConversationCaller,
        owner: &Owner,
    ) -> Result<(), ConversationError> {
        let parts = self.chat_parts()?;
        let caller = ChatCaller::from(caller);
        parts
            .owner_deleted(&caller, owner)
            .await
            .map_err(from_port_error)
    }

    pub(in crate::application::service) async fn link_asked_artifact(
        &self,
        chat: &ConversationId,
        caller: &ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<(), ConversationError> {
        let parts = self.chat_parts()?;
        let caller = ChatCaller::from(caller);
        parts
            .link_asked_artifact(chat, &caller, artifact)
            .await
            .map_err(from_port_error)
    }

    pub(in crate::application::service) async fn thread_held(
        &self,
        id: &ConversationId,
        artifact: &ArtifactId,
        thread: &str,
    ) -> Result<bool, ConversationError> {
        let parts = self.chat_parts()?;
        parts
            .thread_held(id, *artifact, thread)
            .await
            .map_err(from_port_error)
    }

    pub(in crate::application::service) async fn linked_artifacts(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<nessa_chat_ports::LinkedChatArtifact>, ConversationError> {
        let Some(parts) = self.parts.get() else {
            return Ok(Vec::new());
        };
        parts.linked_artifacts(id).await.map_err(from_port_error)
    }

    pub(in crate::application::service) async fn read_linked_artifact(
        &self,
        id: &ConversationId,
        artifact: ArtifactId,
        version: Option<u32>,
        max_bytes: usize,
    ) -> Result<nessa_chat_ports::ReadLinkedArtifact, ConversationError> {
        let parts = self.chat_parts()?;
        parts
            .read_linked_artifact(id, artifact, version, max_bytes)
            .await
            .map_err(from_port_error)
    }

    pub(in crate::application::service) async fn artifact_version_numbers(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<Vec<u32>, ConversationError> {
        let parts = self.chat_parts()?;
        let caller = ChatCaller::from(caller);
        parts
            .artifact_version_numbers(id, &caller, artifact)
            .await
            .map_err(from_port_error)
    }

    pub async fn revise(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        ask: ArtifactRevise,
    ) -> Result<Written, ConversationError> {
        let service = self.clone();
        supervised(async move { service.revise_admitted(id, caller, ask).await }).await
    }

    async fn revise_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        ask: ArtifactRevise,
    ) -> Result<Written, ConversationError> {
        caller.actor()?;
        let _admission = self.admit().await?;
        let parts = self.chat_parts()?.clone();
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRevise,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(ConversationError::Unavailable)?;
        let owner = ConversationCaller::owner_of(&record, "revise", "revise")?.principal_id;
        let digest =
            Sha256Digest::parse(&ask.digest).map_err(|_| ConversationError::InvalidInput)?;
        let port_ask = ChatRevise {
            conversation: id.clone(),
            caller: ChatCaller::from(&caller),
            artifact: ask.artifact,
            base_version: ask.base_version,
            digest: ask.digest,
            size: ask.size,
            replace: ask.replace,
        };
        let media_type = match parts
            .revise_preflight(&port_ask)
            .await
            .map_err(from_port_error)?
        {
            ChatRevisePreflight::AlreadyWritten(written) => return Ok(written_from_port(written)),
            ChatRevisePreflight::Ready { media_type } => {
                MediaType::parse(&media_type).map_err(|_| ConversationError::InvalidInput)?
            }
        };
        let file = PublishedFile::new(digest, media_type, ask.size)
            .map_err(|_| ConversationError::InvalidInput)?;
        let live = self.resolve(&id, &Self::opener(&record, &caller)?).await?;
        let read_attachments = attachments.clone();
        let read_org = caller.organization_id.clone();
        let read_owner = owner.as_str().to_owned();
        let read_chat = id.clone();
        let read_file = file.clone();
        let read_bytes: ReadHeldBytes = Box::new(move || {
            Box::pin(async move {
                read_attachments
                    .read_held_whole(HeldRange {
                        organization_id: read_org,
                        principal_id: read_owner,
                        conversation_id: read_chat,
                        file: read_file,
                        offset: 0,
                        max_bytes: MAX_DOCUMENT_BYTES,
                    })
                    .await
                    .map_err(|error| match error {
                        HeldRangeError::NotHeld => ChatPortError::AttachmentNotFound,
                        HeldRangeError::Busy | HeldRangeError::Unavailable => {
                            ChatPortError::Unavailable
                        }
                    })
            })
        });
        let outcome = parts
            .revise_artifact(port_ask, read_bytes)
            .await
            .map_err(from_port_error);
        let released = live
            .agent
            .session()
            .release_unnamed(&file, |file| {
                let attachments = attachments.clone();
                let release = AttachmentRelease {
                    organization_id: caller.organization_id.clone(),
                    conversation_id: id.clone(),
                    cause: AttachmentReleaseCause::RevisionSettled,
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    correlation_id: caller.action_id.clone(),
                };
                async move { attachments.release_file(release, &file).await }
            })
            .await;
        if let Some(Err(error)) = released {
            tracing::warn!(conversation = %id, ?error, "a revision's upload was not let go of");
        }
        Ok(written_from_port(outcome?))
    }

    pub async fn save_for_app_in_chat(
        &self,
        id: ConversationId,
        chat: ConversationCaller,
        requested: RequestedConversation,
        caller: ConversationCaller,
        save: AppArtifactSave,
    ) -> Result<Result<Written, ConversationError>, CreationFailure<ConversationError>> {
        caller.actor().map_err(CreationFailure::Target)?;
        Ok(self
            .create_then_while_unfenced(
                id.clone(),
                chat,
                requested,
                &caller,
                self.save_for_app(id, caller.clone(), save),
            )
            .await?
            .and_then(|saved| saved))
    }

    pub async fn save_for_app(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        save: AppArtifactSave,
    ) -> Result<Written, ConversationError> {
        let service = self.clone();
        supervised(async move { service.save_for_app_admitted(id, caller, save).await }).await
    }

    async fn save_for_app_admitted(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        save: AppArtifactSave,
    ) -> Result<Written, ConversationError> {
        let _admission = self.admit().await?;
        let parts = self.chat_parts()?.clone();
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::Act,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        ConversationCaller::owner_of(
            &record,
            CommentAuthor::app_surface(&save.app),
            caller.action_id.clone(),
        )
        .and_then(|person| match person.principal_id == save.person {
            true => person.actor(),
            false => Err(ConversationError::NotFound),
        })?;
        let (name, _) = save.checked()?;
        let live = self.resolve(&id, &caller).await?;
        let written = parts
            .save_app_artifact(ChatAppArtifactSave {
                conversation: id.clone(),
                caller: ChatCaller::from(&caller),
                app: save.app,
                person: save.person,
                name: save.name,
                media_type: save.media_type,
                content: save.content,
            })
            .await
            .map_err(from_port_error)?;
        live.agent
            .session()
            .save_retained_lease_records()
            .await
            .map_err(ConversationError::Storage)?;
        self.summarize_saved(&id, name.as_str()).await;
        Ok(written_from_port(written))
    }
}
