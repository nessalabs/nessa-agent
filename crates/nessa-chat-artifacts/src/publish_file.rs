use crate::artifacts::{store_error, write_request, ChatAgentSource};
use crate::live_documents::{agent_author, is_live, live_request, whole_text, SaveError};
use crate::{run_under_lease, to_its_end, ChatArtifacts};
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
use nessa_chat_ports::{
    artifact_kind, media_type_for, ArtifactKind, ChatFolder, ChatPortError, FileChunks,
    FolderFileRefusal,
};
use nessa_docs::application::{NewText, Save};
use sha2::{Digest, Sha256};
use std::time::Duration;

pub use nessa_chat_ports::MAX_DOCUMENT_BYTES;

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
    Port(ChatPortError),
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
    NameOfInvestigation,
    NotADocument,
    Quota,
    Unavailable,
    CommentTargetGone,
    RequestConflict,
}

impl PublishFileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Port(_) | Self::Unavailable => "publish_unavailable",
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
            Self::NameOfInvestigation => "name_of_investigation",
            Self::NotADocument => "not_a_document",
            Self::Quota => "quota",
            Self::CommentTargetGone => "comment_target_gone",
            Self::RequestConflict => "request_conflict",
        }
    }

    pub(crate) fn of_store(error: ArtifactStoreError) -> Self {
        match error {
            ArtifactStoreError::Size => Self::Folder(FolderFileRefusal::TooLarge),
            ArtifactStoreError::Records(RecordsError::Refused(Refusal::ChatGone)) => {
                Self::LeaseEnded
            }
            error => Self::of_port(store_error(error)),
        }
    }

    pub(crate) fn of_port(error: ChatPortError) -> Self {
        match error {
            ChatPortError::ArtifactNotFound => Self::NotFound,
            ChatPortError::CommentTargetGone => Self::CommentTargetGone,
            ChatPortError::StaleVersion => Self::Stale,
            ChatPortError::ReplaceRequired => Self::ReplaceRequired,
            ChatPortError::NotADocument => Self::NotADocument,
            ChatPortError::VersionCap => Self::VersionCap,
            ChatPortError::Quota => Self::Quota,
            ChatPortError::OutputsFull => Self::Full,
            ChatPortError::IdempotencyConflict => Self::RequestConflict,
            ChatPortError::LeaseEnded => Self::LeaseEnded,
            ChatPortError::Unavailable | ChatPortError::MethodUnavailable => Self::Unavailable,
            error => Self::Port(error),
        }
    }
}

impl From<SaveError> for PublishFileError {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::TooLarge => Self::Folder(FolderFileRefusal::TooLarge),
            error => Self::of_port(error.into()),
        }
    }
}

pub(crate) fn fresh_id() -> Option<ArtifactId> {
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

impl ChatArtifacts {
    pub(crate) fn agent_source(source: &ChatAgentSource) -> ArtifactSource {
        ArtifactSource::Lease {
            lease: source.lease.clone(),
            turn: Some(source.execution.clone()),
        }
    }

    pub(crate) fn lease_write(source: &ChatAgentSource, actor: ActionContext) -> LeaseWrite {
        LeaseWrite {
            lease: source.lease.clone(),
            turn: Some(source.execution.clone()),
            actor,
        }
    }

    pub(crate) async fn write_under_lease(
        &self,
        source: &ChatAgentSource,
        content: Vec<u8>,
        write: impl FnOnce(ArtifactOwner) -> ArtifactWrite + Send + 'static,
    ) -> Result<Written, PublishFileError> {
        let store = self.artifacts().map_err(PublishFileError::of_port)?;
        let placed = store
            .place(content)
            .await
            .map_err(PublishFileError::of_store)?;
        let service = self.clone();
        let conversation = source.conversation.clone();
        let lease = Self::lease_write(source, Self::agent_actor(source)?);
        let written = to_its_end(async move {
            let steady = service.facts().owners_steady().await;
            let owner = service
                .owner_now(&conversation, &steady)
                .await
                .map_err(PublishFileError::of_port)?;
            run_under_lease(service.facts(), &conversation, &lease, async move {
                placed.record(write(owner)).await
            })
            .await
            .map_err(PublishFileError::of_port)?
            .map_err(PublishFileError::of_store)
        })
        .await
        .map_err(PublishFileError::of_port)??;
        self.artifacts_changed(written.id).await;
        Ok(written)
    }

    pub(crate) async fn save_live_under_lease(
        &self,
        source: &ChatAgentSource,
        listed: Artifact,
        actor: ActionContext,
        save: Save,
    ) -> Result<Result<Written, SaveError>, PublishFileError> {
        let service = self.clone();
        let (conversation, caller) = (source.conversation.clone(), source.caller.clone());
        let lease = Self::lease_write(source, actor);
        let of_port = PublishFileError::of_port;
        to_its_end(async move {
            if let Err(refusal) = service.ready_live(&listed).await {
                return Ok(Err(refusal));
            }
            let steady = service.facts().owners_steady().await;
            let owner = service.owner_now(&conversation, &steady).await;
            let owner = owner.map_err(of_port)?.owner;
            service
                .move_artifacts(&caller, &conversation, &owner)
                .await
                .map_err(of_port)?;
            let taking_service = service.clone();
            let taking_chat = conversation.clone();
            let taking_listed = listed.clone();
            let taking_save = save.clone();
            let taken = run_under_lease(service.facts(), &conversation, &lease, async move {
                taking_service
                    .take_live(&taking_chat, &taking_listed, &taking_save)
                    .await
            })
            .await
            .map_err(of_port)?
            .map_err(of_port)?;
            drop(steady);
            Ok(service.finish_live(&listed, &save, taken).await)
        })
        .await
        .map_err(of_port)?
    }

    pub(crate) fn agent_actor(source: &ChatAgentSource) -> Result<ActionContext, PublishFileError> {
        let caller = &source.caller;
        ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| PublishFileError::Port(ChatPortError::InvalidInput))
    }

    async fn refuse_over_investigation(
        &self,
        source: &ChatAgentSource,
        name: &ArtifactName,
    ) -> Result<(), PublishFileError> {
        let linked = self
            .linked(&source.conversation)
            .await
            .map_err(PublishFileError::of_port)?;
        let is_one = linked.iter().any(|entry| {
            let media_type = entry.artifact.newest.file.media_type();
            &entry.artifact.name == name
                && artifact_kind(media_type.as_str()) == ArtifactKind::Investigation
        });
        match is_one {
            true => Err(PublishFileError::NameOfInvestigation),
            false => Ok(()),
        }
    }

    async fn published_before(
        &self,
        written: Written,
    ) -> Result<PublishedFileAnswer, PublishFileError> {
        let gone = || PublishFileError::of_port(ChatPortError::ArtifactNotFound);
        let store = self.artifacts().map_err(PublishFileError::of_port)?;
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
        source: &ChatAgentSource,
        path: &str,
        most: usize,
    ) -> Result<Vec<u8>, PublishFileError> {
        let files = self.folder_files().ok_or(PublishFileError::Unavailable)?;
        let folder = match self
            .facts()
            .folder(&source.conversation)
            .await
            .map_err(PublishFileError::Port)?
        {
            ChatFolder::Folder(folder) => folder,
            ChatFolder::Elsewhere => return Err(PublishFileError::Elsewhere),
            ChatFolder::Missing => return Err(PublishFileError::NoFolder),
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
        source: ChatAgentSource,
        path: &str,
        name: Option<String>,
        over: Option<PublishOver>,
    ) -> Result<PublishedFileAnswer, PublishFileError> {
        let files = self.folder_files().ok_or(PublishFileError::Unavailable)?;
        let folder = match self
            .facts()
            .folder(&source.conversation)
            .await
            .map_err(PublishFileError::Port)?
        {
            ChatFolder::Folder(folder) => folder,
            ChatFolder::Elsewhere => return Err(PublishFileError::Elsewhere),
            ChatFolder::Missing => return Err(PublishFileError::NoFolder),
        };
        let requested_name = name
            .map(ArtifactName::new)
            .transpose()
            .map_err(|_| PublishFileError::InvalidName)?;
        if !self.facts().is_running(&source.conversation).await {
            return Err(PublishFileError::LeaseEnded);
        }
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
        .map_err(PublishFileError::of_port)?;
        let _slot = self.lock_publish(&source.conversation).await;
        if let Some(written) = self
            .artifacts()
            .map_err(PublishFileError::of_port)?
            .answered(
                RequestScope::Chat(source.conversation.clone()),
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
                    .linked_artifact(&source.conversation, over.artifact)
                    .await
                    .map_err(PublishFileError::of_port)?;
                is_live(listed.newest.file.media_type()).then_some((listed, over.clone()))
            }
            None => None,
        };
        if let Some((listed, _)) = &live_over {
            let (asked, request) = (agent_author(&source, &author), live_request(&request));
            let answered = self.saved_live(listed, &asked, &request).await;
            if let Some(written) = answered.map_err(PublishFileError::of_port)? {
                return self.published_before(written).await;
            }
        }
        let _room = self.reading_room().ok_or(PublishFileError::Busy)?;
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
            let text = text.map_err(PublishFileError::of_port)?;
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
                .save_live_under_lease(&source, listed, author, save)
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
                self.refuse_over_investigation(&source, &name).await?;
                (name, None, VersionAsk::Publish)
            }
            Some(over) => {
                let listed = self
                    .linked_artifact(&source.conversation, over.artifact)
                    .await
                    .map_err(PublishFileError::of_port)?;
                let replaced = if over.replace {
                    self.replacement(&listed, over.base_version, &content)
                        .await
                        .map_err(PublishFileError::of_port)?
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
            .project_of_chat(&source.conversation)
            .await
            .map_err(PublishFileError::of_port)?;
        let (conversation, under, media_type) =
            (source.conversation.clone(), name.clone(), media.clone());
        let published_by = Self::agent_source(&source);
        let recorded_at_ms = self.facts().now_ms();
        let written = self
            .write_under_lease(&source, content, move |owner| ArtifactWrite {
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
                    recorded_at_ms,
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
