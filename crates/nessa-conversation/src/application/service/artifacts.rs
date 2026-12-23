use super::artifact_comments::CommentReader;
use super::publish_file::{
    fresh_id, newest, unix_ms, MemoryChunks, PublishFileError, MAX_DOCUMENT_BYTES,
};
use super::{load_conversation, ConversationService};
use crate::application::{
    AccessAction, AgentToolSource, AttachmentRelease, AttachmentReleaseCause, ConversationCaller,
    ConversationError, HeldRange, RequestedConversation, WrittenFile,
};
use crate::domain::{
    artifact_change, ArtifactEdit, ArtifactEditRefusal, ArtifactEdits, CommentAuthor, CommentId,
};
use nessa_auth::application::app_credential::AppReach;
use nessa_auth::domain::PrincipalId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::commands::CreationFailure;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{
    is_document, published_files, ArtifactId, ArtifactName, ArtifactRecord, ArtifactRecordError,
    ArtifactRecorded, ArtifactReplacement, ArtifactSource, ArtifactWrite, NewArtifact,
    PublishedFile, WholeWriter,
};
use nessa_sdk::domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_types::app_identity::ExtensionAppId;
use sha2::Digest;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppArtifactSave {
    pub app: ExtensionAppId,
    pub person: PrincipalId,
    pub name: String,
    pub media_type: String,
    pub content: Vec<u8>,
}

pub const MAX_APP_ARTIFACT_BYTES: usize = 8 * 1024;
const APP_ARTIFACT_TYPES: [&str; 2] = ["text/markdown", "text/plain"];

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

fn app_request(method: &str, action: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(action.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{method} {hex}")
}

struct Revision {
    source: ArtifactSource,
    actor: ActionContext,
    request: String,
}

impl Revision {
    fn by(caller: &ConversationCaller, app: Option<AppReach>) -> Result<Self, ConversationError> {
        let Some(app) = app else {
            return Ok(Self {
                source: ArtifactSource::Person,
                actor: caller.actor()?,
                request: caller.action_id.clone(),
            });
        };
        let request = app_request(
            "artifact.revise",
            &format!("{}\n{}", app.app.as_str(), caller.action_id),
        );
        Ok(Self {
            actor: ConversationService::written_by(caller, &app).actor()?,
            source: ArtifactSource::App { app: app.app },
            request,
        })
    }
}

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
        caller: &ConversationCaller,
        reader: CommentReader,
        artifact: &ArtifactId,
    ) -> Result<ArtifactListing, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if reader == CommentReader::Checked {
            self.access().admit_to(
                AccessAction::ArtifactRead,
                &record,
                &caller.organization_id,
                caller.answerer(),
            )?;
        }
        let records = self.listed_artifacts(id).await?;
        let versions: Vec<ArtifactRecord> = records
            .into_iter()
            .filter(|record| &record.id == artifact)
            .collect();
        let newest_version = newest(&versions)
            .map(|newest| newest.version)
            .ok_or(ConversationError::ArtifactNotFound)?;
        let change = artifact_change(newest_version, self.comment_changes(id, artifact).await?);
        Ok(ArtifactListing { versions, change })
    }

    async fn comment_changes(
        &self,
        id: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<u64, ConversationError> {
        Ok(self
            .artifact_comment_changes(id)
            .await?
            .get(artifact)
            .copied()
            .unwrap_or(0))
    }

    pub async fn artifact_index(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<ArtifactIndexEntry>, ConversationError> {
        let Some((committed, _)) = self.committed_if_present_with_order(id).await? else {
            return Err(ConversationError::NotFound);
        };
        let records = committed
            .snapshot()
            .map(|snapshot| snapshot.artifacts.clone())
            .unwrap_or_default();
        let comments = self.artifact_comment_changes(id).await?;
        Ok(published_files(&records)
            .into_iter()
            .map(|record| ArtifactIndexEntry {
                artifact: record.id,
                version: record.version,
                change: artifact_change(
                    record.version,
                    comments.get(&record.id).copied().unwrap_or(0),
                ),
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
        caller.actor()?;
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
        let revision = Revision::by(&caller, self.writing_app(&caller)?)?;
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(ConversationError::Unavailable)?;
        let owner = ConversationCaller::owner_of(&record, "revise", "revise")?.principal_id;
        let live = self.resolve(&id, &Self::opener(&record, &caller)?).await?;
        let _slot = self.inner.records.publishes().lock(&id).await;
        let manager = live.agent.session_manager();
        let versions = manager
            .artifact_versions(&ask.artifact)
            .await
            .ok_or(ConversationError::Unavailable)?;
        let receipt = manager
            .artifact_receipt(revision.actor.principal_id(), &revision.request)
            .await;
        let Some(listed) = newest(&versions) else {
            return match receipt {
                Some(recorded) => Ok(ArtifactWritten {
                    recorded,
                    change: artifact_change(
                        recorded.version,
                        self.comment_changes(&id, &recorded.id).await?,
                    ),
                }),
                None => Err(ConversationError::ArtifactNotFound),
            };
        };
        let file = PublishedFile::new(
            Sha256Digest::parse(&ask.digest).map_err(|_| ConversationError::InvalidInput)?,
            listed.file.media_type().clone(),
            ask.size,
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        let outcome = async {
            self.access().admit_to(
                AccessAction::ArtifactRevise,
                &record,
                &caller.organization_id,
                &caller.principal_id,
            )?;
            if let Some(recorded) = receipt {
                return Ok(recorded);
            }
            let read = |file: PublishedFile| HeldRange {
                organization_id: caller.organization_id.clone(),
                principal_id: owner.as_str().to_owned(),
                conversation_id: id.clone(),
                file,
                offset: 0,
                max_bytes: MAX_DOCUMENT_BYTES,
            };
            let base = versions.iter().find(|v| v.version == ask.base_version);
            let replace = match base {
                Some(base) if ask.replace && is_document(base.file.media_type()) => {
                    if base.file.size() > MAX_DOCUMENT_BYTES as u64
                        || file.size() > MAX_DOCUMENT_BYTES as u64
                    {
                        return Err(ConversationError::InvalidInput);
                    }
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
                _ => None,
            };
            let name = listed.name.clone();
            let held = {
                let attachments = attachments.clone();
                let organization = caller.organization_id.clone();
                let id = id.clone();
                let file = file.clone();
                async move {
                    attachments
                        .publish_holds(&organization, &id, &file)
                        .await
                        .unwrap_or(false)
                }
            };
            manager
                .record_artifact(
                    NewArtifact {
                        source: revision.source,
                        name,
                        file: file.clone(),
                        actor: revision.actor,
                        recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
                        fresh: fresh_id().ok_or(ConversationError::Unavailable)?,
                        write: ArtifactWrite::Whole {
                            id: ask.artifact,
                            base: ask.base_version,
                            by: WholeWriter::Person,
                            replace,
                        },
                        request: Some(revision.request.into()),
                    },
                    held,
                )
                .await
                .map_err(record_refusal)
        }
        .await;
        let released = manager
            .release_unnamed(&file, |file| {
                let attachments = attachments.clone();
                let release = AttachmentRelease {
                    organization_id: caller.organization_id.clone(),
                    conversation_id: id.clone(),
                    cause: AttachmentReleaseCause::RevisionRefused,
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    correlation_id: caller.action_id.clone(),
                };
                async move { attachments.release_file(release, &file).await }
            })
            .await;
        if let Some(Err(error)) = released {
            tracing::warn!(conversation = %id, ?error, "a refused revision's upload was not let go of");
        }
        let recorded = outcome?;
        self.inner.live_changes.publish(&id);
        let newest_version = manager
            .artifact_versions(&recorded.id)
            .await
            .and_then(|versions| newest(&versions).map(|newest| newest.version))
            .unwrap_or(recorded.version);
        Ok(ArtifactWritten {
            recorded,
            change: artifact_change(
                newest_version,
                self.comment_changes(&id, &recorded.id).await?,
            ),
        })
    }

    pub async fn save_for_app_in_chat(
        &self,
        id: ConversationId,
        chat: ConversationCaller,
        requested: RequestedConversation,
        caller: ConversationCaller,
        save: AppArtifactSave,
    ) -> Result<Result<ArtifactRecorded, ConversationError>, CreationFailure<ConversationError>>
    {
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
    ) -> Result<ArtifactRecorded, ConversationError> {
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::Act,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let person = ConversationCaller::owner_of(
            &record,
            CommentAuthor::app_surface(&save.app),
            caller.action_id.clone(),
        )?;
        if person.principal_id != save.person {
            return Err(ConversationError::NotFound);
        }
        let actor = person.actor()?;
        let (name, media_type) = save.checked()?;
        let file = PublishedFile::new(
            Sha256Digest::from_bytes(sha2::Sha256::digest(&save.content).into()),
            media_type,
            save.content.len() as u64,
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(ConversationError::Unavailable)?;
        let live = self.resolve(&id, &caller).await?;
        let _slot = self.inner.records.publishes().lock(&id).await;
        let manager = live.agent.session_manager();
        let request = app_request("artifact.save", &caller.action_id);
        let receipt = manager
            .artifact_receipt(person.principal_id.as_str(), &request)
            .await;
        if let Some(recorded) = receipt {
            manager
                .save_retained_lease_records()
                .await
                .map_err(ConversationError::Storage)?;
            self.summarize_saved(&id, name.as_str()).await;
            return Ok(recorded);
        }
        let listed_as = name.clone();
        let outcome = async {
            attachments
                .keep_written(WrittenFile {
                    organization_id: caller.organization_id.clone(),
                    conversation_id: id.clone(),
                    principal_id: person.principal_id.clone(),
                    surface_id: caller.surface_id.clone(),
                    request_id: caller.action_id.clone(),
                    file: file.clone(),
                    bytes: save.content,
                })
                .await?;
            let held = {
                let attachments = attachments.clone();
                let organization = caller.organization_id.clone();
                let id = id.clone();
                let file = file.clone();
                async move {
                    attachments
                        .publish_holds(&organization, &id, &file)
                        .await
                        .unwrap_or(false)
                }
            };
            manager
                .record_artifact(
                    NewArtifact {
                        source: ArtifactSource::App { app: save.app },
                        name,
                        file: file.clone(),
                        actor,
                        recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
                        fresh: fresh_id().ok_or(ConversationError::Unavailable)?,
                        write: ArtifactWrite::Publish,
                        request: Some(request.clone().into()),
                    },
                    held,
                )
                .await
                .map_err(record_refusal)
        }
        .await;
        let released = manager
            .release_unnamed(&file, |file| {
                let attachments = attachments.clone();
                let release = AttachmentRelease {
                    organization_id: caller.organization_id.clone(),
                    conversation_id: id.clone(),
                    cause: AttachmentReleaseCause::RevisionRefused,
                    initiator_principal_id: caller.principal_id.clone(),
                    initiator_surface_id: caller.surface_id.clone(),
                    correlation_id: caller.action_id.clone(),
                };
                async move { attachments.release_file(release, &file).await }
            })
            .await;
        if let Some(Err(error)) = released {
            tracing::warn!(conversation = %id, ?error, "a refused app file was not let go of");
        }
        let recorded = outcome?;
        self.summarize_saved(&id, listed_as.as_str()).await;
        self.inner.live_changes.publish(&id);
        Ok(recorded)
    }

    pub async fn edit_artifact(
        &self,
        source: AgentToolSource,
        artifact: ArtifactId,
        edits: Vec<ArtifactEdit>,
        thread: Option<CommentId>,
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
        if changed.len() > MAX_DOCUMENT_BYTES {
            return Err(EditArtifactError::TooLarge);
        }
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
                comment: thread.map(CommentId::as_artifact_id),
            },
            request: Some(source.caller.action_id.clone().into()),
        };
        self.keep_version(
            &source,
            live.clone(),
            MemoryChunks::of(changed),
            record,
            thread,
        )
        .await
        .map(|kept| kept.recorded)
        .map_err(publish)
    }
}
