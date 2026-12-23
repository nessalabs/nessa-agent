use super::super::{ConversationCaller, ConversationService};
use super::artifact_readers::ArtifactAdmission;
use super::artifacts::store_error;
use crate::application::{AgentToolSource, ConversationError};
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use nessa_artifacts::application::{Artifact, WriteRequest, Written};
use nessa_artifacts::domain::CommentId;
use nessa_conversation_core::ConversationId;
use nessa_docs::application::{LiveDocs, NewText, Save};
use nessa_docs::domain::{
    Author, AuthorKind, DocId, DocRefusal, NoRoom, PersonId, Request, RequestId, ThreadId,
};
use nessa_docs_core::admission::is_live_document;
use nessa_docs_core::edits::EditRefusal;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

#[derive(Debug)]
pub(in crate::application::service) enum SaveError {
    Edit(EditRefusal),
    TooLarge,
    Service(ConversationError),
}

impl From<ConversationError> for SaveError {
    fn from(error: ConversationError) -> Self {
        Self::Service(error)
    }
}

impl From<DocRefusal> for SaveError {
    fn from(refusal: DocRefusal) -> Self {
        Self::Service(match refusal {
            DocRefusal::Edit(refusal) => return Self::Edit(refusal),
            DocRefusal::TooLarge => return Self::TooLarge,
            DocRefusal::NotFound => ConversationError::ArtifactNotFound,
            DocRefusal::NotADocument => ConversationError::NotADocument,
            DocRefusal::Stale => ConversationError::StaleVersion,
            DocRefusal::ThreadGone => ConversationError::CommentTargetGone,
            DocRefusal::RequestConflict => ConversationError::IdempotencyConflict,
            DocRefusal::ReplaceRequired => ConversationError::ReplaceRequired,
            DocRefusal::NoRoom(NoRoom::Versions) => ConversationError::VersionCap,
            DocRefusal::NoRoom(NoRoom::Storage) => ConversationError::Quota,
            DocRefusal::ReadOnly
            | DocRefusal::MissingChanges
            | DocRefusal::InvalidChange
            | DocRefusal::Full
            | DocRefusal::Ended
            | DocRefusal::SavedWithoutVersion
            | DocRefusal::Unavailable => ConversationError::Unavailable,
        })
    }
}

impl From<SaveError> for ConversationError {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::Edit(_) | SaveError::TooLarge => Self::InvalidInput,
            SaveError::Service(error) => error,
        }
    }
}

#[must_use]
pub(in crate::application::service) struct Taken(Result<u64, DocRefusal>);

pub(in crate::application::service) fn is_live(media_type: &MediaType) -> bool {
    is_live_document(media_type.as_str())
}

pub(in crate::application::service) fn whole_text(
    content: Vec<u8>,
) -> Result<String, ConversationError> {
    String::from_utf8(content).map_err(|_| ConversationError::NotADocument)
}

pub(in crate::application::service) fn live_request(request: &WriteRequest) -> Request {
    Request {
        id: RequestId::new(format!("{:x}", Sha256::digest(request.id()))),
        ask: request.ask().to_string(),
    }
}

pub(in crate::application::service) fn person_author(actor: &ActionContext) -> Author {
    Author {
        kind: AuthorKind::Person,
        person: PersonId::new(actor.principal_id()),
        surface: actor.surface_id().into(),
    }
}

pub(in crate::application::service) fn agent_author(
    source: &AgentToolSource,
    actor: &ActionContext,
) -> Author {
    Author {
        kind: AuthorKind::Agent {
            lease: source.lease.as_str().into(),
            turn: Some(source.execution.as_str().into()),
        },
        ..person_author(actor)
    }
}

pub(in crate::application::service) fn thread_id(thread: CommentId) -> ThreadId {
    ThreadId::new(thread.to_string())
}

fn doc_id(artifact: ArtifactId) -> DocId {
    DocId::new(artifact.to_string())
}

impl ConversationService {
    pub fn bind_live_docs(&self, docs: Arc<LiveDocs>) {
        let _ = self.inner.publishing.live_docs.set(docs);
    }

    pub fn live_docs(&self) -> Option<&Arc<LiveDocs>> {
        self.inner.publishing.live_docs.get()
    }

    pub(in crate::application::service) async fn saved_live(
        &self,
        artifact: &Artifact,
        author: &Author,
        request: &Request,
    ) -> Result<Option<Written>, ConversationError> {
        let doc = doc_id(artifact.id);
        let answered = self.docs()?.answered(&doc, &author.person, request).await;
        let version = answered.map_err(SaveError::from)?;
        Ok(version.map(|version| Written {
            id: artifact.id,
            version,
            change: artifact.change,
            added: false,
        }))
    }

    pub async fn saved_document(
        &self,
        caller: &ConversationCaller,
        artifact: &Artifact,
        request: &WriteRequest,
    ) -> Result<Option<Written>, ConversationError> {
        let author = person_author(&caller.actor()?);
        if !is_live(artifact.newest.file.media_type()) {
            return Ok(None);
        }
        self.saved_live(artifact, &author, &live_request(request))
            .await
    }

    pub async fn replace_document(
        &self,
        caller: &ConversationCaller,
        artifact: &Artifact,
        _admitted: &ArtifactAdmission,
        request: &WriteRequest,
        base: u32,
        content: Vec<u8>,
    ) -> Result<u32, ConversationError> {
        let save = Save {
            author: person_author(&caller.actor()?),
            request: live_request(request),
            new: NewText::Replacement {
                base,
                text: whole_text(content)?,
            },
            thread: None,
        };
        let saved = self.docs()?.save(&doc_id(artifact.id), &save).await;
        Ok(saved.map_err(SaveError::from)?)
    }

    pub(in crate::application::service) async fn ready_live(
        &self,
        artifact: &Artifact,
    ) -> Result<(), SaveError> {
        Ok(self.docs()?.make_ready(&doc_id(artifact.id)).await?)
    }

    pub(in crate::application::service) async fn take_live(
        &self,
        chat: &ConversationId,
        artifact: &Artifact,
        save: &Save,
    ) -> Result<Taken, ConversationError> {
        self.linked_artifact(chat, artifact.id).await?;
        let taken = self.docs()?.take(&doc_id(artifact.id), save).await;
        Ok(Taken(taken))
    }

    pub(in crate::application::service) async fn finish_live(
        &self,
        artifact: &Artifact,
        save: &Save,
        taken: Taken,
    ) -> Result<Written, SaveError> {
        let version = self
            .docs()?
            .finish(&doc_id(artifact.id), save, taken.0)
            .await?;
        let now = self.artifacts()?.artifact(artifact.id).await;
        let now = now
            .map_err(store_error)
            .and_then(|now| now.ok_or(ConversationError::ArtifactNotFound))
            .map_err(ConversationError::once_it_happened)?;
        Ok(Written {
            id: artifact.id,
            version,
            change: now.change,
            added: version > artifact.newest.number,
        })
    }

    fn docs(&self) -> Result<&Arc<LiveDocs>, ConversationError> {
        self.live_docs().ok_or(ConversationError::MethodUnavailable)
    }

    pub async fn run_live_versions(&self) {
        let Some(docs) = self.live_docs() else {
            return;
        };
        let mut made = docs.versions_made();
        loop {
            let made = tokio::select! {
                made = made.recv() => made,
                () = self.retired() => return,
            };
            match made {
                Ok(doc) => {
                    if let Ok(artifact) = ArtifactId::parse(doc.as_str()) {
                        self.artifacts_changed(artifact).await;
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    tracing::info!(
                        missed,
                        "new document versions were missed; their chats refresh on their next change"
                    );
                }
                Err(RecvError::Closed) => return,
            }
        }
    }
}
