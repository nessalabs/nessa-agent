use crate::artifact_readers::ArtifactAdmission;
use crate::artifacts::{store_error, ChatAgentSource};
use crate::ChatArtifacts;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use nessa_artifacts::application::{Artifact, WriteRequest, Written};
use nessa_artifacts::domain::CommentId;
use nessa_chat_ports::{ChatCaller, ChatPortError};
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
pub(crate) enum SaveError {
    Edit(EditRefusal),
    TooLarge,
    Port(ChatPortError),
}

impl From<ChatPortError> for SaveError {
    fn from(error: ChatPortError) -> Self {
        Self::Port(error)
    }
}

impl From<DocRefusal> for SaveError {
    fn from(refusal: DocRefusal) -> Self {
        Self::Port(match refusal {
            DocRefusal::Edit(refusal) => return Self::Edit(refusal),
            DocRefusal::TooLarge => return Self::TooLarge,
            DocRefusal::NotFound => ChatPortError::ArtifactNotFound,
            DocRefusal::NotADocument => ChatPortError::NotADocument,
            DocRefusal::Stale => ChatPortError::StaleVersion,
            DocRefusal::ThreadGone => ChatPortError::CommentTargetGone,
            DocRefusal::RequestConflict => ChatPortError::IdempotencyConflict,
            DocRefusal::ReplaceRequired => ChatPortError::ReplaceRequired,
            DocRefusal::NoRoom(NoRoom::Versions) => ChatPortError::VersionCap,
            DocRefusal::NoRoom(NoRoom::Storage) => ChatPortError::Quota,
            DocRefusal::ReadOnly
            | DocRefusal::MissingChanges
            | DocRefusal::InvalidChange
            | DocRefusal::Full
            | DocRefusal::Ended
            | DocRefusal::SavedWithoutVersion
            | DocRefusal::Unavailable => ChatPortError::Unavailable,
        })
    }
}

impl From<SaveError> for ChatPortError {
    fn from(error: SaveError) -> Self {
        match error {
            SaveError::Edit(_) | SaveError::TooLarge => Self::InvalidInput,
            SaveError::Port(error) => error,
        }
    }
}

#[must_use]
pub(crate) struct Taken(Result<u64, DocRefusal>);

pub(crate) fn is_live(media_type: &MediaType) -> bool {
    is_live_document(media_type.as_str())
}

pub(crate) fn whole_text(content: Vec<u8>) -> Result<String, ChatPortError> {
    String::from_utf8(content).map_err(|_| ChatPortError::NotADocument)
}

pub(crate) fn live_request(request: &WriteRequest) -> Request {
    Request {
        id: RequestId::new(format!("{:x}", Sha256::digest(request.id()))),
        ask: request.ask().to_string(),
    }
}

pub(crate) fn person_author(actor: &ActionContext) -> Author {
    Author {
        kind: AuthorKind::Person,
        person: PersonId::new(actor.principal_id()),
        surface: actor.surface_id().into(),
    }
}

pub(crate) fn agent_author(source: &ChatAgentSource, actor: &ActionContext) -> Author {
    Author {
        kind: AuthorKind::Agent {
            lease: source.lease.as_str().into(),
            turn: Some(source.execution.as_str().into()),
        },
        ..person_author(actor)
    }
}

pub(crate) fn thread_id(thread: CommentId) -> ThreadId {
    ThreadId::new(thread.to_string())
}

fn doc_id(artifact: ArtifactId) -> DocId {
    DocId::new(artifact.to_string())
}

impl ChatArtifacts {
    pub(crate) async fn saved_live(
        &self,
        artifact: &Artifact,
        author: &Author,
        request: &Request,
    ) -> Result<Option<Written>, ChatPortError> {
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
        caller: &ChatCaller,
        artifact: &Artifact,
        request: &WriteRequest,
    ) -> Result<Option<Written>, ChatPortError> {
        let author = person_author(&caller.actor()?);
        if !is_live(artifact.newest.file.media_type()) {
            return Ok(None);
        }
        self.saved_live(artifact, &author, &live_request(request))
            .await
    }

    pub async fn replace_document(
        &self,
        caller: &ChatCaller,
        artifact: &Artifact,
        _admitted: &ArtifactAdmission,
        request: &WriteRequest,
        base: u32,
        content: Vec<u8>,
    ) -> Result<u32, ChatPortError> {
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

    pub(crate) async fn ready_live(&self, artifact: &Artifact) -> Result<(), SaveError> {
        Ok(self.docs()?.make_ready(&doc_id(artifact.id)).await?)
    }

    pub(crate) async fn take_live(
        &self,
        chat: &ConversationId,
        artifact: &Artifact,
        save: &Save,
    ) -> Result<Taken, ChatPortError> {
        self.linked_artifact(chat, artifact.id).await?;
        let taken = self.docs()?.take(&doc_id(artifact.id), save).await;
        Ok(Taken(taken))
    }

    pub(crate) async fn finish_live(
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
            .and_then(|now| now.ok_or(ChatPortError::ArtifactNotFound))
            .map_err(ChatPortError::once_it_happened)?;
        Ok(Written {
            id: artifact.id,
            version,
            change: now.change,
            added: version > artifact.newest.number,
        })
    }

    fn docs(&self) -> Result<&Arc<LiveDocs>, ChatPortError> {
        self.live_docs().ok_or(ChatPortError::MethodUnavailable)
    }

    pub async fn run_live_versions(&self) {
        let Some(docs) = self.live_docs() else {
            return;
        };
        let mut made = docs.versions_made();
        loop {
            let made = tokio::select! {
                made = made.recv() => made,
                () = self.facts().retired() => return,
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
