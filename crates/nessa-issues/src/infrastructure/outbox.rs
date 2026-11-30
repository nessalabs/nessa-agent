//! The relay's side of `issue_note_outbox` (nessa-agent#1540). The comment
//! and assignment-ending transactions in `store.rs` write and recall rows;
//! this file only moves a row the relay holds, each move one transaction
//! guarded by the row's state and assignment.
use super::store::{failed, unreadable, LocalIssueStore};
use crate::application::{
    IssueFuture, NoteOutbox, OpenLead, OutboxRow, OutboxState, Reowed, StoreError,
};
use crate::domain::{AssignmentId, CommentBody, EntryId, IssueId, IssueNumber, Owner, ThreadId};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::rusqlite::{params, OptionalExtension, Row};
use serde_json::Value;

const ROW: &str = "SELECT o.entry_id, o.organization_id, o.owner_id, o.issue, i.number, \
                   o.assignment_id, o.thread, o.actor_principal, o.actor_surface, e.body, \
                   o.state, o.attempts, o.next_attempt_at, o.updated_at, o.tried \
                   FROM issue_note_outbox o \
                   JOIN issues i ON i.id = o.issue \
                   JOIN entries e ON e.id = o.entry_id";

type Raw = (
    String,
    String,
    String,
    String,
    i64,
    i64,
    String,
    String,
    String,
    String,
    String,
    i64,
    i64,
    i64,
    i64,
);

fn raw(row: &Row<'_>) -> nessa_local_database::rusqlite::Result<Raw> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
    ))
}

fn decode(raw: Raw) -> Result<OutboxRow, StoreError> {
    let (
        entry,
        organization,
        owner,
        issue,
        number,
        assignment,
        thread,
        actor_principal,
        actor_surface,
        body,
        state,
        attempts,
        next_attempt_at,
        updated_at,
        tried,
    ) = raw;
    let body: Value = serde_json::from_str(&body).map_err(|_| unreadable("outbox comment"))?;
    let body = body
        .get("body")
        .and_then(Value::as_str)
        .and_then(|body| CommentBody::new(body).ok())
        .ok_or_else(|| unreadable("outbox comment"))?;
    Ok(OutboxRow {
        entry: EntryId::new(&entry).map_err(|_| unreadable("outbox entry"))?,
        owner: Owner::new(
            OrganizationId::new(organization).map_err(|_| unreadable("outbox owner"))?,
            PrincipalId::new(owner).map_err(|_| unreadable("outbox owner"))?,
        ),
        issue: IssueId::new(&issue).map_err(|_| unreadable("outbox issue"))?,
        number: u32::try_from(number)
            .ok()
            .and_then(|number| IssueNumber::new(number).ok())
            .ok_or_else(|| unreadable("outbox number"))?,
        assignment: AssignmentId(assignment),
        thread: ThreadId::new(&thread).map_err(|_| unreadable("outbox thread"))?,
        actor_principal: PrincipalId::new(actor_principal)
            .map_err(|_| unreadable("outbox actor"))?,
        actor_surface,
        body,
        state: OutboxState::parse(&state).ok_or_else(|| unreadable("outbox state"))?,
        attempts: u32::try_from(attempts).unwrap_or(u32::MAX),
        tried: tried != 0,
        next_attempt_at,
        updated_at,
    })
}

fn limit(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl NoteOutbox for LocalIssueStore {
    fn due(&self, now: i64, count: usize) -> IssueFuture<'_, Vec<OutboxRow>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "{ROW} WHERE o.state IN ('owed', 'recall', 'dead') AND o.next_attempt_at <= ?1 \
                     ORDER BY o.next_attempt_at, o.entry_id LIMIT ?2"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(params![now, limit(count)], raw)
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter().map(decode).collect()
        })
    }

    fn left_before(&self, before: i64, count: usize) -> IssueFuture<'_, Vec<OutboxRow>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(&format!(
                    "{ROW} WHERE o.state = 'left' AND o.updated_at <= ?1 \
                     ORDER BY o.updated_at, o.entry_id LIMIT ?2"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(params![before, limit(count)], raw)
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter().map(decode).collect()
        })
    }

    fn mark_tried(&self, entry: EntryId, assignment: AssignmentId) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_note_outbox SET tried = 1 \
                     WHERE entry_id = ?1 AND assignment_id = ?2 AND state = 'owed'",
                    params![entry.as_str(), assignment.0],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn mark_left(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_note_outbox SET state = 'left', updated_at = ?3, \
                     attempts = attempts + 1 \
                     WHERE entry_id = ?1 AND assignment_id = ?2 AND state = 'owed'",
                    params![entry.as_str(), assignment.0, now],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn mark_dead(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        now: i64,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_note_outbox SET state = 'dead', updated_at = ?3, \
                     next_attempt_at = ?3 \
                     WHERE entry_id = ?1 AND assignment_id = ?2 AND state IN ('owed', 'left')",
                    params![entry.as_str(), assignment.0, now],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn reopen(&self, entry: EntryId, assignment: AssignmentId, now: i64) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_note_outbox SET state = 'owed', updated_at = ?3, \
                     next_attempt_at = ?3 \
                     WHERE entry_id = ?1 AND assignment_id = ?2 AND state = 'left'",
                    params![entry.as_str(), assignment.0, now],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn reowe(&self, entry: EntryId, now: i64) -> IssueFuture<'_, Reowed> {
        self.run(move |connection| {
            let transaction = connection.transaction().map_err(failed)?;
            let recalled: Option<(String, i64)> = transaction
                .query_row(
                    "SELECT issue, assignment_id FROM issue_note_outbox \
                     WHERE entry_id = ?1 AND state = 'recall'",
                    params![entry.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(failed)?;
            let Some((issue, from)) = recalled else {
                return Ok(Reowed::Unchanged);
            };
            let lead: Option<(i64, String)> = transaction
                .query_row(
                    "SELECT assignment_id, thread FROM assignments \
                     WHERE issue = ?1 AND role = 'lead' AND ended_at IS NULL",
                    params![issue],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(failed)?;
            let reowed = match lead {
                Some((assignment, thread)) if assignment != from => {
                    let assignment = AssignmentId(assignment);
                    let thread = ThreadId::new(&thread).map_err(|_| unreadable("lead thread"))?;
                    transaction
                        .execute(
                            "UPDATE issue_note_outbox SET state = 'owed', assignment_id = ?2, \
                             thread = ?3, attempts = 0, tried = 0, next_attempt_at = ?4, updated_at = ?4 \
                             WHERE entry_id = ?1",
                            params![entry.as_str(), assignment.0, thread.as_str(), now],
                        )
                        .map_err(failed)?;
                    Reowed::Owed { assignment, thread }
                }
                _ => {
                    transaction
                        .execute(
                            "DELETE FROM issue_note_outbox WHERE entry_id = ?1",
                            params![entry.as_str()],
                        )
                        .map_err(failed)?;
                    Reowed::Dropped
                }
            };
            transaction.commit().map_err(failed)?;
            Ok(reowed)
        })
    }

    fn settle(
        &self,
        entry: EntryId,
        assignment: AssignmentId,
        from: OutboxState,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "DELETE FROM issue_note_outbox \
                     WHERE entry_id = ?1 AND assignment_id = ?2 AND state = ?3",
                    params![entry.as_str(), assignment.0, from.as_str()],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn defer(&self, entry: EntryId, at: i64, now: i64) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            connection
                .execute(
                    "UPDATE issue_note_outbox SET next_attempt_at = ?2, updated_at = ?3, \
                     attempts = attempts + 1 WHERE entry_id = ?1",
                    params![entry.as_str(), at, now],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn lead_open(&self, assignment: AssignmentId, thread: ThreadId) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM assignments WHERE assignment_id = ?1 \
                     AND thread = ?2 AND role = 'lead' AND ended_at IS NULL)",
                    params![assignment.0, thread.as_str()],
                    |row| row.get(0),
                )
                .map_err(failed)
        })
    }

    fn open_leads(&self, after: AssignmentId, count: usize) -> IssueFuture<'_, Vec<OpenLead>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT i.organization_id, i.owner_id, a.issue, a.assignment_id, a.thread \
                     FROM assignments a JOIN issues i ON i.id = a.issue \
                     WHERE a.role = 'lead' AND a.ended_at IS NULL AND a.assignment_id > ?1 \
                     ORDER BY a.assignment_id LIMIT ?2",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![after.0, limit(count)], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            rows.into_iter()
                .map(|(organization, owner, issue, assignment, thread)| {
                    Ok(OpenLead {
                        owner: Owner::new(
                            OrganizationId::new(organization)
                                .map_err(|_| unreadable("lead owner"))?,
                            PrincipalId::new(owner).map_err(|_| unreadable("lead owner"))?,
                        ),
                        issue: IssueId::new(&issue).map_err(|_| unreadable("lead issue"))?,
                        assignment: AssignmentId(assignment),
                        thread: ThreadId::new(&thread).map_err(|_| unreadable("lead thread"))?,
                    })
                })
                .collect()
        })
    }
}
