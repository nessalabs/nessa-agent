use crate::artifact_readers::ArtifactReach;
use crate::artifacts::{app_request, store_error, ChatAgentSource};
use crate::{run_under_lease, supervised, ChatArtifacts};
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, LeaseWrite},
};
use nessa_artifacts::{
    application::CommentWrite,
    domain::{
        anchor_admitted, anchorable, fill_reply_page, fill_thread_page, outdated, CommentAnchor,
        CommentAuthorKind, CommentChange, CommentId, CommentText, CommentThread, ReplyPage,
        VersionText,
    },
};
use nessa_chat_ports::{ChatArtifactAction, ChatCaller, ChatPortError};
use nessa_conversation_core::ConversationId;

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
    chat: ConversationId,
    lease: LeaseWrite,
    execution: String,
}

fn fresh_id() -> Result<CommentId, ChatPortError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| ChatPortError::Unavailable)?;
    Ok(CommentId::from_bytes(bytes))
}

impl ChatArtifacts {
    pub(crate) async fn thread_held_inner(
        &self,
        id: &ConversationId,
        artifact: ArtifactId,
        thread: &str,
    ) -> Result<bool, ChatPortError> {
        let thread = CommentId::parse(thread).map_err(|_| ChatPortError::InvalidInput)?;
        match self.linked_artifact(id, artifact).await {
            Ok(_) => self
                .artifacts()?
                .holds_thread(artifact, thread)
                .await
                .map_err(store_error),
            Err(ChatPortError::ArtifactNotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub async fn artifact_comments(
        &self,
        reach: ArtifactReach,
        access: ChatCaller,
        artifact: ArtifactId,
        after: Option<u64>,
    ) -> Result<ArtifactCommentsView, ChatPortError> {
        access.actor()?;
        let store = self.artifacts()?;
        let _admission = self.facts().admit().await?;
        self.reached_artifact(ChatArtifactAction::ArtifactRead, &reach, &access, artifact)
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
        reach: ArtifactReach,
        access: ChatCaller,
        artifact: ArtifactId,
        thread: CommentId,
        before: u64,
    ) -> Result<ArtifactRepliesView, ChatPortError> {
        access.actor()?;
        let store = self.artifacts()?;
        let _admission = self.facts().admit().await?;
        self.reached_artifact(ChatArtifactAction::ArtifactRead, &reach, &access, artifact)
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
        reach: ArtifactReach,
        access: ChatCaller,
        actor: ChatCaller,
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<CommentAnswer, ChatPortError> {
        let writer = match self.facts().writing_app(&actor)? {
            Some(app) => ChatCaller {
                action_id: app_request(
                    "artifacts.addComment",
                    &format!("{}\n{}", app.app.as_str(), actor.action_id),
                ),
                ..Self::written_by(&actor, &app)
            },
            None => actor,
        };
        self.write_comment(reach, access, (writer.actor()?, None), artifact, ask)
            .await?
            .ok_or(ChatPortError::Unavailable)
    }

    pub async fn agent_reply_to_artifact_comment(
        &self,
        source: &ChatAgentSource,
        artifact: ArtifactId,
        thread: CommentId,
        text: CommentText,
    ) -> Result<Option<CommentAnswer>, ChatPortError> {
        let caller = source.caller.clone();
        let by = ActionContext::new(
            source.asked_of.as_str(),
            caller.surface_id.as_str(),
            caller.action_id.as_str(),
        )
        .map_err(|_| ChatPortError::InvalidInput)?;
        let actor = Self::agent_actor(source).map_err(|_| ChatPortError::InvalidInput)?;
        let agent = CommentingAgent {
            chat: source.conversation.clone(),
            lease: Self::lease_write(source, actor),
            execution: source.execution.as_str().to_owned(),
        };
        self.write_comment(
            ArtifactReach::Chat(source.conversation.clone(), CommentReader::Checked),
            caller,
            (by, Some(agent)),
            artifact,
            CommentAsk::Reply { thread, text },
        )
        .await
    }

    async fn write_comment(
        &self,
        reach: ArtifactReach,
        access: ChatCaller,
        writer: (ActionContext, Option<CommentingAgent>),
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<Option<CommentAnswer>, ChatPortError> {
        let service = self.clone();
        supervised(async move {
            service
                .write_admitted_comment(reach, access, writer, artifact, ask)
                .await
        })
        .await
    }

    async fn write_admitted_comment(
        &self,
        reach: ArtifactReach,
        access: ChatCaller,
        (by, agent): (ActionContext, Option<CommentingAgent>),
        artifact: ArtifactId,
        ask: CommentAsk,
    ) -> Result<Option<CommentAnswer>, ChatPortError> {
        let store = self.artifacts()?;
        let _admission = self.facts().admit().await?;
        let steady = self.facts().owners_steady().await;
        let listed = self
            .admit_comment(&reach, &access, artifact, &steady)
            .await?;
        let (change, recheck_admission) = match ask {
            CommentAsk::Thread {
                version,
                anchor,
                text,
            } => {
                if version == 0 || version > listed.newest.number {
                    return Err(ChatPortError::InvalidInput);
                }
                let anchored = anchor.is_some();
                if let Some(anchor) = &anchor {
                    let text = self.version_text(artifact, version).await?;
                    let anchor = anchor.clone();
                    if !off_the_runtime(move || anchor_admitted(&anchor, &text)).await? {
                        return Err(ChatPortError::InvalidInput);
                    }
                }
                (
                    CommentChange::Thread {
                        id: fresh_id()?,
                        version,
                        anchor,
                        text,
                    },
                    anchored,
                )
            }
            CommentAsk::Reply { thread, text } => (
                CommentChange::Reply {
                    thread,
                    id: fresh_id()?,
                    text,
                },
                false,
            ),
            CommentAsk::Resolve { thread, resolved } => {
                (CommentChange::Resolve { thread, resolved }, false)
            }
        };
        if recheck_admission {
            self.admit_comment(&reach, &access, artifact, &steady)
                .await?;
        }
        let write = CommentWrite {
            artifact,
            by,
            written_by: match agent {
                Some(_) => CommentAuthorKind::Agent,
                None => CommentAuthorKind::Person,
            },
            execution: agent.as_ref().map(|agent| agent.execution.clone()),
            at_ms: self.facts().now_ms(),
            change,
        };
        let written = match agent {
            None => store.comment(write).await,
            Some(CommentingAgent { chat, lease, .. }) => {
                if !self.facts().is_running(&chat).await {
                    return Err(ChatPortError::Unavailable);
                }
                let store = store.clone();
                match run_under_lease(self.facts(), &chat, &lease, async move {
                    store.comment(write).await
                })
                .await
                {
                    Ok(written) => written,
                    Err(ChatPortError::LeaseEnded) => return Ok(None),
                    Err(error) => return Err(error),
                }
            }
        }
        .map_err(|error| match store_error(error) {
            ChatPortError::ArtifactNotFound => ChatPortError::CommentTargetGone,
            error => error,
        })?;
        self.artifacts_changed(artifact).await;
        let thread = self
            .shown(artifact, written.newest, vec![written.thread])
            .await
            .and_then(|mut shown| shown.pop().ok_or(ChatPortError::Unavailable))
            .map_err(ChatPortError::once_it_happened)?;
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
    ) -> Result<Vec<ShownThread>, ChatPortError> {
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
                    outdated: wire_outdated(&thread, newest_version, &newest),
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
    ) -> Result<VersionText, ChatPortError> {
        let store = self.artifacts()?;
        let named = store
            .version(artifact, version)
            .await
            .map_err(store_error)?
            .ok_or(ChatPortError::ArtifactNotFound)?;
        if !anchorable(named.file.media_type().as_str(), named.file.size()) {
            return Ok(VersionText::Unanchorable);
        }
        self.document_bytes(artifact, version)
            .await
            .map(VersionText::Text)
    }
}

/// Computes outdatedness for threads serialized onto `ArtifactAnchor`, which
/// currently carries only quote/prefix/suffix without `RelativePosition` bytes.
fn wire_outdated(thread: &CommentThread, newest_version: u32, newest: &VersionText) -> bool {
    if thread
        .anchor
        .as_ref()
        .and_then(CommentAnchor::relative_positions)
        .is_none()
    {
        return outdated(thread, newest_version, newest);
    }
    if thread.version == newest_version {
        return false;
    }
    match (&thread.anchor, newest) {
        (Some(anchor), VersionText::Text(text)) => !anchor.found_in(text),
        (Some(_), VersionText::Unanchorable) => true,
        (None, _) => false,
    }
}

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ChatPortError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ChatPortError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_artifacts::domain::CommentAuthor;

    fn thread_with_relpos(version: u32, quote: &str) -> CommentThread {
        let anchor = CommentAnchor::new(quote, "", "")
            .unwrap()
            .with_relative_positions(vec![1, 2, 3], vec![4, 5, 6])
            .unwrap();
        CommentThread {
            id: CommentId::from_bytes([7; 16]),
            position: 1,
            version,
            anchor: Some(anchor),
            author: CommentAuthor {
                kind: CommentAuthorKind::Person,
                person: "person-1".into(),
                surface: "desktop".into(),
                execution: None,
            },
            text: CommentText::new("note").unwrap(),
            created_at_ms: 1000,
            resolved: false,
            replies: Vec::new(),
            reply_count: 0,
        }
    }

    #[test]
    fn wire_outdated_falls_back_to_quote_matching_for_relpos_anchors() {
        let thread = thread_with_relpos(1, "target phrase");
        assert!(!wire_outdated(
            &thread,
            1,
            &VersionText::Text("changed entirely".into()),
        ));
        assert!(!wire_outdated(
            &thread,
            2,
            &VersionText::Text("still has target phrase here".into()),
        ));
        assert!(wire_outdated(
            &thread,
            2,
            &VersionText::Text("completely rewritten".into()),
        ));
        assert!(wire_outdated(&thread, 2, &VersionText::Unanchorable));
    }
}
