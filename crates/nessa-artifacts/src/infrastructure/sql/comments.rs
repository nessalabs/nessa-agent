use super::{bump, lock_artifact, reachable, rows::corrupt, Event};
use crate::application::{
    thread_turned, CommentWrite, CommentWritten, CommentsRead, RecordsError, RepliesRead,
};
use crate::domain::{
    admit_change, ArtifactCommentLimits, CommentAnchor, CommentAuthor, CommentAuthorKind,
    CommentChange, CommentId, CommentRefusal, CommentReply, CommentText, CommentThread, Refusal,
};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_conversation_core::ConversationId;
use nessa_data::{params, Row, ToSql, Tx};
use std::collections::HashMap;

const REPLY_COLUMNS: &str =
    "id, position, author_kind, author_person, author_surface, author_execution, body, created_at";

const THREAD_COLUMNS: &str = "id, version, quote, prefix, suffix, author_kind, author_person,
    author_surface, author_execution, body, created_at, resolved, position,
    anchor_start_relpos, anchor_end_relpos";

fn author_kind(kind: CommentAuthorKind) -> &'static str {
    match kind {
        CommentAuthorKind::Person => "person",
        CommentAuthorKind::Agent => "agent",
    }
}

fn author(row: &Row, first: usize) -> Result<CommentAuthor, RecordsError> {
    let kind = match row.get::<String>(first)?.as_str() {
        "person" => CommentAuthorKind::Person,
        "agent" => CommentAuthorKind::Agent,
        _ => return Err(corrupt("a comment's author kind")),
    };
    let person: String = row.get(first + 1)?;
    let surface: String = row.get(first + 2)?;
    if person.is_empty() || surface.is_empty() {
        return Err(corrupt("a comment's author"));
    }
    Ok(CommentAuthor {
        kind,
        person,
        surface,
        execution: row.get(first + 3)?,
    })
}

fn comment_id(text: &str) -> Result<CommentId, RecordsError> {
    CommentId::parse(text).map_err(|_| corrupt("a comment id"))
}

fn comment_text(text: String) -> Result<CommentText, RecordsError> {
    CommentText::new(text).map_err(|_| corrupt("a comment's text"))
}

fn count(
    tx: &mut dyn Tx,
    sql: &str,
    args: &[&dyn nessa_data::ToSql],
) -> Result<usize, RecordsError> {
    let count: u64 = tx.query_one(sql, args)?.get(0)?;
    usize::try_from(count).map_err(|_| corrupt("a count"))
}

fn reply_at(row: &Row, offset: usize) -> Result<CommentReply, RecordsError> {
    Ok(CommentReply {
        id: comment_id(&row.get::<String>(offset)?)?,
        position: row.get(offset + 1)?,
        author: author(row, offset + 2)?,
        text: comment_text(row.get(offset + 6)?)?,
        created_at_ms: row.get(offset + 7)?,
    })
}

fn reply(row: &Row) -> Result<CommentReply, RecordsError> {
    reply_at(row, 0)
}

fn newest_replies(
    tx: &mut dyn Tx,
    artifact: &str,
    thread: &str,
    before: u64,
    limit: usize,
) -> Result<Vec<CommentReply>, RecordsError> {
    tx.query(
        &format!(
            "SELECT {REPLY_COLUMNS} FROM comment_replies
             WHERE artifact = ? AND thread = ? AND position < ?
             ORDER BY position DESC LIMIT ?"
        ),
        params![artifact, thread, before, limit as u64],
    )?
    .iter()
    .map(reply)
    .collect()
}

fn reply_counts_for(
    tx: &mut dyn Tx,
    artifact: &str,
    threads: &[String],
) -> Result<HashMap<String, usize>, RecordsError> {
    let mut counts = HashMap::with_capacity(threads.len());
    if threads.is_empty() {
        return Ok(counts);
    }
    let placeholders = vec!["?"; threads.len()].join(", ");
    let mut args: Vec<&dyn ToSql> = Vec::with_capacity(1 + threads.len());
    args.push(&artifact);
    for id in threads {
        args.push(id);
    }
    for row in tx.query(
        &format!(
            "SELECT thread, CAST(COUNT(*) AS BIGINT) FROM comment_replies
             WHERE artifact = ? AND thread IN ({placeholders})
             GROUP BY thread"
        ),
        &args,
    )? {
        let count: u64 = row.get(1)?;
        let count = usize::try_from(count).map_err(|_| corrupt("a count"))?;
        counts.insert(row.get(0)?, count);
    }
    Ok(counts)
}

fn newest_replies_for(
    tx: &mut dyn Tx,
    artifact: &str,
    threads: &[String],
    before: u64,
    limit: usize,
) -> Result<HashMap<String, Vec<CommentReply>>, RecordsError> {
    let mut by_thread: HashMap<String, Vec<CommentReply>> = HashMap::with_capacity(threads.len());
    if threads.is_empty() {
        return Ok(by_thread);
    }
    let placeholders = vec!["?"; threads.len()].join(", ");
    let limit = limit as u64;
    let mut args: Vec<&dyn ToSql> = Vec::with_capacity(3 + threads.len());
    args.push(&artifact);
    for id in threads {
        args.push(id);
    }
    args.push(&before);
    args.push(&limit);
    for row in tx.query(
        &format!(
            "SELECT thread, {REPLY_COLUMNS} FROM (
                 SELECT thread, {REPLY_COLUMNS},
                        ROW_NUMBER() OVER (PARTITION BY thread ORDER BY position DESC) AS rn
                 FROM comment_replies
                 WHERE artifact = ? AND thread IN ({placeholders}) AND position < ?
             ) AS ranked
             WHERE rn <= ?
             ORDER BY thread, position ASC"
        ),
        &args,
    )? {
        let thread: String = row.get(0)?;
        by_thread
            .entry(thread)
            .or_default()
            .push(reply_at(&row, 1)?);
    }
    Ok(by_thread)
}

fn reply_count(tx: &mut dyn Tx, artifact: &str, thread: &str) -> Result<usize, RecordsError> {
    count(
        tx,
        "SELECT CAST(COUNT(*) AS BIGINT) FROM comment_replies WHERE artifact = ? AND thread = ?",
        params![artifact, thread],
    )
}

fn thread_count(tx: &mut dyn Tx, artifact: &str) -> Result<usize, RecordsError> {
    count(
        tx,
        "SELECT CAST(COUNT(*) AS BIGINT) FROM comment_threads WHERE artifact = ?",
        params![artifact],
    )
}

fn thread_from_row(row: &Row, reply_count: usize) -> Result<CommentThread, RecordsError> {
    let id: String = row.get(0)?;
    let start_relpos: Option<Vec<u8>> = row.get(13)?;
    let end_relpos: Option<Vec<u8>> = row.get(14)?;
    let anchor = match (
        row.get::<Option<String>>(2)?,
        row.get::<Option<String>>(3)?,
        row.get::<Option<String>>(4)?,
    ) {
        (None, None, None) if start_relpos.is_none() && end_relpos.is_none() => None,
        (Some(quote), Some(prefix), Some(suffix)) => {
            let anchor = CommentAnchor::new(quote, prefix, suffix)
                .map_err(|_| corrupt("a comment's place"))?;
            let anchor = match (start_relpos, end_relpos) {
                (None, None) => anchor,
                (Some(start), Some(end)) => anchor
                    .with_relative_positions(start, end)
                    .map_err(|_| corrupt("a comment's relative position"))?,
                _ => return Err(corrupt("a comment's relative position")),
            };
            Some(anchor)
        }
        _ => return Err(corrupt("a comment's place")),
    };
    Ok(CommentThread {
        reply_count,
        id: comment_id(&id)?,
        position: row.get(12)?,
        version: row.get(1)?,
        anchor,
        author: author(row, 5)?,
        text: comment_text(row.get(9)?)?,
        created_at_ms: row.get(10)?,
        replies: Vec::new(),
        resolved: row.get(11)?,
    })
}

fn thread_head(tx: &mut dyn Tx, artifact: &str, row: &Row) -> Result<CommentThread, RecordsError> {
    let id: String = row.get(0)?;
    thread_from_row(row, reply_count(tx, artifact, &id)?)
}

fn head(tx: &mut dyn Tx, artifact: &str) -> Result<(u32, u64), RecordsError> {
    let row = tx
        .query_opt(
            "SELECT newest, change FROM artifacts WHERE id = ?",
            params![artifact],
        )?
        .ok_or(RecordsError::Refused(Refusal::NotFound))?;
    Ok((row.get(0)?, row.get(1)?))
}

pub(super) fn read(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    after: u64,
) -> Result<CommentsRead, RecordsError> {
    let artifact = id.to_string();
    let (newest, change) = head(tx, &artifact)?;
    let mut rows = tx.query(
        &format!(
            "SELECT {THREAD_COLUMNS} FROM comment_threads
             WHERE artifact = ? AND position > ? ORDER BY position LIMIT ?"
        ),
        params![
            artifact,
            reachable(after),
            (ArtifactCommentLimits::PAGE_THREADS + 1) as u64
        ],
    )?;
    let more = rows.len() > ArtifactCommentLimits::PAGE_THREADS;
    rows.truncate(ArtifactCommentLimits::PAGE_THREADS);
    let mut threads = Vec::with_capacity(rows.len());
    let mut thread_ids = Vec::with_capacity(rows.len());
    for row in &rows {
        let thread = thread_from_row(row, 0)?;
        thread_ids.push(thread.id.to_string());
        threads.push(thread);
    }
    let mut counts = reply_counts_for(tx, &artifact, &thread_ids)?;
    let mut replies = newest_replies_for(
        tx,
        &artifact,
        &thread_ids,
        ArtifactCommentLimits::PAST_NEWEST,
        ArtifactCommentLimits::PAGE_REPLIES,
    )?;
    for (thread, thread_id) in threads.iter_mut().zip(thread_ids) {
        thread.reply_count = counts.remove(&thread_id).unwrap_or(0);
        thread.replies = replies.remove(&thread_id).unwrap_or_default();
    }
    Ok(CommentsRead {
        threads,
        more,
        newest,
        change,
    })
}

pub(super) fn replies(
    tx: &mut dyn Tx,
    id: &ArtifactId,
    thread: &CommentId,
    before: u64,
) -> Result<RepliesRead, RecordsError> {
    let (artifact, thread) = (id.to_string(), thread.to_string());
    let (_, change) = head(tx, &artifact)?;
    if !holds_thread(tx, &artifact, &thread)? {
        return Err(RecordsError::CommentRefused(CommentRefusal::ThreadGone));
    }
    let mut newest_first = newest_replies(
        tx,
        &artifact,
        &thread,
        reachable(before),
        ArtifactCommentLimits::PAGE_REPLIES + 1,
    )?;
    let more = newest_first.len() > ArtifactCommentLimits::PAGE_REPLIES;
    newest_first.truncate(ArtifactCommentLimits::PAGE_REPLIES);
    Ok(RepliesRead {
        newest_first,
        more,
        change,
    })
}

pub(super) fn holds_thread(
    tx: &mut dyn Tx,
    artifact: &str,
    thread: &str,
) -> Result<bool, RecordsError> {
    Ok(tx
        .query_opt(
            "SELECT id FROM comment_threads WHERE artifact = ? AND id = ?",
            params![artifact, thread],
        )?
        .is_some())
}

pub(super) fn open_threads(
    tx: &mut dyn Tx,
    conversation: &ConversationId,
) -> Result<HashMap<ArtifactId, u32>, RecordsError> {
    tx.query(
        "SELECT comment_threads.artifact, CAST(COUNT(*) AS BIGINT)
         FROM links JOIN comment_threads ON comment_threads.artifact = links.artifact
         WHERE links.conversation = ? AND comment_threads.resolved = 0
         GROUP BY comment_threads.artifact",
        params![conversation.to_string()],
    )?
    .iter()
    .map(|row| {
        Ok((
            super::rows::artifact_id(&row.get::<String>(0)?)?,
            row.get(1)?,
        ))
    })
    .collect()
}

fn next_position(
    tx: &mut dyn Tx,
    artifact: &str,
    thread: Option<&str>,
) -> Result<u64, RecordsError> {
    let row = match thread {
        None => tx.query_one(
            "SELECT CAST(COALESCE(MAX(position), 0) + 1 AS BIGINT) FROM comment_threads
             WHERE artifact = ?",
            params![artifact],
        )?,
        Some(thread) => tx.query_one(
            "SELECT CAST(COALESCE(MAX(position), 0) + 1 AS BIGINT) FROM comment_replies
             WHERE artifact = ? AND thread = ?",
            params![artifact, thread],
        )?,
    };
    Ok(row.get(0)?)
}

fn recent_writes(tx: &mut dyn Tx, write: &CommentWrite) -> Result<usize, RecordsError> {
    let budget = write.author().budget();
    tx.execute(
        "INSERT INTO comment_authors(principal) VALUES (?)
         ON CONFLICT(principal) DO UPDATE SET principal = excluded.principal",
        params![budget],
    )?;
    tx.execute(
        "DELETE FROM comment_writes WHERE principal = ? AND at <= ?",
        params![
            budget,
            write.at_ms.saturating_sub(ArtifactCommentLimits::WINDOW_MS)
        ],
    )?;
    count(
        tx,
        "SELECT CAST(COUNT(*) AS BIGINT) FROM comment_writes WHERE principal = ?",
        params![budget],
    )
}

pub(super) fn write(tx: &mut dyn Tx, write: &CommentWrite) -> Result<CommentWritten, RecordsError> {
    let artifact = write.artifact.to_string();
    let head =
        lock_artifact(tx, &write.artifact)?.ok_or(RecordsError::Refused(Refusal::NotFound))?;
    let ask = write.change.ask().to_string();
    if let Some(row) = tx.query_opt(
        "SELECT thread, reply, ask FROM comment_receipts
         WHERE artifact = ? AND principal = ? AND request = ?",
        params![artifact, write.by.principal_id(), write.by.request_id()],
    )? {
        if row.get::<String>(2)? != ask {
            return Err(RecordsError::Refused(Refusal::RequestConflict));
        }
        let thread: String = row.get(0)?;
        let reply: Option<String> = row.get(1)?;
        return Ok(CommentWritten {
            thread: written(tx, &artifact, &thread, reply.as_deref())?,
            newest: head.newest,
            change: head.change,
            added: false,
        });
    }
    if !write.change.fits(head.newest) {
        return Err(RecordsError::Refused(Refusal::NotFound));
    }
    let recent = recent_writes(tx, write)?;
    let target = write.change.thread().to_string();
    let replies = match &write.change {
        CommentChange::Thread { .. } => None,
        _ if holds_thread(tx, &artifact, &target)? => Some(reply_count(tx, &artifact, &target)?),
        _ => None,
    };
    admit_change(&write.change, thread_count(tx, &artifact)?, replies, recent)
        .map_err(RecordsError::CommentRefused)?;
    let author = write.author();
    let kind = author_kind(author.kind);
    let mut added_reply = None;
    let mut turned = None;
    match &write.change {
        CommentChange::Thread {
            id,
            version,
            anchor,
            text,
        } => {
            let position = next_position(tx, &artifact, None)?;
            tx.execute(
                "INSERT INTO comment_threads(artifact, id, position, version, quote, prefix, suffix,
                                             anchor_start_relpos, anchor_end_relpos,
                                             author_kind, author_person, author_surface,
                                             author_execution, body, created_at, resolved)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
                params![
                    artifact,
                    id.to_string(),
                    position,
                    *version,
                    anchor.as_ref().map(CommentAnchor::quote),
                    anchor.as_ref().map(CommentAnchor::prefix),
                    anchor.as_ref().map(CommentAnchor::suffix),
                    anchor.as_ref().and_then(CommentAnchor::start_relpos),
                    anchor.as_ref().and_then(CommentAnchor::end_relpos),
                    kind,
                    author.person,
                    author.surface,
                    author.execution,
                    text.as_str(),
                    write.at_ms
                ],
            )?;
        }
        CommentChange::Reply { id, text, .. } => {
            let position = next_position(tx, &artifact, Some(&target))?;
            tx.execute(
                "INSERT INTO comment_replies(artifact, thread, id, position, author_kind,
                                             author_person, author_surface, author_execution, body,
                                             created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    artifact,
                    target,
                    id.to_string(),
                    position,
                    kind,
                    author.person,
                    author.surface,
                    author.execution,
                    text.as_str(),
                    write.at_ms
                ],
            )?;
            added_reply = Some(id.to_string());
        }
        CommentChange::Resolve { resolved, .. } => {
            let was = tx
                .query_one(
                    "SELECT resolved FROM comment_threads WHERE artifact = ? AND id = ?",
                    params![artifact, target],
                )?
                .get(0)?;
            turned = Some(thread_turned(&write.change.thread(), was, *resolved));
            tx.execute(
                "UPDATE comment_threads SET resolved = ? WHERE artifact = ? AND id = ?",
                params![*resolved, artifact, target],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO comment_receipts(artifact, principal, request, thread, reply, ask)
         VALUES (?, ?, ?, ?, ?, ?)",
        params![
            artifact,
            write.by.principal_id(),
            write.by.request_id(),
            target,
            added_reply,
            ask
        ],
    )?;
    tx.execute(
        "INSERT INTO comment_writes(principal, at) VALUES (?, ?)",
        params![author.budget(), write.at_ms],
    )?;
    let changed = bump(tx, &head)?;
    if let Some((action, before, after)) = turned {
        let event = Event {
            conversation: None,
            chat_deleted: false,
            by: &write.by,
            at_ms: write.at_ms,
        };
        event.keep(tx, action, changed, Some(&before), Some(&after))?;
    }
    Ok(CommentWritten {
        thread: written(tx, &artifact, &target, added_reply.as_deref())?,
        newest: head.newest,
        change: changed.change,
        added: true,
    })
}

fn written(
    tx: &mut dyn Tx,
    artifact: &str,
    thread: &str,
    replied: Option<&str>,
) -> Result<CommentThread, RecordsError> {
    let row = tx
        .query_opt(
            &format!("SELECT {THREAD_COLUMNS} FROM comment_threads WHERE artifact = ? AND id = ?"),
            params![artifact, thread],
        )?
        .ok_or_else(|| corrupt("a comment that was written"))?;
    let mut head = thread_head(tx, artifact, &row)?;
    if let Some(replied) = replied {
        let row = tx
            .query_opt(
                &format!(
                    "SELECT {REPLY_COLUMNS} FROM comment_replies WHERE artifact = ? AND id = ?"
                ),
                params![artifact, replied],
            )?
            .ok_or_else(|| corrupt("a reply that was written"))?;
        head.replies = vec![reply(&row)?];
    }
    Ok(head)
}
