use super::{ConversationError, ConversationFolder, ConversationService};
use crate::application::{
    media_type_for, AgentToolSource, FolderFileRefusal, FolderFiles, PublishAsk, PublishKept,
    PublishRecorded, PublishRefusal,
};
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{
        ArtifactId, ArtifactName, ArtifactRecordError, ArtifactRecorded, ArtifactSource,
        NewArtifact, PublishedFile,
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

#[derive(Debug)]
pub enum PublishFileError {
    Conversation(ConversationError),
    Elsewhere,
    NoFolder,
    Folder(FolderFileRefusal),
    InvalidName,
    InvalidMediaType,
    Kept(PublishRefusal),
    LeaseEnded,
    Full,
    VersionCap,
    NotSaved,
    Unavailable,
}

impl PublishFileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Conversation(_) | Self::Unavailable => "publish_unavailable",
            Self::Elsewhere => "elsewhere",
            Self::NoFolder => "no_folder",
            Self::Folder(refusal) => refusal.code(),
            Self::InvalidName => "invalid_name",
            Self::InvalidMediaType => "invalid_media_type",
            Self::Kept(PublishRefusal::Changed) => "changed",
            Self::Kept(PublishRefusal::Unreadable) => "unreadable",
            Self::Kept(PublishRefusal::Busy) => "busy",
            Self::Kept(PublishRefusal::TimedOut) => "timed_out",
            Self::Kept(PublishRefusal::NotRecorded) => "not_recorded",
            Self::Kept(PublishRefusal::Unavailable) => "publish_unavailable",
            Self::LeaseEnded => "lease_ended",
            Self::Full => "outputs_full",
            Self::VersionCap => "version_cap",
            Self::NotSaved => "not_saved",
        }
    }
}

fn unix_ms(at: std::time::SystemTime) -> u64 {
    at.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

impl ConversationService {
    pub fn bind_folder_files(&self, files: Arc<dyn FolderFiles>) {
        let _ = self.inner.folder_files.set(files);
    }

    pub async fn publish_file(
        &self,
        source: AgentToolSource,
        path: &str,
        name: Option<String>,
        media_type: Option<String>,
    ) -> Result<PublishedFileAnswer, PublishFileError> {
        let files = self
            .inner
            .folder_files
            .get()
            .cloned()
            .ok_or(PublishFileError::Unavailable)?;
        let attachments = self
            .inner
            .attachments
            .clone()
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
        let requested_media = media_type
            .map(|declared| MediaType::parse(&declared))
            .transpose()
            .map_err(|_| PublishFileError::InvalidMediaType)?;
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
        let name = match requested_name {
            Some(name) => name,
            None => {
                ArtifactName::new(file.name.clone()).map_err(|_| PublishFileError::InvalidName)?
            }
        };
        let media = requested_media.unwrap_or_else(|| media_type_for(name.as_str()));
        let published = PublishedFile::new(file.digest, media.clone(), file.size)
            .map_err(|_| PublishFileError::Folder(FolderFileRefusal::TooLarge))?;
        let caller = source.caller.clone();
        let actor = ActionContext::new(
            caller.principal_id.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| PublishFileError::Conversation(ConversationError::InvalidInput))?;
        let mut fresh = [0; 16];
        getrandom::fill(&mut fresh).map_err(|_| PublishFileError::Unavailable)?;
        let record = NewArtifact {
            source: ArtifactSource::Lease {
                lease: source.lease.clone(),
                turn: Some(source.execution.clone()),
            },
            name: name.clone(),
            file: published.clone(),
            actor,
            recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
            fresh: ArtifactId::from_bytes(fresh),
        };
        let refused: Arc<Mutex<Option<ArtifactRecordError>>> = Arc::default();
        let refusal = refused.clone();
        let identity: Arc<Mutex<Option<ArtifactRecorded>>> = Arc::default();
        let identified = identity.clone();
        let holder = attachments.clone();
        let organization = caller.organization_id.clone();
        let conversation = source.source.clone();
        let held_file = published.clone();
        let recorded: PublishRecorded = Box::new(move || {
            Box::pin(async move {
                let held = async {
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
                file: published,
                principal_id: caller.principal_id.clone(),
                surface_id: caller.surface_id.clone(),
                action_id: caller.action_id.clone(),
                lease: source.lease.clone(),
                chunks: file.chunks,
                recorded,
            })
            .await;
        let record_refusal = refused.lock().ok().and_then(|mut slot| slot.take());
        let recorded = identity.lock().ok().and_then(|mut slot| slot.take());
        match (kept, record_refusal) {
            (Ok(_), Some(ArtifactRecordError::Storage(_))) => {
                self.inner.live_changes.publish(&source.source);
                Err(PublishFileError::NotSaved)
            }
            (Ok(kept), _) => {
                self.inner.live_changes.publish(&source.source);
                let artifact = recorded.ok_or(PublishFileError::NotSaved)?;
                Ok(PublishedFileAnswer {
                    artifact,
                    name: name.as_str().to_owned(),
                    digest: file.digest,
                    size: file.size,
                    media_type: media,
                    kept,
                })
            }
            (Err(_), Some(ArtifactRecordError::Full)) => Err(PublishFileError::Full),
            (Err(_), Some(ArtifactRecordError::VersionCap)) => Err(PublishFileError::VersionCap),
            (Err(_), Some(ArtifactRecordError::IdTaken)) => Err(PublishFileError::Unavailable),
            (Err(_), Some(_)) => Err(PublishFileError::LeaseEnded),
            (Err(refusal), None) => Err(PublishFileError::Kept(refusal)),
        }
    }
}
