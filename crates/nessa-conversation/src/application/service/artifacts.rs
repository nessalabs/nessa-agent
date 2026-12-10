use super::publish_file::{
    fresh_id, newest, unix_ms, MemoryChunks, PublishFileError, MAX_DOCUMENT_BYTES,
};
use super::{load_conversation, ConversationService};
use crate::application::{
    AccessAction, AgentToolSource, AttachmentRelease, AttachmentReleaseCause, ConversationCaller,
    ConversationError, HeldRange,
};
use crate::domain::{ArtifactEdit, ArtifactEditRefusal, ArtifactEdits};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    is_document, published_files, ArtifactId, ArtifactName, ArtifactRecord, ArtifactRecordError,
    ArtifactRecorded, ArtifactReplacement, ArtifactSource, ArtifactWrite, NewArtifact,
    PublishedFile, WholeWriter,
};
use nessa_sdk::domain::common::value_objects::{MediaType, Sha256Digest};
use sha2::Digest;

pub fn artifact_change(version: u32, comment_changes: u64) -> u64 {
    u64::from(version).saturating_add(comment_changes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactListing {
    pub versions: Vec<ArtifactRecord>,
    pub change: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactIndexEntry {
    pub artifact: ArtifactId,
    pub version: u32,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRevise {
    pub artifact: ArtifactId,
    pub base_version: u32,
    pub digest: String,
    pub size: u64,
    pub replace: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtifactWritten {
    pub recorded: ArtifactRecorded,
    pub change: u64,
}

#[derive(Debug)]
pub enum EditArtifactError {
    Publish(PublishFileError),
    Edit(ArtifactEditRefusal),
    TooLarge,
}

impl EditArtifactError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Publish(error) => error.code(),
            Self::Edit(ArtifactEditRefusal::NotFound { .. }) => "edit_not_found",
            Self::Edit(ArtifactEditRefusal::Ambiguous { .. }) => "edit_ambiguous",
            Self::Edit(ArtifactEditRefusal::Empty | ArtifactEditRefusal::TooMany) => {
                "invalid_request"
            }
            Self::TooLarge => "too_large",
        }
    }
}

const EDIT_ATTEMPTS: usize = 4;

fn record_refusal(error: ArtifactRecordError) -> ConversationError {
    match error {
        ArtifactRecordError::NotFound => ConversationError::ArtifactNotFound,
        ArtifactRecordError::Stale | ArtifactRecordError::Moved => ConversationError::StaleVersion,
        ArtifactRecordError::ReplaceRequired => ConversationError::ReplaceRequired,
        ArtifactRecordError::NotADocument => ConversationError::NotADocument,
        ArtifactRecordError::VersionCap => ConversationError::VersionCap,
        ArtifactRecordError::Quota => ConversationError::Quota,
        ArtifactRecordError::Full => ConversationError::OutputsFull,
        ArtifactRecordError::NotHeld => ConversationError::AttachmentNotFound,
        ArtifactRecordError::Storage(error) => ConversationError::Storage(error),
        ArtifactRecordError::NotLoaded
        | ArtifactRecordError::IdTaken
        | ArtifactRecordError::NotThisLease
        | ArtifactRecordError::UnknownTurn
        | ArtifactRecordError::PersonSource => ConversationError::Unavailable,
    }
}

impl ConversationService {
    pub async fn artifact_versions(
        &self,
        id: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<ArtifactListing, ConversationError> {
        let records = self.listed_artifacts(id).await?;
        let versions: Vec<ArtifactRecord> = records
            .into_iter()
            .filter(|record| &record.id == artifact)
            .collect();
        let change = newest(&versions)
            .map(|newest| artifact_change(newest.version, 0))
            .ok_or(ConversationError::ArtifactNotFound)?;
        Ok(ArtifactListing { versions, change })
    }

    pub async fn artifact_index(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<ArtifactIndexEntry>, ConversationError> {
        let records = self.listed_artifacts(id).await?;
        Ok(published_files(&records)
            .into_iter()
            .map(|record| ArtifactIndexEntry {
                artifact: record.id,
                version: record.version,
                change: artifact_change(record.version, 0),
            })
            .collect())
    }

    async fn listed_artifacts(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<ArtifactRecord>, ConversationError> {
        if let Some(live) = self.live(id).await {
            if let Some(records) = live.agent.session_manager().artifact_records().await {
                return Ok(records);
            }
        }
        let Some((committed, _)) = self.committed_if_present_with_order(id).await? else {
            return Err(ConversationError::NotFound);
        };
        Ok(committed
            .snapshot()
            .map(|snapshot| snapshot.artifacts.clone())
            .unwrap_or_default())
    }

    pub async fn revise(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        ask: ArtifactRevise,
    ) -> Result<ArtifactWritten, ConversationError> {
        let actor = caller.actor()?;
        let _admission = self.admit().await?;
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
        let live = self.resolve(&id, &caller).await?;
        let _slot = self.inner.records.publishes().lock(&id).await;
        let manager = live.agent.session_manager();
        let versions = manager
            .artifact_versions(&ask.artifact)
            .await
            .ok_or(ConversationError::Unavailable)?;
        let listed = newest(&versions);
        let media = listed.map_or_else(
            || MediaType::parse("text/markdown").map_err(|_| ConversationError::InvalidInput),
            |newest| Ok(newest.file.media_type().clone()),
        )?;
        let file = PublishedFile::new(
            Sha256Digest::parse(&ask.digest).map_err(|_| ConversationError::InvalidInput)?,
            media,
            ask.size,
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        let read = |file: PublishedFile| HeldRange {
            organization_id: caller.organization_id.clone(),
            principal_id: owner.as_str().to_owned(),
            conversation_id: id.clone(),
            file,
            offset: 0,
            max_bytes: MAX_DOCUMENT_BYTES,
        };
        let replace = match (
            ask.replace,
            versions.iter().find(|v| v.version == ask.base_version),
        ) {
            (true, Some(base)) if is_document(base.file.media_type()) => {
                let before = attachments
                    .read_held_whole(read(base.file.clone()))
                    .await
                    .map_err(|_| ConversationError::Unavailable)?;
                let after = attachments
                    .read_held_whole(read(file.clone()))
                    .await
                    .map_err(|_| ConversationError::AttachmentNotFound)?;
                Some(ArtifactReplacement::between(&before, &after))
            }
            (true, _) => Some(ArtifactReplacement::between(&[], &[])),
            (false, _) => None,
        };
        let name = match listed {
            Some(newest) => newest.name.clone(),
            None => ArtifactName::new("artifact").map_err(|_| ConversationError::InvalidInput)?,
        };
        let organization = caller.organization_id.clone();
        let held = {
            let attachments = attachments.clone();
            let organization = organization.clone();
            let id = id.clone();
            let file = file.clone();
            async move {
                attachments
                    .publish_holds(&organization, &id, &file)
                    .await
                    .unwrap_or(false)
            }
        };
        let outcome = manager
            .record_artifact(
                NewArtifact {
                    source: ArtifactSource::Person,
                    name,
                    file: file.clone(),
                    actor,
                    recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
                    fresh: fresh_id().ok_or(ConversationError::Unavailable)?,
                    write: ArtifactWrite::Whole {
                        id: ask.artifact,
                        base: ask.base_version,
                        by: WholeWriter::Person,
                        replace,
                    },
                    request: Some(caller.action_id.clone().into()),
                },
                held,
            )
            .await;
        match outcome {
            Ok(recorded) => {
                self.inner.live_changes.publish(&id);
                let newest_version = manager
                    .artifact_versions(&recorded.id)
                    .await
                    .and_then(|versions| newest(&versions).map(|newest| newest.version))
                    .unwrap_or(recorded.version);
                Ok(ArtifactWritten {
                    recorded,
                    change: artifact_change(newest_version, 0),
                })
            }
            Err(error @ ArtifactRecordError::Storage(_)) => Err(record_refusal(error)),
            Err(error) => {
                if manager.names_file(&file).await == Some(false) {
                    let _ = attachments
                        .release_file(
                            AttachmentRelease {
                                organization_id: organization,
                                conversation_id: id.clone(),
                                cause: AttachmentReleaseCause::RevisionRefused,
                                initiator_principal_id: caller.principal_id.clone(),
                                initiator_surface_id: caller.surface_id.clone(),
                                correlation_id: caller.action_id.clone(),
                            },
                            &file,
                        )
                        .await;
                }
                Err(record_refusal(error))
            }
        }
    }

    pub async fn edit_artifact(
        &self,
        source: AgentToolSource,
        artifact: ArtifactId,
        edits: Vec<ArtifactEdit>,
    ) -> Result<ArtifactRecorded, EditArtifactError> {
        let publish = EditArtifactError::Publish;
        let live = self
            .live(&source.source)
            .await
            .ok_or(publish(PublishFileError::LeaseEnded))?;
        let _slot = self.inner.records.publishes().lock(&source.source).await;
        let manager = live.agent.session_manager();
        if let Some(recorded) = manager
            .artifact_receipt(
                source.caller.principal_id.as_str(),
                &source.caller.action_id,
            )
            .await
        {
            return Ok(recorded);
        }
        for _ in 0..EDIT_ATTEMPTS {
            let versions = manager
                .artifact_versions(&artifact)
                .await
                .ok_or(publish(PublishFileError::Unavailable))?;
            let newest = newest(&versions).ok_or(publish(PublishFileError::NotFound))?;
            if !is_document(newest.file.media_type()) {
                return Err(publish(PublishFileError::NotADocument));
            }
            if newest.file.size() > MAX_DOCUMENT_BYTES as u64 {
                return Err(EditArtifactError::TooLarge);
            }
            let text = self
                .held_text(&source, &newest.file, MAX_DOCUMENT_BYTES)
                .await
                .map_err(publish)?;
            let changed = ArtifactEdits::apply(&text, &edits).map_err(EditArtifactError::Edit)?;
            let file = PublishedFile::new(
                Sha256Digest::from_bytes(sha2::Sha256::digest(&changed).into()),
                newest.file.media_type().clone(),
                changed.len() as u64,
            )
            .map_err(|_| EditArtifactError::TooLarge)?;
            let record = NewArtifact {
                source: ArtifactSource::Lease {
                    lease: source.lease.clone(),
                    turn: Some(source.execution.clone()),
                },
                name: newest.name.clone(),
                file,
                actor: Self::agent_actor(&source).map_err(publish)?,
                recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
                fresh: fresh_id().ok_or(publish(PublishFileError::Unavailable))?,
                write: ArtifactWrite::Patch {
                    id: artifact,
                    from: newest.version,
                },
                request: Some(source.caller.action_id.clone().into()),
            };
            match self
                .keep_version(&source, live.clone(), MemoryChunks::of(changed), record)
                .await
            {
                Err(PublishFileError::Moved) => continue,
                Err(error) => return Err(publish(error)),
                Ok(kept) => return Ok(kept.recorded),
            }
        }
        Err(publish(PublishFileError::Unavailable))
    }
}
