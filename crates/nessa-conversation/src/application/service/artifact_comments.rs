use super::{load_conversation, ConversationService, LiveConversation};
use crate::application::{
    AccessAction, AgentToolSource, ArtifactCommentStore, CommentStoreError, CommentWrite,
    ConversationCaller, ConversationError, HeldRange, HeldRangeError,
};
use crate::domain::{
    anchor_admitted, anchorable, artifact_change, fill_reply_page, fill_thread_page, outdated,
    CommentAnchor, CommentAuthor, CommentAuthorKind, CommentChange, CommentId, CommentRefusal,
    CommentText, CommentThread, ReplyPage, VersionText,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::StorageError;
use nessa_sdk::application::agent_execution::sessions::{
    ArtifactId, ArtifactRemoveError, ListedArtifact, PublishedFile, SessionManager,
};
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

const READ_CHUNK_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownThread {
    pub thread: CommentThread,
    pub outdated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactCommentsView {
    pub threads: Vec<ShownThread>,
    pub next: Option<u64>,
    pub change: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRepliesView {
    pub page: ReplyPage,
    pub change: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentReader {
    Checked,
    AdmittedByGrant,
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
        CommentStoreError::Conflict => ConversationError::IdempotencyConflict,
        CommentStoreError::Corrupt(detail) => {
            ConversationError::Storage(StorageError::Corrupt(detail))
        }
        CommentStoreError::Unavailable(_) | CommentStoreError::Deposed => {
            ConversationError::Unavailable
        }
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

    pub(super) fn comment_store(&self) -> Result<Arc<dyn ArtifactCommentStore>, ConversationError> {
        self.inner
            .artifact_comments
            .get()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)
    }

    pub(super) async fn thread_held(
        &self,
        id: &ConversationId,
        artifact: &ArtifactId,
        thread: &str,
    ) -> Result<bool, ConversationError> {
        let thread = CommentId::parse(thread).map_err(|_| ConversationError::InvalidInput)?;
        self.comment_store()?
            .holds_thread(id, artifact, thread)
            .await
            .map_err(|_| ConversationError::Unavailable)
    }

    pub async fn artifact_comments(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        reader: CommentReader,
        artifact: ArtifactId,
        after: Option<u64>,
    ) -> Result<ArtifactCommentsView, ConversationError> {
        access.actor()?;
        let store = self.comment_store()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if reader == CommentReader::Checked {
            self.access().admit_to(
                AccessAction::ArtifactRead,
                &record,
                &access.organization_id,
                access.answerer(),
            )?;
        }
        let owner = caller_owner(&record, &access)?;
        let (listed, read) = self
            .read_listed(&id, &owner, artifact, &store, move |store, id| async move {
                store.read(&id, &artifact, after).await
            })
            .await?;
        let change = artifact_change(listed.newest().version, read.changes);
        let page = fill_thread_page(read.threads, read.more);
        Ok(ArtifactCommentsView {
            threads: self.shown(&owner, &id, &listed, page.threads).await?,
            next: page.next,
            change,
        })
    }

    pub async fn artifact_replies(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        reader: CommentReader,
        artifact: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<ArtifactRepliesView, ConversationError> {
        access.actor()?;
        let store = self.comment_store()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if reader == CommentReader::Checked {
            self.access().admit_to(
                AccessAction::ArtifactRead,
                &record,
                &access.organization_id,
                access.answerer(),
            )?;
        }
        let owner = caller_owner(&record, &access)?;
        let (listed, read) = self
            .read_listed(&id, &owner, artifact, &store, move |store, id| async move {
                store.replies(&id, &artifact, thread, before).await
            })
            .await?;
        Ok(ArtifactRepliesView {
            page: fill_reply_page(read.newest_first, read.more),
            change: artifact_change(listed.newest().version, read.changes),
        })
    }

    async fn read_listed<T, F, Fut>(
        &self,
        id: &ConversationId,
        owner: &ConversationCaller,
        artifact: ArtifactId,
        store: &Arc<dyn ArtifactCommentStore>,
        read: F,
    ) -> Result<(ListedArtifact, T), ConversationError>
    where
        F: Fn(Arc<dyn ArtifactCommentStore>, ConversationId) -> Fut,
        Fut: Future<Output = Result<T, CommentStoreError>>,
    {
        if self.live(id).await.is_none() {
            let listed = ListedArtifact::among(&self.committed_artifacts(id).await?, &artifact)
                .ok_or(ConversationError::ArtifactNotFound)?;
            let answer = read(store.clone(), id.clone()).await.map_err(store_error)?;
            let again = ListedArtifact::among(&self.committed_artifacts(id).await?, &artifact);
            if self.live(id).await.is_none() && again.as_ref() == Some(&listed) {
                return Ok((listed, answer));
            }
        }
        let live = match self.live(id).await {
            Some(live) => live,
            None => self.resolve(id, owner).await?,
        };
        let store = store.clone();
        let reading = id.clone();
        live.agent
            .session_manager()
            .with_listed_artifact(&artifact, |listed| async move {
                let listed = listed.ok_or(ConversationError::ArtifactNotFound)?;
                let answer = read(store, reading).await.map_err(store_error)?;
                Ok::<_, ConversationError>((listed, answer))
            })
            .await
            .map_err(not_loaded)?
    }

    pub async fn write_artifact_comment(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: ConversationCaller,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, ConversationError> {
        let author = match self.writing_app(&actor)? {
            Some(app) => CommentAuthor::for_app(app.acts_for.as_str(), &app.app),
            None => CommentAuthor {
                kind: CommentAuthorKind::Person,
                person: actor.principal_id.as_str().to_owned(),
                surface: actor.surface_id.clone(),
                execution: None,
            },
        };
        self.write_comment(id, access, actor, (author, None), artifact, ask)
            .await?
            .ok_or(ConversationError::Unavailable)
    }

    pub async fn agent_reply_to_artifact_comment(
        &self,
        source: &AgentToolSource,
        artifact: ArtifactId,
        thread: CommentId,
        text: CommentText,
    ) -> Result<Option<CommentAnswer>, ConversationError> {
        let caller = source.caller();
        let author = CommentAuthor {
            kind: CommentAuthorKind::Agent,
            person: source.asked_of().as_str().to_owned(),
            surface: caller.surface_id.clone(),
            execution: Some(source.execution().to_owned()),
        };
        self.write_comment(
            source.conversation().clone(),
            caller.clone(),
            caller,
            (author, Some(&source.lease)),
            artifact,
            CommentAsk::Reply { thread, text },
        )
        .await
    }

    async fn write_comment(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: ConversationCaller,
        (author, lease): (CommentAuthor, Option<&LeaseId>),
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<Option<CommentAnswer>, ConversationError> {
        let action = actor.actor()?;
        let store = self.comment_store()?;
        let _admission = self.admit().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit_to(
            AccessAction::ArtifactComment,
            &record,
            &access.organization_id,
            access.answerer(),
        )?;
        let owner = caller_owner(&record, &access)?;
        let live = self.resolve(&id, &Self::opener(&record, &access)?).await?;
        self.remove_owed_artifact_comments(&id, &live).await;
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
                    let text = self.version_text(&owner, &id, &named.file).await?;
                    let anchor = anchor.clone();
                    if !off_the_runtime(move || anchor_admitted(&anchor, &text)).await? {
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
        self.access().admit_to(
            AccessAction::ArtifactComment,
            &record,
            &access.organization_id,
            access.answerer(),
        )?;
        let write = CommentWrite {
            conversation: id.clone(),
            artifact,
            principal: actor.principal_id.as_str().to_owned(),
            request: action.request_id().to_owned(),
            author,
            at_ms: self.inner.clock.unix_milliseconds(),
            change,
        };
        let work = |listed: Option<ListedArtifact>| async move {
            let listed = listed.ok_or(ConversationError::CommentTargetGone)?;
            if let CommentChange::Thread { version, .. } = &write.change {
                listed
                    .version(*version)
                    .ok_or(ConversationError::CommentTargetGone)?;
            }
            let written = store.write(write).await.map_err(store_error)?;
            Ok::<_, ConversationError>((listed, written))
        };
        let (listed, written) = match lease {
            None => manager
                .with_listed_artifact(&artifact, work)
                .await
                .map_err(not_loaded)??,
            Some(lease) => match manager
                .with_listed_artifact_under(&artifact, lease, work)
                .await
                .map_err(not_loaded)?
            {
                Some(written) => written?,
                None => return Ok(None),
            },
        };
        self.inner.live_changes.publish(&id);
        let change = artifact_change(listed.newest().version, written.changes);
        let thread = self
            .shown(&owner, &id, &listed, vec![written.thread])
            .await?
            .pop()
            .ok_or(ConversationError::Unavailable)?;
        Ok(Some(CommentAnswer { thread, change }))
    }

    async fn shown(
        &self,
        owner: &ConversationCaller,
        id: &ConversationId,
        listed: &ListedArtifact,
        threads: Vec<CommentThread>,
    ) -> Result<Vec<ShownThread>, ConversationError> {
        let newest_version = listed.newest().version;
        let anchored_earlier = threads
            .iter()
            .any(|thread| thread.anchor.is_some() && thread.version != newest_version);
        if !anchored_earlier {
            return Ok(threads
                .into_iter()
                .map(|thread| ShownThread {
                    thread,
                    outdated: false,
                })
                .collect());
        }
        let newest = self.version_text(owner, id, &listed.newest().file).await?;
        off_the_runtime(move || {
            threads
                .into_iter()
                .map(|thread| ShownThread {
                    outdated: outdated(&thread, newest_version, &newest),
                    thread,
                })
                .collect()
        })
        .await
    }

    pub async fn artifact_comment_changes(
        &self,
        id: &ConversationId,
    ) -> Result<HashMap<ArtifactId, u64>, ConversationError> {
        match self.inner.artifact_comments.get() {
            None => Ok(HashMap::new()),
            Some(store) => store.change_counts(id).await.map_err(store_error),
        }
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

    async fn version_text(
        &self,
        owner: &ConversationCaller,
        id: &ConversationId,
        file: &PublishedFile,
    ) -> Result<VersionText, ConversationError> {
        if !anchorable(file.media_type().as_str(), file.size()) {
            return Ok(VersionText::Unanchorable);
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
        Ok(VersionText::Text(bytes))
    }
}

fn caller_owner(
    record: &crate::domain::Conversation,
    caller: &ConversationCaller,
) -> Result<ConversationCaller, ConversationError> {
    ConversationCaller::owner_of(record, &caller.surface_id, &caller.action_id)
}

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ConversationError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ConversationError::Unavailable)
}
