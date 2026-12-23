use super::super::{load_conversation, supervised, ConversationService};
use super::artifact_readers::ArtifactReach;
use super::live_documents::{
    agent_author, is_live, live_request, person_author, thread_id, whole_text, SaveError,
};
use super::publish_file::{fresh_id, unix_ms, PublishFileError, MAX_DOCUMENT_BYTES};
use crate::application::{
    AccessAction, AgentToolSource, AttachmentRelease, AttachmentReleaseCause, ConversationCaller,
    ConversationError, HeldRange, HeldRangeError, LibraryRefusal, RequestedConversation,
};
use crate::domain::{Conversation, ConversationDeletion};
use nessa_agent_domain::agent_execution::prompts::{ArtifactAsk, ArtifactShown};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_engine::agent_execution::sessions::SessionManager;
use nessa_agent_ports::agent_execution::{
    commands::CreationFailure,
    permissions::ActionContext,
    sessions::{
        is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile,
        ShownArtifacts, StorageError, StorageFuture,
    },
};
use nessa_artifacts::{
    application::{
        Artifact, ArtifactOwner, ArtifactStore, ArtifactStoreError, ArtifactVersion, ArtifactWrite,
        ChatArtifacts, LinkedArtifact, RecordsError, RequestScope, VersionAsk, VersionDraft,
        WriteRequest, WriteTarget, WritingChat, Written,
    },
    domain::{CommentAuthor, CommentId, CommentRefusal, Place, Refusal, WholeWriter},
};
use nessa_auth::{
    application::{app_credential::AppReach, owner_moves::OwnersSteady},
    domain::{Owner, PrincipalId},
};
use nessa_conversation_core::ConversationId;
use nessa_docs::application::{NewText, Save};
use nessa_docs_core::edits::{locate, EditRefusal, TextEdit};
use nessa_projection::projection::MAX_VIEW_ARTIFACTS;
use nessa_session_view::view::{
    ConversationArtifact, ConversationArtifactActor, ConversationArtifactActorKind,
    ConversationArtifactSource, ConversationArtifactSourceKind, ConversationView,
};
use nessa_types::app_identity::ExtensionAppId;
use sha2::Digest;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactListing {
    pub artifact: Artifact,
    pub versions: Vec<ArtifactVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactIndexEntry {
    pub artifact: ArtifactId,
    pub version: u32,
    pub change: u64,
    pub name: ArtifactName,
    pub place: Place,
}

impl From<Artifact> for ArtifactIndexEntry {
    fn from(artifact: Artifact) -> Self {
        Self {
            artifact: artifact.id,
            version: artifact.newest.number,
            change: artifact.change,
            name: artifact.name,
            place: artifact.place,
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

#[derive(Debug)]
pub enum EditArtifactError {
    Publish(PublishFileError),
    Edit(EditRefusal),
    TooLarge,
}

impl EditArtifactError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Publish(error) => error.code(),
            Self::Edit(EditRefusal::NotFound { .. }) => "edit_not_found",
            Self::Edit(EditRefusal::Ambiguous { .. }) => "edit_ambiguous",
            Self::Edit(EditRefusal::Empty | EditRefusal::TooMany) => "invalid_request",
            Self::TooLarge => "too_large",
        }
    }
}

impl From<SaveError> for EditArtifactError {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::Edit(refusal) => Self::Edit(refusal),
            SaveError::TooLarge => Self::TooLarge,
            SaveError::Service(error) => Self::Publish(PublishFileError::of_service(error)),
        }
    }
}

pub(in crate::application::service) fn app_request(method: &str, action: &str) -> String {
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

pub(in crate::application) fn store_error(error: ArtifactStoreError) -> ConversationError {
    match error {
        ArtifactStoreError::Size => ConversationError::InvalidInput,
        ArtifactStoreError::NotFound => ConversationError::ArtifactNotFound,
        ArtifactStoreError::Records(RecordsError::Refused(refusal)) => match refusal {
            Refusal::ChatGone => ConversationError::Deleted,
            Refusal::RequestConflict => ConversationError::IdempotencyConflict,
            Refusal::NotFound => ConversationError::ArtifactNotFound,
            Refusal::CommentGone => ConversationError::CommentTargetGone,
            Refusal::Stale | Refusal::Moved => ConversationError::StaleVersion,
            Refusal::ReplaceRequired => ConversationError::ReplaceRequired,
            Refusal::NotADocument => ConversationError::NotADocument,
            Refusal::VersionCap => ConversationError::VersionCap,
            Refusal::Quota | Refusal::OwnerFull => ConversationError::Quota,
            Refusal::LinksFull => ConversationError::OutputsFull,
            Refusal::FolderGone => ConversationError::Library(LibraryRefusal::FolderNotFound),
            Refusal::FolderLoop => ConversationError::Library(LibraryRefusal::FolderLoop),
            Refusal::FoldersFull => ConversationError::Library(LibraryRefusal::Full),
            Refusal::OtherOwner => ConversationError::Library(LibraryRefusal::OtherOwner),
            Refusal::KindChanged => ConversationError::Library(LibraryRefusal::KindChanged),
        },
        ArtifactStoreError::Records(RecordsError::CommentRefused(refusal)) => match refusal {
            CommentRefusal::ThreadsFull | CommentRefusal::RepliesFull => {
                ConversationError::CommentsFull
            }
            CommentRefusal::RateLimited => ConversationError::CommentRateLimited,
            CommentRefusal::ThreadGone => ConversationError::CommentTargetGone,
        },
        ArtifactStoreError::Records(RecordsError::Corrupt(detail)) => {
            ConversationError::Storage(StorageError::Corrupt(detail))
        }
        ArtifactStoreError::Records(RecordsError::Deposed | RecordsError::Unavailable(_))
        | ArtifactStoreError::Bytes(_) => ConversationError::Unavailable,
    }
}

pub(in crate::application::service) fn owned_as(record: &Conversation) -> ArtifactOwner {
    ArtifactOwner {
        owner: record.owner().clone(),
        app: record.app_namespace().clone(),
    }
}

pub(in crate::application::service) fn write_request(
    id: &str,
    ask: &serde_json::Value,
) -> Result<WriteRequest, ConversationError> {
    WriteRequest::new(id, ask.to_string().as_bytes()).ok_or(ConversationError::InvalidInput)
}

fn draft(media_type: MediaType, source: ArtifactSource, author: ActionContext) -> VersionDraft {
    VersionDraft {
        media_type,
        source,
        author,
        contributors: Vec::new(),
        recorded_at_ms: unix_ms(nessa_timer::clock::wall_now()),
    }
}

pub(in crate::application) struct BoundArtifacts {
    store: ArtifactStore,
    incarnation: String,
}

#[must_use = "a change is admitted only while this is held"]
pub(in crate::application::service) struct ChangeAdmission {
    pub(in crate::application::service) record: Conversation,
    _steady: OwnersSteady,
}

struct LinkedToChat {
    store: ArtifactStore,
    conversation: ConversationId,
}

impl ShownArtifacts for LinkedToChat {
    fn shown<'a>(&'a self, ask: &'a ArtifactAsk) -> StorageFuture<'a, ArtifactShown> {
        Box::pin(async move {
            let id = ask.artifact();
            let unread = |error: ArtifactStoreError| StorageError::Io(error.to_string());
            let chats = self.store.chats(id).await.map_err(unread)?;
            if !chats
                .iter()
                .any(|link| link.conversation == self.conversation)
            {
                return Ok(ArtifactShown::Removed);
            }
            let artifact = self.store.artifact(id).await.map_err(unread)?;
            Ok(
                artifact.map_or(ArtifactShown::Removed, |artifact| ArtifactShown::Listed {
                    name: artifact.name.as_str().into(),
                    media_type: artifact.newest.file.media_type().as_str().into(),
                    newest: artifact.newest.number,
                }),
            )
        })
    }
}

pub fn artifact_view(artifact: &Artifact, version: &ArtifactVersion) -> ConversationArtifact {
    let execution_id = match &version.source {
        ArtifactSource::Lease { turn, .. } => turn.as_ref().map(|turn| turn.as_str().to_owned()),
        ArtifactSource::Person | ArtifactSource::App { .. } => None,
    };
    let (kind, lease, app, actor) = match &version.source {
        ArtifactSource::Lease { lease, .. } => (
            ConversationArtifactSourceKind::Lease,
            Some(lease.as_str().to_owned()),
            None,
            ConversationArtifactActorKind::Agent,
        ),
        ArtifactSource::Person => (
            ConversationArtifactSourceKind::Person,
            None,
            None,
            ConversationArtifactActorKind::Person,
        ),
        ArtifactSource::App { app } => (
            ConversationArtifactSourceKind::App,
            None,
            Some(app.as_str().to_owned()),
            ConversationArtifactActorKind::Person,
        ),
    };
    ConversationArtifact {
        artifact_id: artifact.id.to_string(),
        version: version.number,
        source: ConversationArtifactSource { kind, lease, app },
        actor: ConversationArtifactActor {
            kind: actor,
            person: version.author.principal_id().into(),
            surface: version.author.surface_id().into(),
            person_name: None,
            execution_id: match actor {
                ConversationArtifactActorKind::Agent => execution_id.clone(),
                ConversationArtifactActorKind::Person => None,
            },
        },
        recorded_at: version.recorded_at_ms,
        execution_id,
        name: artifact.name.as_str().into(),
        title: artifact.title().map(|title| title.as_str().into()),
        digest: version.file.digest().to_string(),
        mime_type: version.file.media_type().as_str().into(),
        size: version.file.size(),
        comment_id: version.comment.map(|comment| comment.to_string()),
    }
}

impl ConversationService {
    pub fn bind_artifacts(&self, store: ArtifactStore, store_identity: [u8; 16]) {
        let incarnation = format!("{:032x}", u128::from_be_bytes(store_identity));
        let _ = self
            .inner
            .publishing
            .artifact_store
            .set(BoundArtifacts { store, incarnation });
    }

    pub fn artifact_store(&self) -> Option<&ArtifactStore> {
        self.inner
            .publishing
            .artifact_store
            .get()
            .map(|bound| &bound.store)
    }

    pub(in crate::application::service) fn artifact_incarnation(&self) -> Option<&str> {
        self.inner
            .publishing
            .artifact_store
            .get()
            .map(|bound| bound.incarnation.as_str())
    }

    pub(in crate::application::service) fn artifacts(
        &self,
    ) -> Result<&ArtifactStore, ConversationError> {
        self.artifact_store()
            .ok_or(ConversationError::MethodUnavailable)
    }

    pub(in crate::application::service) fn bind_shown_artifacts(
        &self,
        id: &ConversationId,
        manager: &SessionManager,
    ) {
        if let Some(store) = self.artifact_store() {
            manager.bind_shown_artifacts(Arc::new(LinkedToChat {
                store: store.clone(),
                conversation: id.clone(),
            }));
        }
    }

    pub(in crate::application::service) async fn admit_change(
        &self,
        action: AccessAction,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<ChangeAdmission, ConversationError> {
        let steady = self.inner.owner_moves.steady().await;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            action,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        self.move_artifacts(caller, id, record.owner()).await?;
        Ok(ChangeAdmission {
            record,
            _steady: steady,
        })
    }

    pub(in crate::application::service) async fn owner_now(
        &self,
        id: &ConversationId,
        _steady: &OwnersSteady,
    ) -> Result<ArtifactOwner, ConversationError> {
        load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .filter(|record| record.deletion().is_none())
            .map(|record| owned_as(&record))
            .ok_or(ConversationError::NotFound)
    }

    pub(in crate::application::service) async fn linked(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<LinkedArtifact>, ConversationError> {
        match self.artifact_store() {
            Some(store) => store.in_chat(id.clone()).await.map_err(store_error),
            None => Ok(Vec::new()),
        }
    }

    pub(in crate::application::service) async fn show_artifacts(
        &self,
        id: &ConversationId,
        view: &mut ConversationView,
    ) {
        let linked = match self.linked(id).await {
            Ok(linked) => linked,
            Err(error) => {
                tracing::warn!(conversation = %id, ?error, "a chat is shown without its artifacts");
                view.artifacts = Vec::new();
                view.artifacts_total = 0;
                view.artifacts_unread = true;
                view.revision = format!("{}:art:unread", view.revision);
                return;
            }
        };
        view.artifacts_total = u32::try_from(linked.len()).unwrap_or(u32::MAX);
        if linked.is_empty() {
            view.artifacts = Vec::new();
            return;
        }
        let shown = &linked[linked.len().saturating_sub(MAX_VIEW_ARTIFACTS)..];
        let mut digest = sha2::Sha256::new();
        digest.update(view.artifacts_total.to_be_bytes());
        for each in shown {
            digest.update(each.artifact.id.to_string().as_bytes());
            digest.update(each.artifact.change.to_be_bytes());
        }
        view.revision = format!("{}:art:{:x}", view.revision, digest.finalize());
        view.artifacts = shown
            .iter()
            .map(|each| artifact_view(&each.artifact, &each.artifact.newest))
            .collect();
    }

    pub(in crate::application::service) async fn release_artifacts(
        &self,
        record: &Conversation,
        deletion: &ConversationDeletion,
        by: &ActionContext,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        let artifacts = if deletion.takes_artifacts() {
            ChatArtifacts::Delete
        } else {
            ChatArtifacts::Keep
        };
        store
            .release_chat(
                record.id().clone(),
                owned_as(record),
                artifacts,
                by.clone(),
                deletion.requested_at_ms(),
            )
            .await
            .map(drop)
            .map_err(store_error)
    }

    pub(in crate::application::service) async fn move_artifacts(
        &self,
        caller: &ConversationCaller,
        id: &ConversationId,
        to: &Owner,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        store
            .move_owner(
                id.clone(),
                to.clone(),
                caller.actor()?,
                self.inner.clock.unix_milliseconds(),
            )
            .await
            .map(drop)
            .map_err(store_error)
    }

    pub(in crate::application::service) async fn linked_artifact(
        &self,
        id: &ConversationId,
        artifact: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        let store = self.artifacts()?;
        let chats = store.chats(artifact).await.map_err(store_error)?;
        if !chats.iter().any(|link| &link.conversation == id) {
            return Err(ConversationError::ArtifactNotFound);
        }
        store
            .artifact(artifact)
            .await
            .map_err(store_error)?
            .ok_or(ConversationError::ArtifactNotFound)
    }

    pub(in crate::application::service) async fn document_bytes(
        &self,
        artifact: ArtifactId,
        version: u32,
    ) -> Result<Vec<u8>, ConversationError> {
        self.artifacts()?
            .read(artifact, version, 0, MAX_DOCUMENT_BYTES)
            .await
            .map(|(_, bytes)| bytes)
            .map_err(store_error)
    }

    pub async fn artifact_versions(
        &self,
        reach: &ArtifactReach,
        caller: &ConversationCaller,
        artifact: &ArtifactId,
    ) -> Result<ArtifactListing, ConversationError> {
        let listed = self
            .reached_artifact(AccessAction::ArtifactRead, reach, caller, *artifact)
            .await?;
        let versions = self
            .artifacts()?
            .versions(*artifact)
            .await
            .map_err(store_error)?;
        if versions.is_empty() {
            return Err(ConversationError::ArtifactNotFound);
        }
        Ok(ArtifactListing {
            artifact: listed,
            versions,
        })
    }

    pub async fn artifact_index(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<ArtifactIndexEntry>, ConversationError> {
        Ok(self
            .linked(id)
            .await?
            .into_iter()
            .map(|linked| linked.artifact.into())
            .collect())
    }

    pub async fn artifacts_changed(&self, artifact: ArtifactId) {
        let Some(store) = self.artifact_store() else {
            return;
        };
        match store.chats(artifact).await {
            Ok(chats) => {
                for link in chats {
                    self.inner.live_changes.publish(&link.conversation);
                }
            }
            Err(error) => {
                tracing::warn!(%artifact, %error, "chats showing a changed artifact were not told");
            }
        }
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
        let digest =
            Sha256Digest::parse(&ask.digest).map_err(|_| ConversationError::InvalidInput)?;
        let actor = revision.actor;
        let request = write_request(
            &revision.request,
            &serde_json::json!([
                "revise",
                ask.artifact.to_string(),
                ask.base_version,
                digest.to_string(),
                ask.replace
            ]),
        )?;
        let answered = self
            .artifacts()?
            .answered(
                RequestScope::Chat(id.clone()),
                actor.clone(),
                request.clone(),
            )
            .await
            .map_err(store_error)?;
        let listed = match (self.linked_artifact(&id, ask.artifact).await, answered) {
            (Ok(listed), _) => listed,
            (Err(ConversationError::ArtifactNotFound), Some(written)) => return Ok(written),
            (Err(error), _) => return Err(error),
        };
        let live_document = is_live(listed.newest.file.media_type());
        let file = PublishedFile::new(digest, listed.newest.file.media_type().clone(), ask.size)
            .map_err(|_| ConversationError::InvalidInput)?;
        let live = self.resolve(&id, &Self::opener(&record, &caller)?).await?;
        let outcome = async {
            let store = self.artifacts()?;
            let answered = store
                .answered(
                    RequestScope::Chat(id.clone()),
                    actor.clone(),
                    request.clone(),
                )
                .await
                .map_err(store_error)?;
            if let Some(written) = answered {
                return Ok(written);
            }
            if live_document {
                let (author, request) = (person_author(&actor), live_request(&request));
                if let Some(written) = self.saved_live(&listed, &author, &request).await? {
                    return Ok(written);
                }
            }
            if !is_document(file.media_type()) {
                return Err(ConversationError::NotADocument);
            }
            if file.size() > MAX_DOCUMENT_BYTES as u64 {
                return Err(ConversationError::InvalidInput);
            }
            let content = attachments
                .read_held_whole(HeldRange {
                    organization_id: caller.organization_id.clone(),
                    principal_id: owner.as_str().to_owned(),
                    conversation_id: id.clone(),
                    file: file.clone(),
                    offset: 0,
                    max_bytes: MAX_DOCUMENT_BYTES,
                })
                .await
                .map_err(|error| match error {
                    HeldRangeError::NotHeld => ConversationError::AttachmentNotFound,
                    HeldRangeError::Busy | HeldRangeError::Unavailable => {
                        ConversationError::Unavailable
                    }
                })?;
            if live_document {
                let (base, text) = (ask.base_version, whole_text(content)?);
                let save = Save {
                    author: person_author(&actor),
                    request: live_request(&request),
                    new: match ask.replace {
                        true => NewText::Replacement { base, text },
                        false => NewText::Whole { base, text },
                    },
                    thread: None,
                };
                self.ready_live(&listed).await?;
                let admitted = self
                    .admit_change(AccessAction::ArtifactRevise, &id, &caller)
                    .await?;
                let taken = self.take_live(&id, &listed, &save).await?;
                drop(admitted);
                return Ok(self.finish_live(&listed, &save, taken).await?);
            }
            let replaced = if ask.replace {
                self.replacement(&listed, ask.base_version, &content)
                    .await?
            } else {
                None
            };
            let placed = store.place(content).await.map_err(store_error)?;
            let admitted = self
                .admit_change(AccessAction::ArtifactRevise, &id, &caller)
                .await?;
            placed
                .record(ArtifactWrite {
                    target: WriteTarget::Artifact {
                        id: ask.artifact,
                        chat: Some(WritingChat {
                            conversation: id.clone(),
                            owner: admitted.record.owner().clone(),
                        }),
                    },
                    ask: VersionAsk::Whole {
                        base: ask.base_version,
                        by: WholeWriter::Person,
                        replaced,
                    },
                    request: Some(request),
                    version: draft(file.media_type().clone(), revision.source, actor),
                })
                .await
                .map_err(store_error)
        }
        .await;
        let released = live
            .agent
            .session_manager()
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
        let written = outcome?;
        if !live_document {
            self.artifacts_changed(written.id).await;
        }
        Ok(written)
    }

    pub(in crate::application::service) async fn replacement(
        &self,
        listed: &Artifact,
        base: u32,
        content: &[u8],
    ) -> Result<Option<ArtifactReplacement>, ConversationError> {
        if base == 0 || base > listed.newest.number || !is_document(listed.newest.file.media_type())
        {
            return Ok(None);
        }
        let before = self.document_bytes(listed.id, base).await?;
        Ok(Some(ArtifactReplacement::between(&before, content)))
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
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::Act,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let of_person = |record: &Conversation| {
            ConversationCaller::owner_of(
                record,
                CommentAuthor::app_surface(&save.app),
                caller.action_id.clone(),
            )
            .and_then(|person| match person.principal_id == save.person {
                true => person.actor(),
                false => Err(ConversationError::NotFound),
            })
        };
        of_person(&record)?;
        let (name, media_type) = save.checked()?;
        let digest = Sha256Digest::from_bytes(sha2::Sha256::digest(&save.content).into());
        let request = write_request(
            &app_request("artifact.save", &caller.action_id),
            &serde_json::json!([
                "save",
                save.app.as_str(),
                name.as_str(),
                media_type.as_str(),
                digest.to_string()
            ]),
        )?;
        let live = self.resolve(&id, &caller).await?;
        let project = self.project_of_chat(&id).await?;
        let placed = self
            .artifacts()?
            .place(save.content)
            .await
            .map_err(store_error)?;
        let admitted = self.admit_change(AccessAction::Act, &id, &caller).await?;
        let actor = of_person(&admitted.record)?;
        let written = placed
            .record(ArtifactWrite {
                target: WriteTarget::Named {
                    conversation: id.clone(),
                    owner: owned_as(&admitted.record),
                    name: name.clone(),
                    fresh: fresh_id().ok_or(ConversationError::Unavailable)?,
                    project,
                },
                ask: VersionAsk::Publish,
                request: Some(request),
                version: draft(media_type, ArtifactSource::App { app: save.app }, actor),
            })
            .await
            .map_err(store_error)?;
        drop(admitted);
        live.agent
            .session_manager()
            .save_retained_lease_records()
            .await
            .map_err(ConversationError::Storage)?;
        self.summarize_saved(&id, name.as_str()).await;
        self.artifacts_changed(written.id).await;
        Ok(written)
    }

    pub async fn edit_artifact(
        &self,
        source: AgentToolSource,
        artifact: ArtifactId,
        edits: Vec<TextEdit>,
        thread: Option<CommentId>,
    ) -> Result<Written, EditArtifactError> {
        let publish = EditArtifactError::Publish;
        let of_store = |error| publish(PublishFileError::of_store(error));
        let of_service = |error| publish(PublishFileError::of_service(error));
        let live = self
            .live(&source.source)
            .await
            .ok_or(publish(PublishFileError::LeaseEnded))?;
        let actor = Self::agent_actor(&source).map_err(publish)?;
        let changes: Vec<_> = edits.iter().map(|edit| [&edit.old, &edit.new]).collect();
        let request = write_request(
            &source.caller.action_id,
            &serde_json::json!([
                "edit",
                artifact.to_string(),
                changes,
                thread.map(|thread| thread.to_string())
            ]),
        )
        .map_err(of_service)?;
        let store = self.artifacts().map_err(of_service)?;
        let _slot = self.inner.records.publishes().lock(&source.source).await;
        if let Some(written) = store
            .answered(
                RequestScope::Chat(source.source.clone()),
                actor.clone(),
                request.clone(),
            )
            .await
            .map_err(of_store)?
        {
            return Ok(written);
        }
        let listed = self
            .linked_artifact(&source.source, artifact)
            .await
            .map_err(of_service)?;
        if is_live(listed.newest.file.media_type()) {
            let save = Save {
                author: agent_author(&source, &actor),
                request: live_request(&request),
                new: NewText::Edits(edits),
                thread: thread.map(thread_id),
            };
            let answered = self.saved_live(&listed, &save.author, &save.request).await;
            if let Some(written) = answered.map_err(of_service)? {
                return Ok(written);
            }
            return Ok(self
                .save_live_under_lease(&source, live, listed, actor, save)
                .await
                .map_err(publish)??);
        }
        let newest = listed.newest;
        if !is_document(newest.file.media_type()) {
            return Err(publish(PublishFileError::NotADocument));
        }
        if newest.file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(EditArtifactError::TooLarge);
        }
        let text = self
            .document_bytes(artifact, newest.number)
            .await
            .map_err(of_service)?;
        let text = whole_text(text).map_err(of_service)?;
        let changed = locate(&text, &edits).map_err(EditArtifactError::Edit)?;
        let changed = changed.text.into_bytes();
        if changed.is_empty() || changed.len() > MAX_DOCUMENT_BYTES {
            return Err(EditArtifactError::TooLarge);
        }
        let conversation = source.source.clone();
        let edited_by = Self::agent_source(&source);
        self.write_under_lease(&source, live, changed, move |owner| ArtifactWrite {
            target: WriteTarget::Artifact {
                id: artifact,
                chat: Some(WritingChat {
                    conversation,
                    owner: owner.owner,
                }),
            },
            ask: VersionAsk::Patch {
                from: newest.number,
                comment: thread.map(CommentId::as_artifact_id),
            },
            request: Some(request),
            version: draft(newest.file.media_type().clone(), edited_by, actor),
        })
        .await
        .map_err(publish)
    }
}

#[cfg(test)]
#[path = "../../../../tests/conversation/artifact_view.rs"]
mod tests;
