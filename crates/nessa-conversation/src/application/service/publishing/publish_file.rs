use super::super::{
    to_its_end, ConversationError, ConversationFolder, ConversationService, LiveConversation,
};
use super::artifacts::{store_error, write_request};
use super::live_documents::{agent_author, is_live, live_request, whole_text, SaveError};
use crate::application::{
    media_type_for, AgentToolSource, FileChunks, FolderFileRefusal, FolderFiles,
};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactName, ArtifactSource, LeaseWrite, PublishedFile},
};
use nessa_artifacts::{
    application::{
        Artifact, ArtifactOwner, ArtifactStoreError, ArtifactWrite, RecordsError, RequestScope,
        VersionAsk, VersionDraft, WriteTarget, WritingChat, Written,
    },
    domain::{Refusal, WholeWriter},
};
use nessa_docs::application::{NewText, Save};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};

pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

pub const MAX_PUBLISHES: usize = 4;

pub const PUBLISH_READ: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedFileAnswer {
    pub written: Written,
    pub name: String,
    pub digest: Sha256Digest,
    pub size: u64,
    pub media_type: MediaType,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishOver {
    pub artifact: ArtifactId,
    pub base_version: u32,
    pub replace: bool,
}

#[derive(Debug)]
pub enum PublishFileError {
    Conversation(ConversationError),
    Elsewhere,
    NoFolder,
    Folder(FolderFileRefusal),
    InvalidName,
    Changed,
    Busy,
    TimedOut,
    LeaseEnded,
    Full,
    VersionCap,
    NotFound,
    Stale,
    ReplaceRequired,
    NotADocument,
    Quota,
    Unavailable,
    CommentTargetGone,
    RequestConflict,
}

impl PublishFileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Conversation(_) | Self::Unavailable => "publish_unavailable",
            Self::Elsewhere => "elsewhere",
            Self::NoFolder => "no_folder",
            Self::Folder(refusal) => refusal.code(),
            Self::InvalidName => "invalid_name",
            Self::Changed => "changed",
            Self::Busy => "busy",
            Self::TimedOut => "timed_out",
            Self::LeaseEnded => "lease_ended",
            Self::Full => "outputs_full",
            Self::VersionCap => "version_cap",
            Self::NotFound => "artifact_not_found",
            Self::Stale => "stale_version",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::Quota => "quota",
            Self::CommentTargetGone => "comment_target_gone",
            Self::RequestConflict => "request_conflict",
        }
    }

    pub(in crate::application::service) fn of_store(error: ArtifactStoreError) -> Self {
        match error {
            ArtifactStoreError::Size => Self::Folder(FolderFileRefusal::TooLarge),
            ArtifactStoreError::Records(RecordsError::Refused(Refusal::ChatGone)) => {
                Self::LeaseEnded
            }
            error => Self::of_service(store_error(error)),
        }
    }

    pub(in crate::application::service) fn of_service(error: ConversationError) -> Self {
        match error {
            ConversationError::ArtifactNotFound => Self::NotFound,
            ConversationError::CommentTargetGone => Self::CommentTargetGone,
            ConversationError::StaleVersion => Self::Stale,
            ConversationError::ReplaceRequired => Self::ReplaceRequired,
            ConversationError::NotADocument => Self::NotADocument,
            ConversationError::VersionCap => Self::VersionCap,
            ConversationError::Quota => Self::Quota,
            ConversationError::OutputsFull => Self::Full,
            ConversationError::IdempotencyConflict => Self::RequestConflict,
            ConversationError::Unavailable | ConversationError::MethodUnavailable => {
                Self::Unavailable
            }
            error => Self::Conversation(error),
        }
    }
}

impl From<SaveError> for PublishFileError {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::TooLarge => Self::Folder(FolderFileRefusal::TooLarge),
            error => Self::of_service(error.into()),
        }
    }
}

pub(in crate::application::service) fn unix_ms(at: std::time::SystemTime) -> u64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

pub(in crate::application::service) fn fresh_id() -> Option<ArtifactId> {
    let mut fresh = [0; 16];
    getrandom::fill(&mut fresh).ok()?;
    Some(ArtifactId::from_bytes(fresh))
}

async fn read_whole(
    mut chunks: Box<dyn FileChunks>,
    offered: &PublishedFile,
) -> Result<Vec<u8>, PublishFileError> {
    let size = usize::try_from(offered.size()).map_err(|_| PublishFileError::Changed)?;
    let reading = async {
        let mut content = Vec::with_capacity(size);
        while let Some(chunk) = chunks.next().await.map_err(PublishFileError::Folder)? {
            if content.len().saturating_add(chunk.len()) > size {
                return Err(PublishFileError::Changed);
            }
            content.extend_from_slice(&chunk);
        }
        Ok(content)
    };
    let content = nessa_timer::clock::timeout(PUBLISH_READ, reading)
        .await
        .map_err(|_| PublishFileError::TimedOut)??;
    let digest = Sha256Digest::from_bytes(Sha256::digest(&content).into());
    if content.len() != size || &digest != offered.digest() {
        return Err(PublishFileError::Changed);
    }
    Ok(content)
}

impl ConversationService {
    pub(in crate::application::service) fn folder_files(&self) -> Option<Arc<dyn FolderFiles>> {
        self.inner.publishing.folder_files.get().cloned()
    }

    pub fn bind_folder_files(&self, files: Arc<dyn FolderFiles>) {
        let _ = self.inner.publishing.folder_files.set(files);
    }

    pub(in crate::application::service) fn agent_source(
        source: &AgentToolSource,
    ) -> ArtifactSource {
        ArtifactSource::Lease {
            lease: source.lease.clone(),
            turn: Some(source.execution.clone()),
        }
    }

    pub(in crate::application::service) fn lease_write(
        source: &AgentToolSource,
        actor: ActionContext,
    ) -> LeaseWrite {
        LeaseWrite {
            lease: source.lease.clone(),
            turn: Some(source.execution.clone()),
            actor,
        }
    }

    pub(in crate::application::service) async fn write_under_lease(
        &self,
        source: &AgentToolSource,
        live: Arc<LiveConversation>,
        content: Vec<u8>,
        write: impl FnOnce(ArtifactOwner) -> ArtifactWrite + Send + 'static,
    ) -> Result<Written, PublishFileError> {
        let store = self.artifacts().map_err(PublishFileError::of_service)?;
        let placed = store
            .place(content)
            .await
            .map_err(PublishFileError::of_store)?;
        let service = self.clone();
        let conversation = source.source.clone();
        let lease = Self::lease_write(source, Self::agent_actor(source)?);
        let written = to_its_end(async move {
            let steady = service.inner.owner_moves.steady().await;
            let owner = service
                .owner_now(&conversation, &steady)
                .await
                .map_err(PublishFileError::of_service)?;
            live.agent
                .session_manager()
                .while_lease_writes(&lease, placed.record(write(owner)))
                .await
                .map_err(|_| PublishFileError::LeaseEnded)?
                .map_err(PublishFileError::of_store)
        })
        .await
        .map_err(PublishFileError::of_service)??;
        self.artifacts_changed(written.id).await;
        Ok(written)
    }

    pub(in crate::application::service) async fn save_live_under_lease(
        &self,
        source: &AgentToolSource,
        live: Arc<LiveConversation>,
        listed: Artifact,
        actor: ActionContext,
        save: Save,
    ) -> Result<Result<Written, SaveError>, PublishFileError> {
        let service = self.clone();
        let (conversation, caller) = (source.source.clone(), source.caller.clone());
        let lease = Self::lease_write(source, actor);
        let of_service = PublishFileError::of_service;
        to_its_end(async move {
            if let Err(refusal) = service.ready_live(&listed).await {
                return Ok(Err(refusal));
            }
            let steady = service.inner.owner_moves.steady().await;
            let owner = service.owner_now(&conversation, &steady).await;
            let owner = owner.map_err(of_service)?.owner;
            service
                .move_artifacts(&caller, &conversation, &owner)
                .await
                .map_err(of_service)?;
            let taking = service.take_live(&conversation, &listed, &save);
            let taken = live
                .agent
                .session_manager()
                .while_lease_writes(&lease, taking)
                .await
                .map_err(|_| PublishFileError::LeaseEnded)?
                .map_err(of_service)?;
            drop(steady);
            Ok(service.finish_live(&listed, &save, taken).await)
        })
        .await
        .map_err(of_service)?
    }

    pub(in crate::application::service) fn agent_actor(
        source: &AgentToolSource,
    ) -> Result<ActionContext, PublishFileError> {
        let caller = &source.caller;
        ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| PublishFileError::Conversation(ConversationError::InvalidInput))
    }

    async fn published_before(
        &self,
        written: Written,
    ) -> Result<PublishedFileAnswer, PublishFileError> {
        let gone = || PublishFileError::of_service(ConversationError::ArtifactNotFound);
        let store = self.artifacts().map_err(PublishFileError::of_service)?;
        let artifact = store
            .artifact(written.id)
            .await
            .map_err(PublishFileError::of_store)?
            .ok_or_else(gone)?;
        let version = store
            .versions(written.id)
            .await
            .map_err(PublishFileError::of_store)?
            .into_iter()
            .find(|version| version.number == written.version)
            .ok_or_else(gone)?;
        Ok(PublishedFileAnswer {
            name: artifact.name.as_str().to_owned(),
            digest: *version.file.digest(),
            size: version.file.size(),
            media_type: version.file.media_type().clone(),
            written,
        })
    }

    pub async fn read_folder_file(
        &self,
        source: &AgentToolSource,
        path: &str,
        most: usize,
    ) -> Result<Vec<u8>, PublishFileError> {
        let files = self.folder_files().ok_or(PublishFileError::Unavailable)?;
        let folder = match self
            .conversation_folder(&source.source)
            .await
            .map_err(PublishFileError::Conversation)?
        {
            ConversationFolder::Folder(folder) => folder,
            ConversationFolder::Elsewhere => return Err(PublishFileError::Elsewhere),
            ConversationFolder::Missing => return Err(PublishFileError::NoFolder),
        };
        let too_large = || PublishFileError::Folder(FolderFileRefusal::TooLarge);
        let mut file = files
            .open(&folder, path)
            .await
            .map_err(PublishFileError::Folder)?;
        if file.size > most as u64 {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = file.chunks.next().await.map_err(PublishFileError::Folder)? {
            if bytes.len() + chunk.len() > most {
                return Err(too_large());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }

    pub async fn publish_file(
        &self,
        source: AgentToolSource,
        path: &str,
        name: Option<String>,
        over: Option<PublishOver>,
    ) -> Result<PublishedFileAnswer, PublishFileError> {
        let files = self
            .inner
            .publishing
            .folder_files
            .get()
            .cloned()
            .ok_or(PublishFileError::Unavailable)?;
        let folder = match self
            .conversation_folder(&source.source)
            .await
            .map_err(PublishFileError::Conversation)?
        {
            ConversationFolder::Folder(folder) => folder,
            ConversationFolder::Elsewhere => return Err(PublishFileError::Elsewhere),
            ConversationFolder::Missing => return Err(PublishFileError::NoFolder),
        };
        let requested_name = name
            .map(ArtifactName::new)
            .transpose()
            .map_err(|_| PublishFileError::InvalidName)?;
        let live = self
            .live(&source.source)
            .await
            .ok_or(PublishFileError::LeaseEnded)?;
        let author = Self::agent_actor(&source)?;
        let request = write_request(
            &source.caller.action_id,
            &serde_json::json!([
                "publish",
                path,
                requested_name.as_ref().map(ArtifactName::as_str),
                over.as_ref().map(|over| serde_json::json!([
                    over.artifact.to_string(),
                    over.base_version,
                    over.replace
                ]))
            ]),
        )
        .map_err(PublishFileError::of_service)?;
        let _slot = self.inner.records.publishes().lock(&source.source).await;
        if let Some(written) = self
            .artifacts()
            .map_err(PublishFileError::of_service)?
            .answered(
                RequestScope::Chat(source.source.clone()),
                author.clone(),
                request.clone(),
            )
            .await
            .map_err(PublishFileError::of_store)?
        {
            return self.published_before(written).await;
        }
        let live_over = match &over {
            Some(over) => {
                let listed = self
                    .linked_artifact(&source.source, over.artifact)
                    .await
                    .map_err(PublishFileError::of_service)?;
                is_live(listed.newest.file.media_type()).then_some((listed, over.clone()))
            }
            None => None,
        };
        if let Some((listed, _)) = &live_over {
            let (asked, request) = (agent_author(&source, &author), live_request(&request));
            let answered = self.saved_live(listed, &asked, &request).await;
            if let Some(written) = answered.map_err(PublishFileError::of_service)? {
                return self.published_before(written).await;
            }
        }
        let _room = self
            .inner
            .publishing
            .publishes
            .try_acquire()
            .map_err(|_| PublishFileError::Busy)?;
        let file = files
            .open(&folder, path)
            .await
            .map_err(PublishFileError::Folder)?;
        let media = media_type_for(&file.name);
        let published = PublishedFile::new(file.digest, media.clone(), file.size)
            .map_err(|_| PublishFileError::Folder(FolderFileRefusal::TooLarge))?;
        if over.as_ref().is_some_and(|over| over.replace) && file.size > MAX_DOCUMENT_BYTES as u64 {
            return Err(PublishFileError::Folder(FolderFileRefusal::TooLarge));
        }
        let content = read_whole(file.chunks, &published).await?;
        if is_live(&media) && std::str::from_utf8(&content).is_err() {
            return Err(PublishFileError::NotADocument);
        }
        if let Some((listed, over)) = live_over {
            if !is_live(&media) {
                return Err(PublishFileError::NotADocument);
            }
            let (base, text) = (over.base_version, whole_text(content));
            let text = text.map_err(PublishFileError::of_service)?;
            let save = Save {
                author: agent_author(&source, &author),
                request: live_request(&request),
                new: match over.replace {
                    true => NewText::Replacement { base, text },
                    false => NewText::Whole { base, text },
                },
                thread: None,
            };
            let written = self
                .save_live_under_lease(&source, live, listed, author, save)
                .await??;
            return self.published_before(written).await;
        }
        let (name, over, ask) = match over {
            None => {
                let name = match requested_name {
                    Some(name) => name,
                    None => ArtifactName::new(file.name.clone())
                        .map_err(|_| PublishFileError::InvalidName)?,
                };
                (name, None, VersionAsk::Publish)
            }
            Some(over) => {
                let listed = self
                    .linked_artifact(&source.source, over.artifact)
                    .await
                    .map_err(PublishFileError::of_service)?;
                let replaced = if over.replace {
                    self.replacement(&listed, over.base_version, &content)
                        .await
                        .map_err(PublishFileError::of_service)?
                } else {
                    None
                };
                let ask = VersionAsk::Whole {
                    base: over.base_version,
                    by: WholeWriter::Agent,
                    replaced,
                };
                (listed.name, Some(over.artifact), ask)
            }
        };
        let fresh = fresh_id().ok_or(PublishFileError::Unavailable)?;
        let project = self
            .project_of_chat(&source.source)
            .await
            .map_err(PublishFileError::of_service)?;
        let (conversation, under, media_type) =
            (source.source.clone(), name.clone(), media.clone());
        let published_by = Self::agent_source(&source);
        let written = self
            .write_under_lease(&source, live, content, move |owner| ArtifactWrite {
                target: match over {
                    None => WriteTarget::Named {
                        conversation: conversation.clone(),
                        owner,
                        name: under,
                        fresh,
                        project,
                    },
                    Some(id) => WriteTarget::Artifact {
                        id,
                        chat: Some(WritingChat {
                            conversation,
                            owner: owner.owner,
                        }),
                    },
                },
                ask,
                request: Some(request),
                version: VersionDraft {
                    media_type,
                    source: published_by,
                    author,
                    contributors: Vec::new(),
                    recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
                },
            })
            .await?;
        Ok(PublishedFileAnswer {
            written,
            name: name.as_str().to_owned(),
            digest: file.digest,
            size: file.size,
            media_type: media,
        })
    }
}
