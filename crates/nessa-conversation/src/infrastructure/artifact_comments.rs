use crate::application::{
    ArtifactCommentStore, CommentStoreError, CommentWrite, CommentWritten, CommentsRead,
    RepliesRead,
};
use crate::domain::{
    admit_change, ArtifactCommentLimits, CommentAnchor, CommentAuthor, CommentAuthorKind,
    CommentChange, CommentId, CommentRefusal, CommentReply, CommentText, CommentThread,
};
use async_trait::async_trait;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use nessa_sql::{params, Row, SqlError, SqlSchema, SqlStore, Tx};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "artifact_comments",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE artifacts(
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    changes INTEGER NOT NULL CHECK(changes >= 0),
    PRIMARY KEY(conversation, artifact));
CREATE TABLE chats(
    conversation TEXT PRIMARY KEY,
    erased_at INTEGER);
CREATE TABLE authors(
    principal TEXT PRIMARY KEY);
CREATE TABLE threads(
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    id TEXT NOT NULL,
    position INTEGER NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    quote TEXT,
    prefix TEXT,
    suffix TEXT,
    author_kind TEXT NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person TEXT NOT NULL,
    author_surface TEXT NOT NULL,
    author_execution TEXT,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    resolved INTEGER NOT NULL CHECK(resolved IN (0, 1)),
    PRIMARY KEY(conversation, artifact, id));
CREATE TABLE replies(
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    thread TEXT NOT NULL,
    id TEXT NOT NULL,
    position INTEGER NOT NULL,
    author_kind TEXT NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person TEXT NOT NULL,
    author_surface TEXT NOT NULL,
    author_execution TEXT,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(conversation, artifact, id));
CREATE INDEX replies_by_thread ON replies(conversation, artifact, thread);
CREATE TABLE receipts(
    conversation TEXT NOT NULL,
    principal TEXT NOT NULL,
    request TEXT NOT NULL,
    artifact TEXT NOT NULL,
    thread TEXT NOT NULL,
    reply TEXT,
    ask TEXT NOT NULL,
    PRIMARY KEY(conversation, principal, request));
CREATE INDEX receipts_by_artifact ON receipts(conversation, artifact);
CREATE TABLE author_writes(
    principal TEXT NOT NULL,
    at INTEGER NOT NULL);
CREATE INDEX author_writes_by_principal ON author_writes(principal, at);",
    postgres: "CREATE TABLE artifacts(
    conversation text NOT NULL,
    artifact text NOT NULL,
    changes bigint NOT NULL CHECK(changes >= 0),
    PRIMARY KEY(conversation, artifact));
CREATE TABLE chats(
    conversation text PRIMARY KEY,
    erased_at bigint);
CREATE TABLE authors(
    principal text PRIMARY KEY);
CREATE TABLE threads(
    conversation text NOT NULL,
    artifact text NOT NULL,
    id text NOT NULL,
    position bigint NOT NULL,
    version bigint NOT NULL CHECK(version > 0),
    quote text,
    prefix text,
    suffix text,
    author_kind text NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person text NOT NULL,
    author_surface text NOT NULL,
    author_execution text,
    body text NOT NULL,
    created_at bigint NOT NULL,
    resolved bigint NOT NULL CHECK(resolved IN (0, 1)),
    PRIMARY KEY(conversation, artifact, id));
CREATE TABLE replies(
    conversation text NOT NULL,
    artifact text NOT NULL,
    thread text NOT NULL,
    id text NOT NULL,
    position bigint NOT NULL,
    author_kind text NOT NULL CHECK(author_kind IN ('person', 'agent')),
    author_person text NOT NULL,
    author_surface text NOT NULL,
    author_execution text,
    body text NOT NULL,
    created_at bigint NOT NULL,
    PRIMARY KEY(conversation, artifact, id));
CREATE INDEX replies_by_thread ON replies(conversation, artifact, thread);
CREATE TABLE receipts(
    conversation text NOT NULL,
    principal text NOT NULL,
    request text NOT NULL,
    artifact text NOT NULL,
    thread text NOT NULL,
    reply text,
    ask text NOT NULL,
    PRIMARY KEY(conversation, principal, request));
CREATE INDEX receipts_by_artifact ON receipts(conversation, artifact);
CREATE TABLE author_writes(
    principal text NOT NULL,
    at bigint NOT NULL);
CREATE INDEX author_writes_by_principal ON author_writes(principal, at);",
};

#[derive(Clone)]
pub struct SqlArtifactComments {
    store: SqlStore,
    blocking: Arc<Semaphore>,
}

enum Failure {
    Sql(SqlError),
    Refused(CommentRefusal),
    ChatGone,
    Conflict,
    Corrupt(String),
}

impl From<SqlError> for Failure {
    fn from(error: SqlError) -> Self {
        Self::Sql(error)
    }
}

impl From<Failure> for CommentStoreError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Sql(SqlError::Deposed) => Self::Deposed,
            Failure::Sql(SqlError::Conversion(detail)) => Self::Corrupt(detail),
            Failure::Sql(error) => Self::Unavailable(error.to_string()),
            Failure::Refused(refusal) => Self::Refused(refusal),
            Failure::ChatGone => Self::ChatGone,
            Failure::Conflict => Self::Conflict,
            Failure::Corrupt(detail) => Self::Corrupt(detail),
        }
    }
}

impl SqlArtifactComments {
    pub fn new(store: SqlStore) -> Self {
        Self {
            store,
            blocking: Arc::new(Semaphore::new(4)),
        }
    }

    async fn run<T, F>(&self, work: F) -> Result<T, CommentStoreError>
    where
        T: Send + 'static,
        F: FnOnce(&SqlStore) -> Result<T, Failure> + Send + 'static,
    {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| CommentStoreError::Unavailable("closed".into()))?;
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| CommentStoreError::Unavailable(error.to_string()))?
        .map_err(CommentStoreError::from)
    }
}

fn corrupt(detail: impl std::fmt::Display) -> Failure {
    Failure::Corrupt(format!("artifact comments: {detail}"))
}

fn author_kind(kind: CommentAuthorKind) -> &'static str {
    match kind {
        CommentAuthorKind::Person => "person",
        CommentAuthorKind::Agent => "agent",
    }
}

fn read_author(row: &Row, first: usize) -> Result<CommentAuthor, Failure> {
    let kind = match row.get::<String>(first)?.as_str() {
        "person" => CommentAuthorKind::Person,
        "agent" => CommentAuthorKind::Agent,
        other => return Err(corrupt(format!("author kind {other}"))),
    };
    let person: String = row.get(first + 1)?;
    let surface: String = row.get(first + 2)?;
    if person.is_empty() || surface.is_empty() {
        return Err(corrupt("an author with no person or surface"));
    }
    Ok(CommentAuthor {
        kind,
        person,
        surface,
        execution: row.get(first + 3)?,
    })
}

fn comment_id(text: &str) -> Result<CommentId, Failure> {
    CommentId::parse(text).map_err(|_| corrupt("a comment id"))
}

fn comment_text(text: String) -> Result<CommentText, Failure> {
    CommentText::new(text).map_err(|_| corrupt("comment text out of bounds"))
}

fn hold_chat(tx: &mut dyn Tx, conversation: &str) -> Result<bool, Failure> {
    let erased_at: Option<u64> = tx
        .query_one(
            "INSERT INTO chats(conversation, erased_at) VALUES (?, NULL)
             ON CONFLICT(conversation) DO UPDATE SET erased_at = chats.erased_at
             RETURNING erased_at",
            params![conversation],
        )?
        .get(0)?;
    Ok(erased_at.is_some())
}

fn hold_author(tx: &mut dyn Tx, principal: &str) -> Result<(), Failure> {
    tx.execute(
        "INSERT INTO authors(principal) VALUES (?)
         ON CONFLICT(principal) DO UPDATE SET principal = excluded.principal",
        params![principal],
    )?;
    Ok(())
}

fn ask_digest(change: &CommentChange) -> String {
    let mut hash = Sha256::new();
    let mut part = |value: &[u8]| {
        hash.update((value.len() as u64).to_be_bytes());
        hash.update(value);
    };
    match change {
        CommentChange::Thread {
            version,
            anchor,
            text,
            ..
        } => {
            part(b"thread");
            part(&version.to_be_bytes());
            match anchor {
                None => part(b"unanchored"),
                Some(anchor) => {
                    part(anchor.quote().as_bytes());
                    part(anchor.prefix().as_bytes());
                    part(anchor.suffix().as_bytes());
                }
            }
            part(text.as_str().as_bytes());
        }
        CommentChange::Reply { thread, text, .. } => {
            part(b"reply");
            part(thread.to_string().as_bytes());
            part(text.as_str().as_bytes());
        }
        CommentChange::Resolve { thread, resolved } => {
            part(b"resolve");
            part(thread.to_string().as_bytes());
            part(&[u8::from(*resolved)]);
        }
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn changes(tx: &mut dyn Tx, conversation: &str, artifact: &str) -> Result<u64, Failure> {
    Ok(tx
        .query_opt(
            "SELECT changes FROM artifacts WHERE conversation = ? AND artifact = ?",
            params![conversation, artifact],
        )?
        .map(|row| row.get::<u64>(0))
        .transpose()?
        .unwrap_or(0))
}

fn reply_from(row: &Row) -> Result<CommentReply, Failure> {
    Ok(CommentReply {
        id: comment_id(&row.get::<String>(0)?)?,
        position: row.get(1)?,
        author: read_author(row, 2)?,
        text: comment_text(row.get(6)?)?,
        created_at_ms: row.get(7)?,
    })
}

const REPLY_COLUMNS: &str =
    "id, position, author_kind, author_person, author_surface, author_execution, body, created_at";

fn newest_replies(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    thread: &str,
    before: u64,
    limit: usize,
) -> Result<Vec<CommentReply>, Failure> {
    tx.query(
        &format!(
            "SELECT {REPLY_COLUMNS} FROM replies
             WHERE conversation = ? AND artifact = ? AND thread = ? AND position < ?
             ORDER BY position DESC LIMIT ?"
        ),
        params![conversation, artifact, thread, before, limit as u64],
    )?
    .iter()
    .map(reply_from)
    .collect()
}

fn reply(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    id: &str,
) -> Result<CommentReply, Failure> {
    let row = tx
        .query_opt(
            &format!(
                "SELECT {REPLY_COLUMNS} FROM replies
                 WHERE conversation = ? AND artifact = ? AND id = ?"
            ),
            params![conversation, artifact, id],
        )?
        .ok_or_else(|| corrupt("a written reply is not there"))?;
    reply_from(&row)
}

fn reply_count(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    thread: &str,
) -> Result<usize, Failure> {
    let replies = count(
        tx,
        "SELECT COUNT(*) FROM replies WHERE conversation = ? AND artifact = ? AND thread = ?",
        params![conversation, artifact, thread],
    )?;
    if replies > ArtifactCommentLimits::MAX_REPLIES {
        return Err(corrupt("a thread past its reply cap"));
    }
    Ok(replies)
}

const THREAD_COLUMNS: &str = "id, version, quote, prefix, suffix, author_kind, author_person,
    author_surface, author_execution, body, created_at, resolved, position";

fn thread_head(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    row: &Row,
) -> Result<CommentThread, Failure> {
    let id: String = row.get(0)?;
    let version: u32 = row.get(1)?;
    if version == 0 {
        return Err(corrupt("a thread on version 0"));
    }
    let quote: Option<String> = row.get(2)?;
    let prefix: Option<String> = row.get(3)?;
    let suffix: Option<String> = row.get(4)?;
    let anchor = match (quote, prefix, suffix) {
        (None, None, None) => None,
        (Some(quote), Some(prefix), Some(suffix)) => {
            Some(CommentAnchor::new(quote, prefix, suffix).map_err(|_| corrupt("an anchor"))?)
        }
        _ => return Err(corrupt("a partial anchor")),
    };
    Ok(CommentThread {
        reply_count: reply_count(tx, conversation, artifact, &id)?,
        id: comment_id(&id)?,
        position: row.get(12)?,
        version,
        anchor,
        author: read_author(row, 5)?,
        text: comment_text(row.get(9)?)?,
        created_at_ms: row.get(10)?,
        replies: Vec::new(),
        resolved: row.get(11)?,
    })
}

fn thread(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    id: &str,
) -> Result<Option<CommentThread>, Failure> {
    let Some(row) = tx.query_opt(
        &format!(
            "SELECT {THREAD_COLUMNS} FROM threads WHERE conversation = ? AND artifact = ? AND id = ?"
        ),
        params![conversation, artifact, id],
    )?
    else {
        return Ok(None);
    };
    thread_head(tx, conversation, artifact, &row).map(Some)
}

fn thread_page(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    after: u64,
) -> Result<(Vec<CommentThread>, bool), Failure> {
    let total = count(
        tx,
        "SELECT COUNT(*) FROM threads WHERE conversation = ? AND artifact = ?",
        params![conversation, artifact],
    )?;
    if total > ArtifactCommentLimits::MAX_THREADS {
        return Err(corrupt("an artifact past its thread cap"));
    }
    let mut rows = tx.query(
        &format!(
            "SELECT {THREAD_COLUMNS} FROM threads
             WHERE conversation = ? AND artifact = ? AND position > ?
             ORDER BY position LIMIT ?"
        ),
        params![
            conversation,
            artifact,
            after,
            (ArtifactCommentLimits::PAGE_THREADS + 1) as u64
        ],
    )?;
    let more = rows.len() > ArtifactCommentLimits::PAGE_THREADS;
    rows.truncate(ArtifactCommentLimits::PAGE_THREADS);
    let mut threads = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut head = thread_head(tx, conversation, artifact, row)?;
        let mut replies = newest_replies(
            tx,
            conversation,
            artifact,
            &head.id.to_string(),
            ArtifactCommentLimits::PAST_NEWEST,
            ArtifactCommentLimits::PAGE_REPLIES,
        )?;
        replies.reverse();
        head.replies = replies;
        threads.push(head);
    }
    Ok((threads, more))
}

fn count(tx: &mut dyn Tx, sql: &str, args: &[&dyn nessa_sql::ToSql]) -> Result<usize, Failure> {
    let count: u64 = tx.query_one(sql, args)?.get(0)?;
    usize::try_from(count).map_err(|_| corrupt("a count"))
}

fn apply(tx: &mut dyn Tx, write: &CommentWrite) -> Result<CommentWritten, Failure> {
    let conversation = write.conversation.to_string();
    let artifact = write.artifact.to_string();
    if hold_chat(tx, &conversation)? {
        return Err(Failure::ChatGone);
    }
    let ask = ask_digest(&write.change);
    if let Some(row) = tx.query_opt(
        "SELECT artifact, thread, reply, ask FROM receipts
         WHERE conversation = ? AND principal = ? AND request = ?",
        params![conversation, write.principal, write.request],
    )? {
        let answered_artifact: String = row.get(0)?;
        let answered: String = row.get(1)?;
        let answered_reply: Option<String> = row.get(2)?;
        let answered_ask: String = row.get(3)?;
        if answered_artifact != artifact || answered_ask != ask {
            return Err(Failure::Conflict);
        }
        return answer(
            tx,
            &conversation,
            &artifact,
            &answered,
            answered_reply.as_deref(),
        );
    }
    let budget = write.author.budget();
    hold_author(tx, &budget)?;
    let window_start = write.at_ms.saturating_sub(ArtifactCommentLimits::WINDOW_MS);
    tx.execute(
        "DELETE FROM author_writes WHERE principal = ? AND at <= ?",
        params![budget, window_start],
    )?;
    let recent = count(
        tx,
        "SELECT COUNT(*) FROM author_writes WHERE principal = ?",
        params![budget],
    )?;
    let threads_now = count(
        tx,
        "SELECT COUNT(*) FROM threads WHERE conversation = ? AND artifact = ?",
        params![conversation, artifact],
    )?;
    let target = write.change.thread().to_string();
    let written_reply = match &write.change {
        CommentChange::Reply { id, .. } => Some(id.to_string()),
        _ => None,
    };
    let replies_now = match &write.change {
        CommentChange::Thread { .. } => None,
        _ => match tx.query_opt(
            "SELECT 1 FROM threads WHERE conversation = ? AND artifact = ? AND id = ?",
            params![conversation, artifact, target],
        )? {
            None => None,
            Some(_) => Some(count(
                tx,
                "SELECT COUNT(*) FROM replies WHERE conversation = ? AND artifact = ? AND thread = ?",
                params![conversation, artifact, target],
            )?),
        },
    };
    admit_change(&write.change, threads_now, replies_now, recent).map_err(Failure::Refused)?;
    let author = &write.author;
    let kind = author_kind(author.kind);
    match &write.change {
        CommentChange::Thread {
            id,
            version,
            anchor,
            text,
        } => {
            let position: u64 = tx
                .query_one(
                    "SELECT COALESCE(MAX(position), 0) + 1 FROM threads
                     WHERE conversation = ? AND artifact = ?",
                    params![conversation, artifact],
                )?
                .get(0)?;
            tx.execute(
                "INSERT INTO threads(conversation, artifact, id, position, version, quote, prefix,
                 suffix, author_kind, author_person, author_surface, author_execution, body,
                 created_at, resolved) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
                params![
                    conversation,
                    artifact,
                    id.to_string(),
                    position,
                    *version,
                    anchor.as_ref().map(|anchor| anchor.quote().to_owned()),
                    anchor.as_ref().map(|anchor| anchor.prefix().to_owned()),
                    anchor.as_ref().map(|anchor| anchor.suffix().to_owned()),
                    kind,
                    author.person,
                    author.surface,
                    author.execution,
                    text.as_str(),
                    write.at_ms,
                ],
            )?;
        }
        CommentChange::Reply { thread, id, text } => {
            let position: u64 = tx
                .query_one(
                    "SELECT COALESCE(MAX(position), 0) + 1 FROM replies
                     WHERE conversation = ? AND artifact = ? AND thread = ?",
                    params![conversation, artifact, thread.to_string()],
                )?
                .get(0)?;
            tx.execute(
                "INSERT INTO replies(conversation, artifact, thread, id, position, author_kind,
                 author_person, author_surface, author_execution, body, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    conversation,
                    artifact,
                    thread.to_string(),
                    id.to_string(),
                    position,
                    kind,
                    author.person,
                    author.surface,
                    author.execution,
                    text.as_str(),
                    write.at_ms,
                ],
            )?;
        }
        CommentChange::Resolve { thread, resolved } => {
            tx.execute(
                "UPDATE threads SET resolved = ? WHERE conversation = ? AND artifact = ? AND id = ?",
                params![*resolved, conversation, artifact, thread.to_string()],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO receipts(conversation, principal, request, artifact, thread, reply, ask)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![
            conversation,
            write.principal,
            write.request,
            artifact,
            target,
            written_reply.clone(),
            ask
        ],
    )?;
    tx.execute(
        "INSERT INTO author_writes(principal, at) VALUES (?, ?)",
        params![author.person, write.at_ms],
    )?;
    tx.execute(
        "INSERT INTO artifacts(conversation, artifact, changes) VALUES (?, ?, 1)
         ON CONFLICT(conversation, artifact) DO UPDATE SET changes = artifacts.changes + 1",
        params![conversation, artifact],
    )?;
    answer(
        tx,
        &conversation,
        &artifact,
        &target,
        written_reply.as_deref(),
    )
}

fn answer(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    thread_id: &str,
    reply_id: Option<&str>,
) -> Result<CommentWritten, Failure> {
    let mut head = thread(tx, conversation, artifact, thread_id)?
        .ok_or(Failure::Refused(CommentRefusal::ThreadGone))?;
    if let Some(reply_id) = reply_id {
        head.replies = vec![reply(tx, conversation, artifact, reply_id)?];
    }
    Ok(CommentWritten {
        thread: head,
        changes: changes(tx, conversation, artifact)?,
    })
}

#[async_trait]
impl ArtifactCommentStore for SqlArtifactComments {
    async fn read(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
        after: Option<u64>,
    ) -> Result<CommentsRead, CommentStoreError> {
        let (conversation, artifact) = (conversation.to_string(), artifact.to_string());
        self.run(move |store| {
            store.read(|tx| {
                let (threads, more) =
                    thread_page(tx, &conversation, &artifact, after.unwrap_or(0))?;
                Ok(CommentsRead {
                    threads,
                    more,
                    changes: changes(tx, &conversation, &artifact)?,
                })
            })
        })
        .await
    }

    async fn replies(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
        thread_id: CommentId,
        before: u64,
    ) -> Result<RepliesRead, CommentStoreError> {
        let (conversation, artifact) = (conversation.to_string(), artifact.to_string());
        let thread_id = thread_id.to_string();
        self.run(move |store| {
            store.read(|tx| {
                thread(tx, &conversation, &artifact, &thread_id)?
                    .ok_or(Failure::Refused(CommentRefusal::ThreadGone))?;
                let mut newest_first = newest_replies(
                    tx,
                    &conversation,
                    &artifact,
                    &thread_id,
                    before,
                    ArtifactCommentLimits::MAX_REPLIES + 1,
                )?;
                let more = newest_first.len() > ArtifactCommentLimits::MAX_REPLIES;
                newest_first.truncate(ArtifactCommentLimits::MAX_REPLIES);
                Ok(RepliesRead {
                    newest_first,
                    more,
                    changes: changes(tx, &conversation, &artifact)?,
                })
            })
        })
        .await
    }

    async fn change_counts(
        &self,
        conversation: &ConversationId,
    ) -> Result<HashMap<ArtifactId, u64>, CommentStoreError> {
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT artifact, changes FROM artifacts WHERE conversation = ?",
                    params![conversation],
                )?
                .iter()
                .map(|row| {
                    let artifact = ArtifactId::parse(&row.get::<String>(0)?)
                        .map_err(|_| corrupt("an artifact id"))?;
                    Ok((artifact, row.get::<u64>(1)?))
                })
                .collect()
            })
        })
        .await
    }

    async fn open_threads(
        &self,
        conversation: &ConversationId,
    ) -> Result<HashMap<ArtifactId, u32>, CommentStoreError> {
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.read(|tx| {
                tx.query(
                    "SELECT artifact, COUNT(*) FROM threads \
                     WHERE conversation = ? AND resolved = 0 GROUP BY artifact",
                    params![conversation],
                )?
                .iter()
                .map(|row| {
                    let artifact = ArtifactId::parse(&row.get::<String>(0)?)
                        .map_err(|_| corrupt("an artifact id"))?;
                    let open = u32::try_from(row.get::<u64>(1)?)
                        .map_err(|_| corrupt("an open thread count"))?;
                    Ok((artifact, open))
                })
                .collect()
            })
        })
        .await
    }

    async fn holds_thread(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
        thread: CommentId,
    ) -> Result<bool, CommentStoreError> {
        let (conversation, artifact) = (conversation.to_string(), artifact.to_string());
        let thread = thread.to_string();
        self.run(move |store| {
            store.read(|tx| {
                Ok(tx
                    .query_opt(
                        "SELECT 1 FROM threads WHERE conversation = ? AND artifact = ? AND id = ?",
                        params![conversation, artifact, thread],
                    )?
                    .is_some())
            })
        })
        .await
    }

    async fn write(&self, write: CommentWrite) -> Result<CommentWritten, CommentStoreError> {
        self.run(move |store| store.write(|tx| apply(tx, &write)))
            .await
    }

    async fn remove_artifact(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<(), CommentStoreError> {
        let (conversation, artifact) = (conversation.to_string(), artifact.to_string());
        self.run(move |store| {
            store.write(|tx| {
                for table in ["replies", "threads", "receipts"] {
                    tx.execute(
                        &format!("DELETE FROM {table} WHERE conversation = ? AND artifact = ?"),
                        params![conversation, artifact],
                    )?;
                }
                Ok::<_, Failure>(())
            })
        })
        .await
    }

    async fn erase_conversation(
        &self,
        conversation: &ConversationId,
        at_ms: u64,
    ) -> Result<(), CommentStoreError> {
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "INSERT INTO chats(conversation, erased_at) VALUES (?, ?)
                     ON CONFLICT(conversation)
                     DO UPDATE SET erased_at = COALESCE(chats.erased_at, excluded.erased_at)",
                    params![conversation, at_ms],
                )?;
                for table in ["replies", "threads", "receipts", "artifacts"] {
                    tx.execute(
                        &format!("DELETE FROM {table} WHERE conversation = ?"),
                        params![conversation],
                    )?;
                }
                Ok::<_, Failure>(())
            })
        })
        .await
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/artifact_comments_store.rs"]
mod tests;
