use super::artifacts::store_error;
use super::{load_conversation, supervised, ConversationService};
use crate::application::{AccessAction, AgentToolSource, ConversationCaller, ConversationError};
use nessa_artifacts::{
    application::{Artifact, ArtifactVersion, CommentWrite},
    domain::{
        anchor_admitted, anchorable, fill_reply_page, fill_thread_page, outdated, CommentAnchor,
        CommentAuthorKind, CommentChange, CommentId, CommentText, CommentThread, ReplyPage,
        VersionText,
    },
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, LeaseWrite},
};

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

struct CommentingAgent {
    lease: LeaseWrite,
    execution: String,
}

fn fresh_id() -> Result<CommentId, ConversationError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| ConversationError::Unavailable)?;
    Ok(CommentId::from_bytes(bytes))
}

impl ConversationService {
    pub(super) async fn thread_held(
        &self,
        id: &ConversationId,
        artifact: &ArtifactId,
        thread: &str,
    ) -> Result<bool, ConversationError> {
        let thread = CommentId::parse(thread).map_err(|_| ConversationError::InvalidInput)?;
        match self.linked_artifact(id, *artifact).await {
            Ok(_) => self
                .artifacts()?
                .holds_thread(*artifact, thread)
                .await
                .map_err(store_error),
            Err(ConversationError::ArtifactNotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    async fn commented(
        &self,
        id: &ConversationId,
        access: &ConversationCaller,
        reader: CommentReader,
        action: AccessAction,
        artifact: ArtifactId,
    ) -> Result<Artifact, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if reader == CommentReader::Checked {
            self.access()
                .admit_to(action, &record, &access.organization_id, access.answerer())?;
        }
        self.linked_artifact(id, artifact).await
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
        let store = self.artifacts()?;
        let _admission = self.admit().await?;
        self.commented(&id, &access, reader, AccessAction::ArtifactRead, artifact)
            .await?;
        let read = store
            .comments(artifact, after.unwrap_or(0))
            .await
            .map_err(store_error)?;
        let page = fill_thread_page(read.threads, read.more);
        Ok(ArtifactCommentsView {
            threads: self.shown(artifact, read.newest, page.threads).await?,
            next: page.next,
            change: read.change,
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
        let store = self.artifacts()?;
        let _admission = self.admit().await?;
        self.commented(&id, &access, reader, AccessAction::ArtifactRead, artifact)
            .await?;
        let read = store
            .replies(artifact, thread, before)
            .await
            .map_err(store_error)?;
        Ok(ArtifactRepliesView {
            page: fill_reply_page(read.newest_first, read.more),
            change: read.change,
        })
    }

    pub async fn write_artifact_comment(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: ConversationCaller,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, ConversationError> {
        let by = actor.actor()?;
        self.write_comment(id, access, (by, None), artifact, ask)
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
        let by = ActionContext::new(
            source.asked_of().as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        let actor = Self::agent_actor(source).map_err(|_| ConversationError::InvalidInput)?;
        let agent = CommentingAgent {
            lease: Self::lease_write(source, actor),
            execution: source.execution().to_owned(),
        };
        self.write_comment(
            source.conversation().clone(),
            caller,
            (by, Some(agent)),
            artifact,
            CommentAsk::Reply { thread, text },
        )
        .await
    }

    async fn write_comment(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        writer: (ActionContext, Option<CommentingAgent>),
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<Option<CommentAnswer>, ConversationError> {
        let service = self.clone();
        supervised(async move {
            service
                .write_admitted_comment(id, access, writer, artifact, ask)
                .await
        })
        .await
    }

    async fn write_admitted_comment(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        (by, agent): (ActionContext, Option<CommentingAgent>),
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<Option<CommentAnswer>, ConversationError> {
        let store = self.artifacts()?;
        let _admission = self.admit().await?;
        let listed = self
            .commented(
                &id,
                &access,
                CommentReader::Checked,
                AccessAction::ArtifactComment,
                artifact,
            )
            .await?;
        let change = match ask {
            CommentAsk::Thread {
                version,
                anchor,
                text,
            } => {
                if version == 0 || version > listed.newest.number {
                    return Err(ConversationError::InvalidInput);
                }
                if let Some(anchor) = &anchor {
                    let text = self.version_text(artifact, version).await?;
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
        let write = CommentWrite {
            artifact,
            by,
            written_by: match agent {
                Some(_) => CommentAuthorKind::Agent,
                None => CommentAuthorKind::Person,
            },
            execution: agent.as_ref().map(|agent| agent.execution.clone()),
            at_ms: self.inner.clock.unix_milliseconds(),
            change,
        };
        let written = match agent {
            None => store.comment(write).await,
            Some(CommentingAgent { lease, .. }) => {
                let live = self.live(&id).await.ok_or(ConversationError::Unavailable)?;
                let manager = live.agent.session_manager();
                let written = manager.while_lease_writes(&lease, store.comment(write));
                match written.await {
                    Ok(written) => written,
                    Err(_) => return Ok(None),
                }
            }
        }
        .map_err(|error| match store_error(error) {
            ConversationError::ArtifactNotFound => ConversationError::CommentTargetGone,
            error => error,
        })?;
        self.artifacts_changed(artifact).await;
        let thread = self
            .shown(artifact, written.newest, vec![written.thread])
            .await?
            .pop()
            .ok_or(ConversationError::Unavailable)?;
        Ok(Some(CommentAnswer {
            thread,
            change: written.change,
        }))
    }

    async fn shown(
        &self,
        artifact: ArtifactId,
        newest_version: u32,
        threads: Vec<CommentThread>,
    ) -> Result<Vec<ShownThread>, ConversationError> {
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
        let newest = self.version_text(artifact, newest_version).await?;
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

    async fn version_text(
        &self,
        artifact: ArtifactId,
        version: u32,
    ) -> Result<VersionText, ConversationError> {
        let store = self.artifacts()?;
        let versions = store.versions(artifact).await.map_err(store_error)?;
        let named: &ArtifactVersion = versions
            .iter()
            .find(|each| each.number == version)
            .ok_or(ConversationError::ArtifactNotFound)?;
        if !anchorable(named.file.media_type().as_str(), named.file.size()) {
            return Ok(VersionText::Unanchorable);
        }
        self.document_bytes(artifact, version)
            .await
            .map(VersionText::Text)
    }
}

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ConversationError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ConversationError::Unavailable)
}
