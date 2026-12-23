use super::{ConversationError, ConversationFolder, ConversationService, LiveConversation};
use crate::application::{
    media_type_for, AgentToolSource, FileChunks, FolderFileRefusal, FolderFiles, HeldRange,
    PublishAsk, PublishFuture, PublishKept, PublishRecorded, PublishRefusal,
};
use crate::domain::CommentId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{
        is_document, ArtifactId, ArtifactName, ArtifactRecord, ArtifactRecordError,
        ArtifactRecorded, ArtifactReplacement, ArtifactSource, ArtifactWrite, NewArtifact,
        PublishedFile, WholeWriter,
    },
};
use nessa_sdk::domain::common::value_objects::{MediaType, Sha256Digest};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedFileAnswer {
    pub artifact: ArtifactRecorded,
    pub name: String,
    pub digest: Sha256Digest,
    pub size: u64,
    pub media_type: MediaType,
    pub kept: PublishKept,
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
    Kept(PublishRefusal),
    LeaseEnded,
    Full,
    VersionCap,
    NotFound,
    Stale,
    ReplaceRequired,
    NotADocument,
    Moved,
    Quota,
    NotSaved,
    Unavailable,
    CommentTargetGone,
}

impl PublishFileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Conversation(_) | Self::Unavailable | Self::Moved => "publish_unavailable",
            Self::Elsewhere => "elsewhere",
            Self::NoFolder => "no_folder",
            Self::Folder(refusal) => refusal.code(),
            Self::InvalidName => "invalid_name",
            Self::Kept(PublishRefusal::Changed) => "changed",
            Self::Kept(PublishRefusal::Unreadable) => "unreadable",
            Self::Kept(PublishRefusal::Busy) => "busy",
            Self::Kept(PublishRefusal::TimedOut) => "timed_out",
            Self::Kept(PublishRefusal::NotRecorded) => "not_recorded",
            Self::Kept(PublishRefusal::Unavailable) => "publish_unavailable",
            Self::LeaseEnded => "lease_ended",
            Self::Full => "outputs_full",
            Self::VersionCap => "version_cap",
            Self::NotFound => "artifact_not_found",
            Self::Stale => "stale_version",
            Self::ReplaceRequired => "replace_required",
            Self::NotADocument => "not_a_document",
            Self::Quota => "quota",
            Self::NotSaved => "not_saved",
            Self::CommentTargetGone => "comment_target_gone",
        }
    }

    fn of_record(error: ArtifactRecordError) -> Self {
        match error {
            ArtifactRecordError::Full => Self::Full,
            ArtifactRecordError::VersionCap => Self::VersionCap,
            ArtifactRecordError::NotFound => Self::NotFound,
            ArtifactRecordError::Stale => Self::Stale,
            ArtifactRecordError::ReplaceRequired => Self::ReplaceRequired,
            ArtifactRecordError::NotADocument => Self::NotADocument,
            ArtifactRecordError::Moved => Self::Moved,
            ArtifactRecordError::Quota => Self::Quota,
            ArtifactRecordError::IdTaken | ArtifactRecordError::NotLoaded => Self::Unavailable,
            ArtifactRecordError::Storage(_) => Self::NotSaved,
            ArtifactRecordError::NotThisLease
            | ArtifactRecordError::UnknownTurn
            | ArtifactRecordError::NotHeld
            | ArtifactRecordError::PersonSource => Self::LeaseEnded,
        }
    }
}

pub(super) fn unix_ms(at: std::time::SystemTime) -> u64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

pub(super) fn fresh_id() -> Option<ArtifactId> {
    let mut fresh = [0; 16];
    getrandom::fill(&mut fresh).ok()?;
    Some(ArtifactId::from_bytes(fresh))
}

pub(super) struct MemoryChunks(Option<Vec<u8>>);

impl MemoryChunks {
    pub(super) fn of(bytes: Vec<u8>) -> Box<dyn FileChunks> {
        Box::new(Self(Some(bytes)))
    }
}

impl FileChunks for MemoryChunks {
    fn next(&mut self) -> PublishFuture<'_, Option<Vec<u8>>, FolderFileRefusal> {
        let chunk = self.0.take();
        Box::pin(async move { Ok(chunk) })
    }
}

pub(super) struct VersionKept {
    pub recorded: ArtifactRecorded,
    pub kept: PublishKept,
}

impl ConversationService {
    pub fn bind_folder_files(&self, files: Arc<dyn FolderFiles>) {
        let _ = self.inner.folder_files.set(files);
    }

    pub(super) async fn keep_version(
        &self,
        source: &AgentToolSource,
        live: Arc<LiveConversation>,
        chunks: Box<dyn FileChunks>,
        record: NewArtifact,
        thread: Option<CommentId>,
    ) -> Result<VersionKept, PublishFileError> {
        let threads = match thread {
            Some(_) => Some(
                self.comment_store()
                    .map_err(|_| PublishFileError::Unavailable)?,
            ),
            None => None,
        };
        let thread_refusal: Arc<Mutex<Option<PublishFileError>>> = Arc::default();
        let thread_refused = thread_refusal.clone();
        let asked = match &record.write {
            ArtifactWrite::Patch { id, .. } => Some(*id),
            _ => None,
        };
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(PublishFileError::Unavailable)?;
        let caller = source.caller.clone();
        let refused: Arc<Mutex<Option<ArtifactRecordError>>> = Arc::default();
        let refusal = refused.clone();
        let identity: Arc<Mutex<Option<ArtifactRecorded>>> = Arc::default();
        let identified = identity.clone();
        let holder = attachments.clone();
        let organization = caller.organization_id.clone();
        let conversation = source.source.clone();
        let file = record.file.clone();
        let held_file = file.clone();
        let recorded: PublishRecorded = Box::new(move || {
            Box::pin(async move {
                let held = async {
                    if let (Some(store), Some(thread), Some(artifact)) =
                        (threads.as_ref(), thread, asked.as_ref())
                    {
                        let refusal =
                            match store.holds_thread(&conversation, artifact, thread).await {
                                Ok(true) => None,
                                Ok(false) => Some(PublishFileError::CommentTargetGone),
                                Err(_) => Some(PublishFileError::Unavailable),
                            };
                        if let Some(refusal) = refusal {
                            if let Ok(mut slot) = thread_refused.lock() {
                                *slot = Some(refusal);
                            }
                            return false;
                        }
                    }
                    holder
                        .publish_holds(&organization, &conversation, &held_file)
                        .await
                        .unwrap_or(false)
                };
                match live
                    .agent
                    .session_manager()
                    .record_artifact(record, held)
                    .await
                {
                    Ok(recorded) => {
                        if let Ok(mut slot) = identified.lock() {
                            *slot = Some(recorded);
                        }
                        true
                    }
                    Err(error @ ArtifactRecordError::Storage(_)) => {
                        if let Ok(mut slot) = refusal.lock() {
                            *slot = Some(error);
                        }
                        true
                    }
                    Err(error) => {
                        if let Ok(mut slot) = refusal.lock() {
                            *slot = Some(error);
                        }
                        false
                    }
                }
            })
        });
        let kept = attachments
            .publish(PublishAsk {
                organization_id: caller.organization_id.clone(),
                conversation_id: source.source.clone(),
                file,
                principal_id: caller.principal_id.clone(),
                surface_id: caller.surface_id.clone(),
                action_id: caller.action_id.clone(),
                lease: source.lease.clone(),
                chunks,
                recorded,
            })
            .await;
        if let Some(refusal) = thread_refusal.lock().ok().and_then(|mut slot| slot.take()) {
            return Err(refusal);
        }
        let record_refusal = refused.lock().ok().and_then(|mut slot| slot.take());
        let recorded = identity.lock().ok().and_then(|mut slot| slot.take());
        match (kept, record_refusal) {
            (Ok(_), Some(ArtifactRecordError::Storage(_))) => {
                self.inner.live_changes.publish(&source.source);
                Err(PublishFileError::NotSaved)
            }
            (Ok(kept), _) => {
                self.inner.live_changes.publish(&source.source);
                let recorded = recorded.ok_or(PublishFileError::NotSaved)?;
                Ok(VersionKept { recorded, kept })
            }
            (Err(_), Some(error)) => Err(PublishFileError::of_record(error)),
            (Err(refusal), None) => Err(PublishFileError::Kept(refusal)),
        }
    }

    pub(super) async fn held_text(
        &self,
        source: &AgentToolSource,
        file: &PublishedFile,
        max_bytes: usize,
    ) -> Result<Vec<u8>, PublishFileError> {
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(PublishFileError::Unavailable)?;
        let owner = self
            .owner_principal(&source.source)
            .await
            .map_err(PublishFileError::Conversation)?;
        attachments
            .read_held_whole(HeldRange {
                organization_id: source.caller.organization_id.clone(),
                principal_id: owner.as_str().to_owned(),
                conversation_id: source.source.clone(),
                file: file.clone(),
                offset: 0,
                max_bytes,
            })
            .await
            .map_err(|_| PublishFileError::Unavailable)
    }

    pub(super) fn agent_actor(source: &AgentToolSource) -> Result<ActionContext, PublishFileError> {
        let caller = &source.caller;
        ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| PublishFileError::Conversation(ConversationError::InvalidInput))
    }

    pub async fn read_folder_file(
        &self,
        source: &AgentToolSource,
        path: &str,
        most: usize,
    ) -> Result<Vec<u8>, PublishFileError> {
        let files = self
            .inner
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
        let _slot = self.inner.records.publishes().lock(&source.source).await;
        let file = files
            .open(&folder, path)
            .await
            .map_err(PublishFileError::Folder)?;
        let named = match &over {
            Some(over) => live
                .agent
                .session_manager()
                .artifact_versions(&over.artifact)
                .await
                .and_then(|versions| newest(&versions).map(|record| record.name.clone())),
            None => None,
        };
        let name = match (named, requested_name) {
            (Some(named), _) => named,
            (None, Some(name)) => name,
            (None, None) => {
                ArtifactName::new(file.name.clone()).map_err(|_| PublishFileError::InvalidName)?
            }
        };
        let media = media_type_for(&file.name);
        let published = PublishedFile::new(file.digest, media.clone(), file.size)
            .map_err(|_| PublishFileError::Folder(FolderFileRefusal::TooLarge))?;
        let mut chunks = file.chunks;
        let write = match over {
            None => ArtifactWrite::Publish,
            Some(over) => {
                let replace = if over.replace {
                    if file.size > MAX_DOCUMENT_BYTES as u64 {
                        return Err(PublishFileError::Folder(FolderFileRefusal::TooLarge));
                    }
                    let mut bytes = Vec::new();
                    while let Some(chunk) = chunks.next().await.map_err(PublishFileError::Folder)? {
                        bytes.extend_from_slice(&chunk);
                    }
                    let base = self
                        .version_bytes(&source, &live, &over.artifact, over.base_version)
                        .await?;
                    chunks = MemoryChunks::of(bytes.clone());
                    base.map(|base| ArtifactReplacement::between(&base, &bytes))
                } else {
                    None
                };
                ArtifactWrite::Whole {
                    id: over.artifact,
                    base: over.base_version,
                    by: WholeWriter::Agent,
                    replace,
                }
            }
        };
        let record = NewArtifact {
            source: ArtifactSource::Lease {
                lease: source.lease.clone(),
                turn: Some(source.execution.clone()),
            },
            name: name.clone(),
            file: published,
            actor: Self::agent_actor(&source)?,
            recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
            fresh: fresh_id().ok_or(PublishFileError::Unavailable)?,
            write,
            request: Some(source.caller.action_id.clone().into()),
        };
        let kept = self
            .keep_version(&source, live, chunks, record, None)
            .await?;
        Ok(PublishedFileAnswer {
            artifact: kept.recorded,
            name: name.as_str().to_owned(),
            digest: file.digest,
            size: file.size,
            media_type: media,
            kept: kept.kept,
        })
    }

    async fn version_bytes(
        &self,
        source: &AgentToolSource,
        live: &LiveConversation,
        artifact: &ArtifactId,
        version: u32,
    ) -> Result<Option<Vec<u8>>, PublishFileError> {
        let versions = live
            .agent
            .session_manager()
            .artifact_versions(artifact)
            .await
            .ok_or(PublishFileError::Unavailable)?;
        let Some(base) = versions.iter().find(|record| record.version == version) else {
            return Ok(None);
        };
        if !is_document(base.file.media_type()) {
            return Ok(None);
        }
        if base.file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(PublishFileError::Folder(FolderFileRefusal::TooLarge));
        }
        self.held_text(source, &base.file, MAX_DOCUMENT_BYTES)
            .await
            .map(Some)
    }
}

pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

pub(super) fn newest(versions: &[ArtifactRecord]) -> Option<&ArtifactRecord> {
    versions.iter().max_by_key(|record| record.version)
}
