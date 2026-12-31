use std::sync::{Arc, Mutex, OnceLock, Weak};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{Artifact, ArtifactStore, ArtifactStoreError, ArtifactVersion};
use nessa_artifacts::domain::{anchorable, outdated, CommentReply, CommentThread, VersionText};
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_copies::application::{Copies, CopySource, OwnedArtifact, SourceArtifact, SourceVersion};
use nessa_copies::domain::SourceProblem;
use nessa_session_view::domain::ConversationId;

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
    async fn title(&self, conversation: &ConversationId) -> Result<Option<String>, SourceProblem>;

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
    on_bind: Mutex<Vec<Weak<Copies>>>,
}

impl StoredArtifacts {
    pub fn wake_on_bind(&self, copies: Weak<Copies>) {
        let already_bound = {
            let mut waiting = self
                .on_bind
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            if self.bound.get().is_some() {
                true
            } else {
                waiting.push(copies.clone());
                false
            }
        };
        if already_bound {
            if let Some(copies) = copies.upgrade() {
                copies.artifacts_changed();
            }
        }
    }

    pub fn bind(
        &self,
        store: ArtifactStore,
        organization: OrganizationId,
        chats: Arc<dyn ChatFacts>,
    ) {
        if self
            .bound
            .set(Bound {
                store,
                organization,
                chats,
            })
            .is_ok()
        {
            let waiting = {
                let mut guard = self
                    .on_bind
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                std::mem::take(&mut *guard)
            };
            for copies in waiting {
                if let Some(copies) = copies.upgrade() {
                    copies.artifacts_changed();
                }
            }
        }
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
        self.comments_with_limit(artifact, MOST_COMMENT_TEXT_BYTES)
            .await
    }

    async fn comments_with_limit(
        &self,
        artifact: &Artifact,
        limit: usize,
    ) -> Result<Option<Vec<u8>>, SourceProblem> {
        let mut threads: Vec<CommentThread> = Vec::new();
        let mut room = limit;
        let mut after = 0;
        let mut next = None;
        'pages: loop {
            let page = self.store.comments(artifact.id, after).await;
            let page = page.map_err(problem_of)?;
            let more = page.more && !page.threads.is_empty();
            for mut thread in page.threads {
                self.all_replies(artifact.id, &mut thread).await?;
                let bytes = text_bytes(&thread);
                if bytes > limit {
                    tracing::warn!(
                        artifact = %artifact.id,
                        thread = %thread.id,
                        bytes,
                        limit,
                        "skipping comment thread larger than copy limit"
                    );
                    after = thread.position;
                    continue;
                }
                match room.checked_sub(bytes) {
                    Some(left) => {
                        room = left;
                        after = thread.position;
                    }
                    None => {
                        next = Some(after);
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
        let threads = nessa_telemetry::blocking(move || {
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
            Some(conversation) => bound.chats.title(conversation).await?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::leases::LeaseId;
    use nessa_agent_domain::common::value_objects::MediaType;
    use nessa_agent_ports::agent_execution::permissions::ActionContext;
    use nessa_agent_ports::agent_execution::sessions::{ArtifactName, ArtifactSource};
    use nessa_artifacts::application::{
        ArtifactOwner, ArtifactWrite, CommentWrite, VersionAsk, VersionDraft, WriteTarget,
    };
    use nessa_artifacts::domain::{
        ArtifactCommentLimits, CommentAuthorKind, CommentChange, CommentId, CommentText,
    };
    use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
    use nessa_auth_ports::domain::AppNamespace;
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct RecordedChats {
        seen: StdMutex<Option<(Vec<String>, Option<u64>)>>,
    }

    #[async_trait]
    impl ChatFacts for RecordedChats {
        async fn title(&self, _: &ConversationId) -> Result<Option<String>, SourceProblem> {
            Ok(None)
        }

        async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem> {
            let texts = comments
                .threads
                .into_iter()
                .map(|(thread, _)| thread.text.as_str().to_owned())
                .collect();
            *self.seen.lock().unwrap() = Some((texts, comments.next));
            Ok(b"ok".to_vec())
        }
    }

    async fn setup_artifact() -> (Bound, Artifact, Arc<RecordedChats>) {
        let store = ArtifactStore::new(
            Arc::<MemoryRecords>::default(),
            Arc::<MemoryBytes>::default(),
        );
        let organization = OrganizationId::new("org").unwrap();
        let owner = ArtifactOwner {
            owner: Owner::person(organization.clone(), PrincipalId::new("ada").unwrap()),
            app: AppNamespace::DEFAULT,
        };
        let target = WriteTarget::Named {
            conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            owner,
            name: ArtifactName::new("notes.md").unwrap(),
            fresh: ArtifactId::from_bytes(*uuid::Uuid::new_v4().as_bytes()),
            project: None,
        };
        let write = ArtifactWrite {
            target,
            ask: VersionAsk::Publish,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Lease {
                    lease: LeaseId::new("lease").unwrap(),
                    turn: None,
                },
                author: ActionContext::new("ada", "desktop", "req-1").unwrap(),
                contributors: Vec::new(),
                recorded_at_ms: 1_000,
            },
        };
        let written = store.write(b"hello".to_vec(), write).await.unwrap();
        let artifact = store.artifact(written.id).await.unwrap().unwrap();
        let chats = Arc::new(RecordedChats::default());
        let bound = Bound {
            store,
            organization,
            chats: chats.clone(),
        };
        (bound, artifact, chats)
    }

    async fn add_comment(store: &ArtifactStore, artifact: ArtifactId, at_ms: u64, text: &str) {
        let id = CommentId::from_bytes(*uuid::Uuid::new_v4().as_bytes());
        let write = CommentWrite {
            artifact,
            by: ActionContext::new("ada", "desktop", format!("req-{at_ms}")).unwrap(),
            written_by: CommentAuthorKind::Person,
            execution: None,
            at_ms,
            change: CommentChange::Thread {
                id,
                version: 1,
                anchor: None,
                text: CommentText::new(text).unwrap(),
            },
        };
        store.comment(write).await.unwrap();
    }

    #[tokio::test]
    async fn oversized_comment_thread_is_skipped_without_dropping_later_threads() {
        let (bound, artifact, chats) = setup_artifact().await;
        add_comment(&bound.store, artifact.id, 1, &"a".repeat(30)).await;
        add_comment(&bound.store, artifact.id, 2, "kept-two!!").await;
        add_comment(&bound.store, artifact.id, 3, &"c".repeat(15)).await;

        let result = bound.comments_with_limit(&artifact, 20).await.unwrap();
        assert_eq!(result, Some(b"ok".to_vec()));
        let (texts, next) = chats.seen.lock().unwrap().take().unwrap();
        assert_eq!(texts, vec!["kept-two!!"]);
        assert_eq!(next, Some(2));
    }

    #[tokio::test]
    async fn oversized_comment_threads_filling_a_page_advance_pagination() {
        let (bound, artifact, chats) = setup_artifact().await;
        let oversize = "x".repeat(30);
        for index in 0..ArtifactCommentLimits::PAGE_THREADS {
            let at_ms = (index as u64 + 1) * ArtifactCommentLimits::WINDOW_MS;
            add_comment(&bound.store, artifact.id, at_ms, &oversize).await;
        }
        let last_ms =
            (ArtifactCommentLimits::PAGE_THREADS as u64 + 1) * ArtifactCommentLimits::WINDOW_MS;
        add_comment(&bound.store, artifact.id, last_ms, "second-page").await;

        let result = bound.comments_with_limit(&artifact, 20).await.unwrap();
        assert_eq!(result, Some(b"ok".to_vec()));
        let (texts, next) = chats.seen.lock().unwrap().take().unwrap();
        assert_eq!(texts, vec!["second-page"]);
        assert_eq!(next, None);
    }
}
