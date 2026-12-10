use crate::application::{
    ArtifactCommentStore, CommentStoreError, CommentWrite, CommentWritten, CommentsRead,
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

fn replies_of(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
    thread: &str,
) -> Result<Vec<CommentReply>, Failure> {
    tx.query(
        "SELECT id, author_kind, author_person, author_surface, author_execution, body, created_at
         FROM replies WHERE conversation = ? AND artifact = ? AND thread = ? ORDER BY position",
        params![conversation, artifact, thread],
    )?
    .into_iter()
    .map(|row| {
        Ok(CommentReply {
            id: comment_id(&row.get::<String>(0)?)?,
            author: read_author(&row, 1)?,
            text: comment_text(row.get(5)?)?,
            created_at_ms: row.get(6)?,
        })
    })
    .collect()
}

const THREAD_COLUMNS: &str = "id, version, quote, prefix, suffix, author_kind, author_person,
    author_surface, author_execution, body, created_at, resolved";

fn thread_from(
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
    let replies = replies_of(tx, conversation, artifact, &id)?;
    if replies.len() > ArtifactCommentLimits::MAX_REPLIES {
        return Err(corrupt("a thread past its reply cap"));
    }
    Ok(CommentThread {
        id: comment_id(&id)?,
        version,
        anchor,
        author: read_author(row, 5)?,
        text: comment_text(row.get(9)?)?,
        created_at_ms: row.get(10)?,
        replies,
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
    thread_from(tx, conversation, artifact, &row).map(Some)
}

fn threads(
    tx: &mut dyn Tx,
    conversation: &str,
    artifact: &str,
) -> Result<Vec<CommentThread>, Failure> {
    let rows = tx.query(
        &format!(
            "SELECT {THREAD_COLUMNS} FROM threads WHERE conversation = ? AND artifact = ?
             ORDER BY position"
        ),
        params![conversation, artifact],
    )?;
    if rows.len() > ArtifactCommentLimits::MAX_THREADS {
        return Err(corrupt("an artifact past its thread cap"));
    }
    rows.iter()
        .map(|row| thread_from(tx, conversation, artifact, row))
        .collect()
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
        "SELECT artifact, thread, ask FROM receipts
         WHERE conversation = ? AND principal = ? AND request = ?",
        params![conversation, write.principal, write.request],
    )? {
        let answered_artifact: String = row.get(0)?;
        let answered: String = row.get(1)?;
        let answered_ask: String = row.get(2)?;
        if answered_artifact != artifact || answered_ask != ask {
            return Err(Failure::Conflict);
        }
        let found = thread(tx, &conversation, &artifact, &answered)?
            .ok_or(Failure::Refused(CommentRefusal::ThreadGone))?;
        return Ok(CommentWritten {
            thread: found,
            changes: changes(tx, &conversation, &artifact)?,
        });
    }
    hold_author(tx, &write.author.person)?;
    let window_start = write.at_ms.saturating_sub(ArtifactCommentLimits::WINDOW_MS);
    tx.execute(
        "DELETE FROM author_writes WHERE at <= ?",
        params![window_start],
    )?;
    let recent = count(
        tx,
        "SELECT COUNT(*) FROM author_writes WHERE principal = ?",
        params![write.author.person],
    )?;
    let threads_now = count(
        tx,
        "SELECT COUNT(*) FROM threads WHERE conversation = ? AND artifact = ?",
        params![conversation, artifact],
    )?;
    let target = write.change.thread().to_string();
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
        "INSERT INTO receipts(conversation, principal, request, artifact, thread, ask)
         VALUES (?, ?, ?, ?, ?, ?)",
        params![
            conversation,
            write.principal,
            write.request,
            artifact,
            target,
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
    let written = thread(tx, &conversation, &artifact, &target)?
        .ok_or_else(|| corrupt("a written thread is not there"))?;
    Ok(CommentWritten {
        thread: written,
        changes: changes(tx, &conversation, &artifact)?,
    })
}

#[async_trait]
impl ArtifactCommentStore for SqlArtifactComments {
    async fn read(
        &self,
        conversation: &ConversationId,
        artifact: &ArtifactId,
    ) -> Result<CommentsRead, CommentStoreError> {
        let (conversation, artifact) = (conversation.to_string(), artifact.to_string());
        self.run(move |store| {
            store.read(|tx| {
                Ok(CommentsRead {
                    threads: threads(tx, &conversation, &artifact)?,
                    changes: changes(tx, &conversation, &artifact)?,
                })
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
