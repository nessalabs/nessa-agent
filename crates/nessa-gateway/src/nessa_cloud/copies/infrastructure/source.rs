use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use nessa_artifacts::application::{Artifact, ArtifactStore, ArtifactStoreError, ArtifactVersion};
use nessa_artifacts::domain::{anchorable, outdated, CommentReply, CommentThread, VersionText};
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_copies::application::{CopySource, OwnedArtifact, SourceArtifact, SourceVersion};
use nessa_copies::domain::SourceProblem;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;

const MOST_COMMENT_TEXT_BYTES: usize = 8 * 1024 * 1024;
const TEXT_CHUNK_BYTES: usize = 256 * 1024;

pub struct CopiedComments {
    pub artifact: ArtifactId,
    pub change: u64,
    pub threads: Vec<(CommentThread, bool)>,
    pub next: Option<u64>,
}

#[async_trait]
pub trait ChatFacts: Send + Sync {
    async fn title(&self, conversation: &ConversationId) -> Option<String>;

    async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem>;
}

struct Bound {
    store: ArtifactStore,
    organization: OrganizationId,
    chats: Arc<dyn ChatFacts>,
}

#[derive(Default)]
pub struct StoredArtifacts {
    bound: OnceLock<Bound>,
}

impl StoredArtifacts {
    pub fn bind(
        &self,
        store: ArtifactStore,
        organization: OrganizationId,
        chats: Arc<dyn ChatFacts>,
    ) {
        let _ = self.bound.set(Bound {
            store,
            organization,
            chats,
        });
    }

    fn bound(&self) -> Result<&Bound, SourceProblem> {
        let bound = self.bound.get();
        bound.ok_or_else(|| SourceProblem::Unavailable("the artifact store is not open".into()))
    }
}

impl Bound {
    fn owner(&self, person: &str) -> Result<Owner, SourceProblem> {
        let person = PrincipalId::new(person)
            .map_err(|_| SourceProblem::Unavailable("not a person".into()))?;
        Ok(Owner::person(self.organization.clone(), person))
    }

    async fn of(&self, person: &str, artifact: &str) -> Result<Option<Artifact>, SourceProblem> {
        let owner = self.owner(person)?;
        let found = self.store.artifact(read_id(artifact)?).await;
        Ok(found
            .map_err(problem_of)?
            .filter(|one| one.owner.owner == owner))
    }

    async fn comments(&self, artifact: &Artifact) -> Result<Option<Vec<u8>>, SourceProblem> {
        let mut threads: Vec<CommentThread> = Vec::new();
        let mut room = MOST_COMMENT_TEXT_BYTES;
        let mut next = None;
        'pages: loop {
            let after = threads.last().map_or(0, |last| last.position);
            let page = self.store.comments(artifact.id, after).await;
            let page = page.map_err(problem_of)?;
            let more = page.more && !page.threads.is_empty();
            for mut thread in page.threads {
                self.all_replies(artifact.id, &mut thread).await?;
                match room.checked_sub(text_bytes(&thread)) {
                    Some(left) => room = left,
                    None => {
                        next = threads.last().map(|last| last.position);
                        break 'pages;
                    }
                }
                threads.push(thread);
            }
            if !more {
                break;
            }
        }
        if threads.is_empty() {
            return Ok(None);
        }
        let newest = &artifact.newest;
        let moved =
            |thread: &CommentThread| thread.anchor.is_some() && thread.version != newest.number;
        let text = match threads.iter().any(moved) {
            true => self.text_of(artifact.id, newest).await?,
            false => VersionText::Unanchorable,
        };
        let number = newest.number;
        let threads = tokio::task::spawn_blocking(move || {
            threads
                .into_iter()
                .map(|thread| {
                    let outdated = outdated(&thread, number, &text);
                    (thread, outdated)
                })
                .collect()
        })
        .await
        .map_err(|error| SourceProblem::Unavailable(error.to_string()))?;
        let comments = CopiedComments {
            artifact: artifact.id,
            change: artifact.change,
            threads,
            next,
        };
        self.chats.comments_file(comments).await.map(Some)
    }

    async fn all_replies(
        &self,
        artifact: ArtifactId,
        thread: &mut CommentThread,
    ) -> Result<(), SourceProblem> {
        let Some(mut before) = thread.earlier() else {
            return Ok(());
        };
        let mut newest_first: Vec<CommentReply> = thread.replies.drain(..).rev().collect();
        loop {
            let page = self.store.replies(artifact, thread.id, before).await;
            let page = page.map_err(problem_of)?;
            newest_first.extend(page.newest_first);
            match newest_first.last() {
                Some(oldest) if page.more && oldest.position < before => before = oldest.position,
                _ => break,
            }
        }
        newest_first.reverse();
        thread.reply_count = newest_first.len();
        thread.replies = newest_first;
        Ok(())
    }

    async fn text_of(
        &self,
        artifact: ArtifactId,
        version: &ArtifactVersion,
    ) -> Result<VersionText, SourceProblem> {
        let size = version.file.size();
        if !anchorable(version.file.media_type().as_str(), size) {
            return Ok(VersionText::Unanchorable);
        }
        let mut text = Vec::new();
        while (text.len() as u64) < size {
            let read = self
                .store
                .read(
                    artifact,
                    version.number,
                    text.len() as u64,
                    TEXT_CHUNK_BYTES,
                )
                .await;
            let (_, chunk) = read.map_err(problem_of)?;
            if chunk.is_empty() {
                return Err(SourceProblem::Unavailable("a version ended early".into()));
            }
            text.extend(chunk);
        }
        Ok(VersionText::Text(text))
    }
}

fn text_bytes(thread: &CommentThread) -> usize {
    let quote = thread.anchor.as_ref().map_or(0, |one| one.quote().len());
    let replies = thread.replies.iter().map(|one| one.text.as_str().len());
    thread.text.as_str().len() + quote + replies.sum::<usize>()
}

fn read_id(artifact: &str) -> Result<ArtifactId, SourceProblem> {
    ArtifactId::read(artifact).ok_or(SourceProblem::Gone)
}

fn problem_of(error: ArtifactStoreError) -> SourceProblem {
    match error {
        ArtifactStoreError::NotFound => SourceProblem::Gone,
        error => SourceProblem::Unavailable(error.to_string()),
    }
}

#[async_trait]
impl CopySource for StoredArtifacts {
    async fn owned(
        &self,
        person: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OwnedArtifact>, SourceProblem> {
        let bound = self.bound()?;
        let owner = bound.owner(person)?;
        let after = after.map(read_id).transpose()?;
        let owned = bound.store.owned(owner, after, limit).await;
        Ok(owned
            .map_err(problem_of)?
            .into_iter()
            .map(|one| OwnedArtifact {
                artifact: one.id.to_string(),
                change: one.change,
            })
            .collect())
    }

    async fn change_of(&self, person: &str, artifact: &str) -> Result<Option<u64>, SourceProblem> {
        let found = self.bound()?.of(person, artifact).await?;
        Ok(found.map(|one| one.change))
    }

    async fn sees(&self, person: &str, artifact: &str) -> Result<bool, SourceProblem> {
        Ok(self.bound()?.of(person, artifact).await?.is_some())
    }

    async fn artifact(
        &self,
        person: &str,
        artifact: &str,
    ) -> Result<SourceArtifact, SourceProblem> {
        let bound = self.bound()?;
        let found = bound.of(person, artifact).await?;
        let found = found.ok_or(SourceProblem::Gone)?;
        let versions = bound.store.versions(found.id).await.map_err(problem_of)?;
        let comments = bound.comments(&found).await?;
        let chat_title = match &found.made_in {
            Some(conversation) => bound.chats.title(conversation).await,
            None => None,
        };
        Ok(SourceArtifact {
            change: found.change,
            conversation: found.made_in.as_ref().map(ToString::to_string),
            chat_title,
            oldest_first: versions
                .into_iter()
                .map(|one| SourceVersion {
                    number: one.number,
                    name: found.name.as_str().to_owned(),
                    mime_type: one.file.media_type().as_str().to_owned(),
                    bytes: one.file.size(),
                    recorded_at_ms: one.recorded_at_ms,
                })
                .collect(),
            comments,
        })
    }

    async fn read(
        &self,
        artifact: &str,
        version: u32,
        offset: u64,
        most: usize,
    ) -> Result<Vec<u8>, SourceProblem> {
        let store = &self.bound()?.store;
        let read = store.read(read_id(artifact)?, version, offset, most).await;
        read.map(|(_, bytes)| bytes).map_err(problem_of)
    }
}
