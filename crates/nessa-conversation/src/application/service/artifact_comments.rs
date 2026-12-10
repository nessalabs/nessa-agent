use super::{load_conversation, ConversationService, LiveConversation};
use crate::application::{
    AccessAction, ArtifactCommentStore, CommentStoreError, CommentWrite, ConversationCaller,
    ConversationError, HeldRange, HeldRangeError,
};
use crate::domain::{
    artifact_change, CommentAnchor, CommentAuthor, CommentAuthorKind, CommentChange, CommentId,
    CommentRefusal, CommentText, CommentThread,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactId, ArtifactRemoveError, ListedArtifact, PublishedFile, SessionManager,
};
use std::sync::Arc;

const READ_CHUNK_BYTES: usize = 256 * 1024;
const ANCHOR_READ_BYTES: u64 = 16 * 1024 * 1024;
const DOCUMENT: &str = "text/markdown";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownThread {
    pub thread: CommentThread,
    pub outdated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactCommentsView {
    pub threads: Vec<ShownThread>,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentAsk {
    Thread {
        version: u32,
        anchor: Option<CommentAnchor>,
        text: CommentText,
    },
    Reply {
        thread: CommentId,
        text: CommentText,
    },
    Resolve {
        thread: CommentId,
        resolved: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAnswer {
    pub thread: ShownThread,
    pub change: u64,
}

fn store_error(error: CommentStoreError) -> ConversationError {
    match error {
        CommentStoreError::Refused(CommentRefusal::ThreadsFull | CommentRefusal::RepliesFull) => {
            ConversationError::CommentsFull
        }
        CommentStoreError::Refused(CommentRefusal::RateLimited) => {
            ConversationError::CommentRateLimited
        }
        CommentStoreError::Refused(CommentRefusal::ThreadGone) | CommentStoreError::ChatGone => {
            ConversationError::CommentTargetGone
        }
        CommentStoreError::Corrupt(_)
        | CommentStoreError::Unavailable(_)
        | CommentStoreError::Deposed => ConversationError::Unavailable,
    }
}

fn not_loaded<E>(_: ArtifactRemoveError<E>) -> ConversationError {
    ConversationError::Unavailable
}

fn fresh_id() -> Result<CommentId, ConversationError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| ConversationError::Unavailable)?;
    Ok(CommentId::from_bytes(bytes))
}

impl ConversationService {
    pub fn bind_artifact_comments(&self, store: Arc<dyn ArtifactCommentStore>) {
        let _ = self.inner.artifact_comments.set(store);
    }

    fn comment_store(&self) -> Result<Arc<dyn ArtifactCommentStore>, ConversationError> {
        self.inner
            .artifact_comments
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)
    }

    pub async fn artifact_comments(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifact: ArtifactId,
    ) -> Result<ArtifactCommentsView, ConversationError> {
        caller.actor()?;
        let store = self.comment_store()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactRead,
            &record,
            &caller.organization_id,
            &caller.principal_id,
        )?;
        let owner = ConversationCaller::owner_of(&record, &caller.surface_id, &caller.action_id)?;
        let live = self.resolve(&id, &owner).await?;
        let manager = live.agent.session_manager();
        let reading = id.clone();
        let (listed, read) = manager
            .with_listed_artifact(&artifact, |listed| async move {
                match listed {
                    None => Err(ConversationError::ArtifactNotFound),
                    Some(listed) => {
                        let read = store.read(&reading, &artifact).await.map_err(store_error)?;
                        Ok::<_, ConversationError>((listed, read))
                    }
                }
            })
            .await
            .map_err(not_loaded)??;
        let newest = self
            .newest_text(&owner, &id, &listed)
            .await
            .unwrap_or_default();
        let threads = read
            .threads
            .into_iter()
            .map(|thread| shown(thread, &listed, newest.as_deref()))
            .collect();
        Ok(ArtifactCommentsView {
            threads,
            change: artifact_change(listed.newest().version, read.changes),
        })
    }

    pub async fn write_artifact_comment(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, ConversationError> {
        let actor = caller.actor()?;
        let store = self.comment_store()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let author = caller.answerer().clone();
        self.access().admit_to(
            AccessAction::ArtifactComment,
            &record,
            &caller.organization_id,
            &author,
        )?;
        let live = self.resolve(&id, &caller).await?;
        let manager = live.agent.session_manager();
        let listed = Self::listed(manager, &artifact).await?;
        let change = match ask {
            CommentAsk::Thread {
                version,
                anchor,
                text,
            } => {
                let named = listed
                    .version(version)
                    .ok_or(ConversationError::InvalidInput)?;
                if let Some(anchor) = &anchor {
                    if named.file.media_type().as_str() != DOCUMENT {
                        return Err(ConversationError::InvalidInput);
                    }
                    let text = self
                        .whole_text(&caller_owner(&record, &caller)?, &id, &named.file)
                        .await?
                        .ok_or(ConversationError::InvalidInput)?;
                    if !anchor.taken_from(&text) {
                        return Err(ConversationError::InvalidInput);
                    }
                }
                CommentChange::Thread {
                    id: fresh_id()?,
                    version,
                    anchor,
                    text,
                }
            }
            CommentAsk::Reply { thread, text } => CommentChange::Reply {
                thread,
                id: fresh_id()?,
                text,
            },
            CommentAsk::Resolve { thread, resolved } => CommentChange::Resolve { thread, resolved },
        };
        let write = CommentWrite {
            conversation: id.clone(),
            artifact,
            principal: author.as_str().to_owned(),
            request: actor.request_id().to_owned(),
            author: CommentAuthor {
                kind: CommentAuthorKind::Person,
                person: author.as_str().to_owned(),
                surface: caller.surface_id.clone(),
                execution: None,
            },
            at_ms: self.inner.clock.unix_milliseconds(),
            change,
        };
        let (listed, written) = manager
            .with_listed_artifact(&artifact, |listed| async move {
                let listed = listed.ok_or(ConversationError::CommentTargetGone)?;
                if let CommentChange::Thread { version, .. } = &write.change {
                    listed
                        .version(*version)
                        .ok_or(ConversationError::CommentTargetGone)?;
                }
                let written = store.write(write).await.map_err(store_error)?;
                Ok::<_, ConversationError>((listed, written))
            })
            .await
            .map_err(not_loaded)??;
        self.inner.live_changes.publish(&id);
        let newest = self
            .newest_text(&caller_owner(&record, &caller)?, &id, &listed)
            .await
            .unwrap_or_default();
        Ok(CommentAnswer {
            thread: shown(written.thread, &listed, newest.as_deref()),
            change: artifact_change(listed.newest().version, written.changes),
        })
    }

    pub(super) async fn remove_owed_artifact_comments(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
    ) {
        let store = self.inner.artifact_comments.get().cloned();
        let removed = live
            .agent
            .session_manager()
            .remove_owed_comments(|artifact| {
                let store = store.clone();
                let id = id.clone();
                async move {
                    match store {
                        Some(store) => store.remove_artifact(&id, &artifact).await,
                        None => Ok(()),
                    }
                }
            })
            .await;
        if let Err(error) = removed {
            let error = match error {
                ArtifactRemoveError::NotLoaded => "not loaded".to_owned(),
                ArtifactRemoveError::Storage(error) => error.to_string(),
                ArtifactRemoveError::Release(error) => format!("{error:?}"),
            };
            tracing::warn!(conversation_id = %id, %error, "removed artifacts' comments stay owed");
        }
    }

    pub(super) async fn erase_artifact_comments(
        &self,
        id: &ConversationId,
    ) -> Result<(), ConversationError> {
        let Some(store) = self.inner.artifact_comments.get() else {
            return Ok(());
        };
        store
            .erase_conversation(id, self.inner.clock.unix_milliseconds())
            .await
            .map_err(store_error)
    }

    async fn listed(
        manager: &SessionManager,
        artifact: &ArtifactId,
    ) -> Result<ListedArtifact, ConversationError> {
        manager
            .with_listed_artifact(artifact, |listed| async { listed })
            .await
            .map_err(not_loaded)?
            .ok_or(ConversationError::ArtifactNotFound)
    }

    async fn newest_text(
        &self,
        owner: &ConversationCaller,
        id: &ConversationId,
        listed: &ListedArtifact,
    ) -> Result<Option<Vec<u8>>, ConversationError> {
        let newest = listed.newest();
        if newest.file.media_type().as_str() != DOCUMENT {
            return Ok(None);
        }
        self.whole_text(owner, id, &newest.file).await
    }

    async fn whole_text(
        &self,
        owner: &ConversationCaller,
        id: &ConversationId,
        file: &PublishedFile,
    ) -> Result<Option<Vec<u8>>, ConversationError> {
        if file.size() > ANCHOR_READ_BYTES {
            return Ok(None);
        }
        let attachments = self
            .inner
            .attachments
            .clone()
            .ok_or(ConversationError::Unavailable)?;
        let mut bytes = Vec::new();
        while (bytes.len() as u64) < file.size() {
            let chunk = attachments
                .read_held(HeldRange {
                    organization_id: owner.organization_id.clone(),
                    principal_id: owner.principal_id.as_str().to_owned(),
                    conversation_id: id.clone(),
                    file: file.clone(),
                    offset: bytes.len() as u64,
                    max_bytes: READ_CHUNK_BYTES,
                })
                .await
                .map_err(|error| match error {
                    HeldRangeError::NotHeld => ConversationError::ArtifactNotFound,
                    HeldRangeError::Busy | HeldRangeError::Unavailable => {
                        ConversationError::Unavailable
                    }
                })?;
            if chunk.is_empty() {
                return Err(ConversationError::Unavailable);
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Some(bytes))
    }
}

fn caller_owner(
    record: &crate::domain::Conversation,
    caller: &ConversationCaller,
) -> Result<ConversationCaller, ConversationError> {
    ConversationCaller::owner_of(record, &caller.surface_id, &caller.action_id)
}

fn shown(thread: CommentThread, listed: &ListedArtifact, newest: Option<&[u8]>) -> ShownThread {
    let outdated = match (&thread.anchor, newest) {
        (None, _) => false,
        (Some(_), _) if thread.version == listed.newest().version => false,
        (Some(anchor), Some(text)) => !anchor.found_in(text),
        (Some(_), None) => true,
    };
    ShownThread { thread, outdated }
}
