use crate::artifact_comments::CommentReader;
use crate::artifact_readers::ArtifactReach;
use crate::library_places::project_of;
use crate::live_documents::{
    agent_author, is_live, live_request, person_author, thread_id, whole_text, SaveError,
};
use crate::publish_file::{fresh_id, PublishFileError, MAX_DOCUMENT_BYTES};
use crate::{supervised, ChatArtifacts};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    leases::LeaseId,
    prompts::{ArtifactAsk, ArtifactShown},
};
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{
        is_document, ArtifactId, ArtifactName, ArtifactReplacement, ArtifactSource, PublishedFile,
        ShownArtifacts, StorageError, StorageFuture,
    },
};
use nessa_artifacts::{
    application::{
        Artifact, ArtifactOwner, ArtifactStore, ArtifactStoreError, ArtifactVersion, ArtifactWrite,
        ChatArtifacts as StoreChatArtifacts, LinkedArtifact, RecordsError, RequestScope,
        VersionAsk, VersionDraft, WriteRequest, WriteTarget, WritingChat, Written,
    },
    domain::{CommentAuthor, CommentId, CommentRefusal, Place, Refusal, WholeWriter},
};
use nessa_auth_core::{Owner, OwnerRef, PrincipalId};
use nessa_auth_ports::domain::AppNamespace;
use nessa_chat_ports::{
    ChatAppArtifactSave, ChatArtifactAction, ChatCaller, ChatDeleted, ChatDeletionDisposition,
    ChatOwner, ChatOwnersSteady, ChatParts, ChatPortError, ChatRevise, ChatRevisePreflight,
    ChatWritten, LinkedChatArtifact, OwnerChanged, ProjectLeft, ReadHeldBytes, ReadLinkedArtifact,
    WritingApp,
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

#[derive(Clone, Debug)]
pub struct ChatAgentSource {
    pub caller: ChatCaller,
    pub conversation: ConversationId,
    pub execution: ExecutionId,
    pub lease: LeaseId,
    pub asked_of: PrincipalId,
}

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

pub use nessa_chat_ports::{AppArtifactSave, MAX_APP_ARTIFACT_BYTES};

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
            SaveError::Port(error) => Self::Publish(PublishFileError::of_port(error)),
        }
    }
}

pub(crate) fn app_request(method: &str, action: &str) -> String {
    let digest = sha2::Sha256::digest(action.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{method} {hex}")
}

pub(crate) fn namespace_of(app: &Option<ExtensionAppId>) -> AppNamespace {
    match app {
        Some(app) => AppNamespace::Extension(app.clone()),
        None => AppNamespace::Nessa,
    }
}

pub(crate) fn app_from_namespace(app: &AppNamespace) -> Option<&ExtensionAppId> {
    match app {
        AppNamespace::Nessa => None,
        AppNamespace::Extension(app) => Some(app),
    }
}

pub(crate) fn artifact_owner(chat: &ChatOwner) -> ArtifactOwner {
    ArtifactOwner {
        owner: chat.owner.clone(),
        app: namespace_of(&chat.app),
    }
}

fn chat_written(written: Written) -> ChatWritten {
    ChatWritten {
        id: written.id,
        version: written.version,
        change: written.change,
        added: written.added,
    }
}

struct Revision {
    source: ArtifactSource,
    actor: ActionContext,
    request: String,
}

impl Revision {
    fn by(caller: &ChatCaller, app: Option<WritingApp>) -> Result<Self, ChatPortError> {
        let Some(app) = app else {
            return Ok(Self {
                source: ArtifactSource::Person,
                actor: caller.actor()?,
                request: caller.action_id.clone(),
            });
        };
        let request = app_request(
            "artifacts.addVersion",
            &format!("{}\n{}", app.app.as_str(), caller.action_id),
        );
        Ok(Self {
            actor: ChatArtifacts::written_by(caller, &app).actor()?,
            source: ArtifactSource::App { app: app.app },
            request,
        })
    }
}

pub(crate) fn store_error(error: ArtifactStoreError) -> ChatPortError {
    match error {
        ArtifactStoreError::Size => ChatPortError::InvalidInput,
        ArtifactStoreError::NotFound => ChatPortError::ArtifactNotFound,
        ArtifactStoreError::Records(RecordsError::Refused(refusal)) => match refusal {
            Refusal::ChatGone => ChatPortError::Deleted,
            Refusal::RequestConflict => ChatPortError::IdempotencyConflict,
            Refusal::NotFound => ChatPortError::ArtifactNotFound,
            Refusal::CommentGone => ChatPortError::CommentTargetGone,
            Refusal::Stale | Refusal::Moved => ChatPortError::StaleVersion,
            Refusal::ReplaceRequired => ChatPortError::ReplaceRequired,
            Refusal::NotADocument => ChatPortError::NotADocument,
            Refusal::VersionCap => ChatPortError::VersionCap,
            Refusal::Quota | Refusal::OwnerFull => ChatPortError::Quota,
            Refusal::LinksFull => ChatPortError::OutputsFull,
            Refusal::FolderGone => ChatPortError::LibraryFolderNotFound,
            Refusal::FolderLoop => ChatPortError::LibraryFolderLoop,
            Refusal::FoldersFull => ChatPortError::LibraryFull,
            Refusal::OtherOwner => ChatPortError::LibraryOtherOwner,
            Refusal::KindChanged => ChatPortError::LibraryKindChanged,
        },
        ArtifactStoreError::Records(RecordsError::CommentRefused(refusal)) => match refusal {
            CommentRefusal::ThreadsFull | CommentRefusal::RepliesFull => {
                ChatPortError::CommentsFull
            }
            CommentRefusal::RateLimited => ChatPortError::CommentRateLimited,
            CommentRefusal::ThreadGone => ChatPortError::CommentTargetGone,
        },
        ArtifactStoreError::Records(RecordsError::Corrupt(detail)) => {
            ChatPortError::Corrupt(detail)
        }
        ArtifactStoreError::Records(RecordsError::Deposed | RecordsError::Unavailable(_))
        | ArtifactStoreError::Bytes(_) => ChatPortError::Unavailable,
    }
}

pub(crate) fn write_request(
    id: &str,
    ask: &serde_json::Value,
) -> Result<WriteRequest, ChatPortError> {
    WriteRequest::new(id, ask.to_string().as_bytes()).ok_or(ChatPortError::InvalidInput)
}

#[must_use = "a change is admitted only while this is held"]
pub(crate) struct ChangeAdmission {
    pub(crate) owner: ChatOwner,
    _steady: ChatOwnersSteady,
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
        turn_offset: None,
        name: artifact.name.as_str().into(),
        title: artifact.title().map(|title| title.as_str().into()),
        digest: version.file.digest().to_string(),
        mime_type: version.file.media_type().as_str().into(),
        size: version.file.size(),
        comment_id: version.comment.map(|comment| comment.to_string()),
    }
}

/// Anchors each turn-scoped artifact to the intra-turn part offset where the
/// agent published it, so published files stay where they were shown across
/// steering messages.
pub fn place_artifacts(
    messages: &[nessa_session_view::view::ConversationMessage],
    artifacts: &mut [ConversationArtifact],
) {
    for artifact in artifacts {
        let Some(turn_id) = artifact.execution_id.as_deref() else {
            continue;
        };
        let Some(message) = messages
            .iter()
            .find(|message| message.execution_id == turn_id)
        else {
            continue;
        };
        artifact.turn_offset = message
            .parts
            .iter()
            .rev()
            .find(|part| part.text.contains(&artifact.artifact_id))
            .map(|part| part.offset);
    }
}

impl ChatArtifacts {
    fn draft(
        &self,
        media_type: MediaType,
        source: ArtifactSource,
        author: ActionContext,
    ) -> VersionDraft {
        VersionDraft {
            media_type,
            source,
            author,
            contributors: Vec::new(),
            recorded_at_ms: self.facts().now_ms(),
        }
    }

    pub(crate) async fn admit_change(
        &self,
        action: ChatArtifactAction,
        id: &ConversationId,
        caller: &ChatCaller,
    ) -> Result<ChangeAdmission, ChatPortError> {
        let steady = self.facts().owners_steady().await;
        let owner = self.facts().admit_chat(action, id, caller, false).await?;
        self.move_artifacts(caller, id, &owner.owner).await?;
        Ok(ChangeAdmission {
            owner,
            _steady: steady,
        })
    }

    pub(crate) async fn owner_now(
        &self,
        id: &ConversationId,
        _steady: &ChatOwnersSteady,
    ) -> Result<ArtifactOwner, ChatPortError> {
        self.facts()
            .conversation_owner(id)
            .await?
            .filter(|record| !record.deleted)
            .map(|record| artifact_owner(&record))
            .ok_or(ChatPortError::NotFound)
    }

    pub(crate) async fn linked(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<LinkedArtifact>, ChatPortError> {
        match self.artifact_store() {
            Some(store) => store.in_chat(id.clone()).await.map_err(store_error),
            None => Ok(Vec::new()),
        }
    }

    pub(crate) async fn show_artifacts(&self, id: &ConversationId, view: &mut ConversationView) {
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
        place_artifacts(&view.messages, &mut view.artifacts);
    }

    pub(crate) async fn move_artifacts(
        &self,
        caller: &ChatCaller,
        id: &ConversationId,
        to: &Owner,
    ) -> Result<(), ChatPortError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        store
            .move_owner(
                id.clone(),
                to.clone(),
                caller.actor()?,
                self.facts().now_ms(),
            )
            .await
            .map(drop)
            .map_err(store_error)
    }

    pub(crate) async fn linked_artifact(
        &self,
        id: &ConversationId,
        artifact: ArtifactId,
    ) -> Result<Artifact, ChatPortError> {
        let store = self.artifacts()?;
        let chats = store.chats(artifact).await.map_err(store_error)?;
        if !chats.iter().any(|link| &link.conversation == id) {
            return Err(ChatPortError::ArtifactNotFound);
        }
        store
            .artifact(artifact)
            .await
            .map_err(store_error)?
            .ok_or(ChatPortError::ArtifactNotFound)
    }

    pub(crate) async fn document_bytes(
        &self,
        artifact: ArtifactId,
        version: u32,
    ) -> Result<Vec<u8>, ChatPortError> {
        self.artifacts()?
            .read(artifact, version, 0, MAX_DOCUMENT_BYTES)
            .await
            .map(|(_, bytes)| bytes)
            .map_err(store_error)
    }

    pub async fn artifact_versions(
        &self,
        reach: &ArtifactReach,
        caller: &ChatCaller,
        artifact: &ArtifactId,
    ) -> Result<ArtifactListing, ChatPortError> {
        let listed = self
            .reached_artifact(ChatArtifactAction::ArtifactRead, reach, caller, *artifact)
            .await?;
        let versions = self
            .artifacts()?
            .versions(*artifact)
            .await
            .map_err(store_error)?;
        if versions.is_empty() {
            return Err(ChatPortError::ArtifactNotFound);
        }
        Ok(ArtifactListing {
            artifact: listed,
            versions,
        })
    }

    pub async fn artifacts_changed(&self, artifact: ArtifactId) {
        let Some(store) = self.artifact_store() else {
            return;
        };
        match store.chats(artifact).await {
            Ok(chats) => {
                for link in chats {
                    self.facts().notify_changed(&link.conversation);
                }
            }
            Err(error) => {
                tracing::warn!(%artifact, %error, "chats showing a changed artifact were not told");
            }
        }
    }

    pub(crate) async fn replacement(
        &self,
        listed: &Artifact,
        base: u32,
        content: &[u8],
    ) -> Result<Option<ArtifactReplacement>, ChatPortError> {
        if base == 0 || base > listed.newest.number || !is_document(listed.newest.file.media_type())
        {
            return Ok(None);
        }
        let before = self.document_bytes(listed.id, base).await?;
        Ok(Some(ArtifactReplacement::between(&before, content)))
    }

    pub async fn edit_artifact(
        &self,
        source: ChatAgentSource,
        artifact: ArtifactId,
        edits: Vec<TextEdit>,
        thread: Option<CommentId>,
    ) -> Result<Written, EditArtifactError> {
        let publish = EditArtifactError::Publish;
        let of_store = |error| publish(PublishFileError::of_store(error));
        let of_port = |error| publish(PublishFileError::of_port(error));
        if !self.facts().is_running(&source.conversation).await {
            return Err(publish(PublishFileError::LeaseEnded));
        }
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
        .map_err(of_port)?;
        let store = self.artifacts().map_err(of_port)?;
        let _slot = self.lock_publish(&source.conversation).await;
        if let Some(written) = store
            .answered(
                RequestScope::Chat(source.conversation.clone()),
                actor.clone(),
                request.clone(),
            )
            .await
            .map_err(of_store)?
        {
            return Ok(written);
        }
        let listed = self
            .linked_artifact(&source.conversation, artifact)
            .await
            .map_err(of_port)?;
        if is_live(listed.newest.file.media_type()) {
            let save = Save {
                author: agent_author(&source, &actor),
                request: live_request(&request),
                new: NewText::Edits(edits),
                thread: thread.map(thread_id),
            };
            let answered = self.saved_live(&listed, &save.author, &save.request).await;
            if let Some(written) = answered.map_err(of_port)? {
                return Ok(written);
            }
            return Ok(self
                .save_live_under_lease(&source, listed, actor, save)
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
            .map_err(of_port)?;
        let text = whole_text(text).map_err(of_port)?;
        let changed = locate(&text, &edits).map_err(EditArtifactError::Edit)?;
        let changed = changed.text.into_bytes();
        if changed.is_empty() || changed.len() > MAX_DOCUMENT_BYTES {
            return Err(EditArtifactError::TooLarge);
        }
        let conversation = source.conversation.clone();
        let edited_by = Self::agent_source(&source);
        let version = self.draft(newest.file.media_type().clone(), edited_by, actor);
        self.write_under_lease(&source, changed, move |owner| ArtifactWrite {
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
            version,
        })
        .await
        .map_err(publish)
    }

    async fn revise_preflight_inner(
        &self,
        ask: &ChatRevise,
    ) -> Result<ChatRevisePreflight, ChatPortError> {
        let revision = Revision::by(&ask.caller, self.facts().writing_app(&ask.caller)?)?;
        let digest = Sha256Digest::parse(&ask.digest).map_err(|_| ChatPortError::InvalidInput)?;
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
                RequestScope::Chat(ask.conversation.clone()),
                revision.actor,
                request,
            )
            .await
            .map_err(store_error)?;
        match (
            self.linked_artifact(&ask.conversation, ask.artifact).await,
            answered,
        ) {
            (Ok(listed), _) => Ok(ChatRevisePreflight::Ready {
                media_type: listed.newest.file.media_type().as_str().to_owned(),
            }),
            (Err(ChatPortError::ArtifactNotFound), Some(written)) => {
                Ok(ChatRevisePreflight::AlreadyWritten(chat_written(written)))
            }
            (Err(error), _) => Err(error),
        }
    }

    async fn revise_artifact_inner(
        &self,
        ask: ChatRevise,
        read_bytes: ReadHeldBytes,
    ) -> Result<ChatWritten, ChatPortError> {
        let revision = Revision::by(&ask.caller, self.facts().writing_app(&ask.caller)?)?;
        let digest = Sha256Digest::parse(&ask.digest).map_err(|_| ChatPortError::InvalidInput)?;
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
        let store = self.artifacts()?;
        if let Some(written) = store
            .answered(
                RequestScope::Chat(ask.conversation.clone()),
                actor.clone(),
                request.clone(),
            )
            .await
            .map_err(store_error)?
        {
            return Ok(chat_written(written));
        }
        let listed = self
            .linked_artifact(&ask.conversation, ask.artifact)
            .await?;
        let live_document = is_live(listed.newest.file.media_type());
        let file = PublishedFile::new(digest, listed.newest.file.media_type().clone(), ask.size)
            .map_err(|_| ChatPortError::InvalidInput)?;
        if live_document {
            let (author, live_req) = (person_author(&actor), live_request(&request));
            if let Some(written) = self.saved_live(&listed, &author, &live_req).await? {
                return Ok(chat_written(written));
            }
        }
        if !is_document(file.media_type()) {
            return Err(ChatPortError::NotADocument);
        }
        if file.size() > MAX_DOCUMENT_BYTES as u64 {
            return Err(ChatPortError::InvalidInput);
        }
        let content = read_bytes().await?;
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
                .admit_change(
                    ChatArtifactAction::ArtifactRevise,
                    &ask.conversation,
                    &ask.caller,
                )
                .await?;
            let taken = self.take_live(&ask.conversation, &listed, &save).await?;
            drop(admitted);
            let written = self.finish_live(&listed, &save, taken).await?;
            return Ok(chat_written(written));
        }
        let replaced = if ask.replace {
            self.replacement(&listed, ask.base_version, &content)
                .await?
        } else {
            None
        };
        let placed = store.place(content).await.map_err(store_error)?;
        let admitted = self
            .admit_change(
                ChatArtifactAction::ArtifactRevise,
                &ask.conversation,
                &ask.caller,
            )
            .await?;
        let written = placed
            .record(ArtifactWrite {
                target: WriteTarget::Artifact {
                    id: ask.artifact,
                    chat: Some(WritingChat {
                        conversation: ask.conversation.clone(),
                        owner: admitted.owner.owner.clone(),
                    }),
                },
                ask: VersionAsk::Whole {
                    base: ask.base_version,
                    by: WholeWriter::Person,
                    replaced,
                },
                request: Some(request),
                version: self.draft(file.media_type().clone(), revision.source, actor),
            })
            .await
            .map_err(store_error)?;
        drop(admitted);
        self.artifacts_changed(written.id).await;
        Ok(chat_written(written))
    }

    async fn save_app_artifact_inner(
        &self,
        save: ChatAppArtifactSave,
    ) -> Result<ChatWritten, ChatPortError> {
        let (name, media_type) = save.checked()?;
        let digest = Sha256Digest::from_bytes(sha2::Sha256::digest(&save.content).into());
        let request = write_request(
            &app_request("artifacts.create", &save.caller.action_id),
            &serde_json::json!([
                "save",
                save.app.as_str(),
                name.as_str(),
                media_type.as_str(),
                digest.to_string()
            ]),
        )?;
        let project = self.project_of_chat(&save.conversation).await?;
        let placed = self
            .artifacts()?
            .place(save.content)
            .await
            .map_err(store_error)?;
        let admitted = self
            .admit_change(ChatArtifactAction::Act, &save.conversation, &save.caller)
            .await?;
        let actor = match admitted.owner.owner.subject() {
            OwnerRef::Person(person) if person == &save.person => ActionContext::new(
                person.as_str(),
                CommentAuthor::app_surface(&save.app),
                &save.caller.action_id,
            )
            .map_err(|_| ChatPortError::InvalidInput)?,
            _ => return Err(ChatPortError::NotFound),
        };
        let written = placed
            .record(ArtifactWrite {
                target: WriteTarget::Named {
                    conversation: save.conversation.clone(),
                    owner: artifact_owner(&admitted.owner),
                    name,
                    fresh: fresh_id().ok_or(ChatPortError::Unavailable)?,
                    project,
                },
                ask: VersionAsk::Publish,
                request: Some(request),
                version: self.draft(media_type, ArtifactSource::App { app: save.app }, actor),
            })
            .await
            .map_err(store_error)?;
        drop(admitted);
        self.artifacts_changed(written.id).await;
        Ok(chat_written(written))
    }
}

#[async_trait]
impl ChatParts for ChatArtifacts {
    async fn owner_changed(&self, event: &OwnerChanged) -> Result<(), ChatPortError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        store
            .move_owner(
                event.conversation.clone(),
                event.to.clone(),
                event.by.clone(),
                event.moved_at_ms,
            )
            .await
            .map(drop)
            .map_err(store_error)
    }

    async fn chat_deleted(&self, event: &ChatDeleted) -> Result<(), ChatPortError> {
        let Some(store) = self.artifact_store() else {
            return Ok(());
        };
        let artifacts = match event.disposition {
            ChatDeletionDisposition::DeleteArtifacts => StoreChatArtifacts::Delete,
            ChatDeletionDisposition::KeepArtifacts => StoreChatArtifacts::Keep,
        };
        store
            .release_chat(
                event.conversation.clone(),
                ArtifactOwner {
                    owner: event.owner.clone(),
                    app: namespace_of(&event.app),
                },
                artifacts,
                event.by.clone(),
                event.requested_at_ms,
            )
            .await
            .map(drop)
            .map_err(store_error)
    }

    async fn leave_project(&self, event: &ProjectLeft) -> Result<(), ChatPortError> {
        let (Some(store), Some(project)) = (self.artifact_store(), project_of(&event.project_id))
        else {
            return Ok(());
        };
        store
            .leave_project(project, event.by.clone(), event.left_at_ms)
            .await
            .map_err(store_error)
    }

    async fn owner_deleted(&self, caller: &ChatCaller, owner: &Owner) -> Result<(), ChatPortError> {
        self.delete_owned_artifacts(caller, owner).await
    }

    async fn show_in_view(&self, conversation: &ConversationId, view: &mut ConversationView) {
        self.show_artifacts(conversation, view).await;
    }

    fn shown_artifacts(&self, conversation: &ConversationId) -> Option<Arc<dyn ShownArtifacts>> {
        self.artifact_store().map(|store| {
            Arc::new(LinkedToChat {
                store: store.clone(),
                conversation: conversation.clone(),
            }) as Arc<dyn ShownArtifacts>
        })
    }

    async fn linked_artifacts(
        &self,
        conversation: &ConversationId,
    ) -> Result<Vec<LinkedChatArtifact>, ChatPortError> {
        let linked = self.linked(conversation).await?;
        Ok(linked
            .into_iter()
            .map(|entry| LinkedChatArtifact {
                id: entry.artifact.id,
                name: entry.artifact.name.as_str().to_owned(),
                media_type: entry.artifact.newest.file.media_type().as_str().to_owned(),
                version: entry.artifact.newest.number,
                size: entry.artifact.newest.file.size(),
                digest: *entry.artifact.newest.file.digest(),
            })
            .collect())
    }

    async fn read_linked_artifact(
        &self,
        conversation: &ConversationId,
        artifact: ArtifactId,
        version: Option<u32>,
        max_bytes: usize,
    ) -> Result<ReadLinkedArtifact, ChatPortError> {
        let listed = self.linked_artifact(conversation, artifact).await?;
        let asked = version.unwrap_or(listed.newest.number);
        let (chosen, bytes) = self
            .artifacts()?
            .read(artifact, asked, 0, max_bytes)
            .await
            .map_err(store_error)?;
        Ok(ReadLinkedArtifact {
            name: listed.name.as_str().to_owned(),
            version: chosen.number,
            bytes,
        })
    }

    async fn link_asked_artifact(
        &self,
        conversation: &ConversationId,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<(), ChatPortError> {
        let service = self.clone();
        let conversation = conversation.clone();
        let caller = caller.clone();
        supervised(async move {
            service
                .link_asked_artifact_inner(&conversation, &caller, artifact)
                .await
        })
        .await
    }

    async fn thread_held(
        &self,
        conversation: &ConversationId,
        artifact: ArtifactId,
        thread: &str,
    ) -> Result<bool, ChatPortError> {
        self.thread_held_inner(conversation, artifact, thread).await
    }

    async fn artifact_version_numbers(
        &self,
        conversation: &ConversationId,
        caller: &ChatCaller,
        artifact: ArtifactId,
    ) -> Result<Vec<u32>, ChatPortError> {
        let listed = self
            .artifact_versions(
                &ArtifactReach::Chat(conversation.clone(), CommentReader::AdmittedByGrant),
                caller,
                &artifact,
            )
            .await?;
        Ok(listed.versions.into_iter().map(|v| v.number).collect())
    }

    async fn revise_preflight(
        &self,
        ask: &ChatRevise,
    ) -> Result<ChatRevisePreflight, ChatPortError> {
        self.revise_preflight_inner(ask).await
    }

    async fn revise_artifact(
        &self,
        ask: ChatRevise,
        read_bytes: ReadHeldBytes,
    ) -> Result<ChatWritten, ChatPortError> {
        self.revise_artifact_inner(ask, read_bytes).await
    }

    async fn save_app_artifact(
        &self,
        save: ChatAppArtifactSave,
    ) -> Result<ChatWritten, ChatPortError> {
        self.save_app_artifact_inner(save).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_session_view::view::{
        ConversationMessage, ConversationMessageStatus, ConversationPart,
    };

    fn sample_message(execution_id: &str, parts: Vec<ConversationPart>) -> ConversationMessage {
        ConversationMessage {
            authentication_required: None,
            required_work_failed: None,
            parts,
            starts_at: None,
            steering_offset: None,
            event_count: 0,
            retained_text: 0,
            execution_id: execution_id.into(),
            turn: 1,
            user_text: "hello".into(),
            retried: None,
            resumed_from: None,
            resume_attempt: None,
            retry_owed: None,
            not_sent: None,
            retry_at_ms: None,
            attachments: Vec::new(),
            files: Vec::new(),
            uploads: Vec::new(),
            artifact: None,
            person_words: Vec::new(),
            app: None,
            agent: None,
            plugin: None,
            steering_target: None,
            status: ConversationMessageStatus::Completed,
            error: None,
            usage_limit: None,
            budget_exhausted: None,
            turn_facts: None,
            plan: None,
        }
    }

    fn sample_part(offset: usize, text: &str) -> ConversationPart {
        ConversationPart {
            message_id: None,
            offset,
            kind: "tool_result".into(),
            text: text.into(),
            tool_id: "tool-1".into(),
            notice_id: String::new(),
            notice_kind: String::new(),
            skipped: None,
        }
    }

    fn sample_artifact(id: &str, turn_id: Option<&str>) -> ConversationArtifact {
        ConversationArtifact {
            artifact_id: id.into(),
            version: 1,
            source: ConversationArtifactSource {
                kind: ConversationArtifactSourceKind::Lease,
                lease: Some("lease-1".into()),
                app: None,
            },
            actor: ConversationArtifactActor {
                kind: ConversationArtifactActorKind::Agent,
                person: "p1".into(),
                surface: "desktop".into(),
                person_name: None,
                execution_id: turn_id.map(str::to_owned),
            },
            recorded_at: 1000,
            execution_id: turn_id.map(str::to_owned),
            turn_offset: None,
            name: "report.md".into(),
            title: None,
            digest: "sha256:00".into(),
            mime_type: "text/markdown".into(),
            size: 10,
            comment_id: None,
        }
    }

    #[test]
    fn place_artifacts_sets_turn_offset_from_matching_part_across_steering() {
        let mut steering = sample_message("turn-2", Vec::new());
        steering.steering_target = Some("turn-1".into());
        steering.steering_offset = Some(3);
        let main = sample_message(
            "turn-1",
            vec![
                sample_part(0, "thinking"),
                sample_part(2, r#"{"artifactId":"art-before-steer"}"#),
                sample_part(5, r#"{"artifactId":"art-after-steer"}"#),
            ],
        );
        let mut artifacts = vec![
            sample_artifact("art-before-steer", Some("turn-1")),
            sample_artifact("art-after-steer", Some("turn-1")),
            sample_artifact("art-unmatched", Some("turn-1")),
            sample_artifact("art-person", None),
        ];
        place_artifacts(&[main, steering], &mut artifacts);
        assert_eq!(artifacts[0].turn_offset, Some(2));
        assert_eq!(artifacts[1].turn_offset, Some(5));
        assert_eq!(artifacts[2].turn_offset, None);
        assert_eq!(artifacts[3].turn_offset, None);
    }
}
