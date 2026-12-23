use std::collections::HashMap;

use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::decision_explain::cut_utf8_prefix;
use nessa_conversation_core::decision_helper::{
    MAX_DECISION_CHANGES, MAX_HELPER_NOTES, MAX_HELPER_NOTE_BYTES, MAX_HELPER_NOTE_SOURCE_BYTES,
};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::OwnerAsk;

use super::{decode_decision_log_row, next_revision, read, unreadable, DECISION_LOG_COLUMNS};
use nessa_auth::domain::Owner;

use crate::application::{
    ConversationError, DecisionChangeRecord, DueScreeningAsk, HelperConversationBinding,
    HelperNoteWrite, HelperTurnKind, OwedHelperTurn, OwedHelperTurns, StoredDecisionLogRow,
    StoredHelperNote, StoredHelperNotes, StoredHelperQueue, SurfaceScreeningUpdate,
};

const MAX_OWED_TURNS_READ: usize = 32;
const MAX_QUEUE_LISTED: usize = 64;

fn failed(error: nessa_local_database::rusqlite::Error) -> ConversationError {
    tracing::warn!(%error, "decision helper store query failed");
    ConversationError::Metadata
}

fn to_i64(value: u64) -> Result<i64, ConversationError> {
    i64::try_from(value).map_err(|_| ConversationError::InvalidInput)
}

fn from_i64(value: i64) -> Result<u64, ConversationError> {
    u64::try_from(value).map_err(|_| ConversationError::Metadata)
}

pub(super) fn parse_prediction_choice(raw: Option<&str>) -> Option<u8> {
    let parsed: serde_json::Value = serde_json::from_str(raw?).ok()?;
    let option = parsed
        .get("option")
        .or_else(|| parsed.get("choice"))
        .or_else(|| parsed.get("choiceIndex"))?
        .as_u64()?;
    u8::try_from(option).ok()
}

pub(super) fn channel_helper(
    connection: &Connection,
    organization: &str,
    project_id: &str,
    owner: &str,
) -> Result<Option<ConversationId>, ConversationError> {
    let raw: Option<String> = connection
        .prepare_cached(
            "SELECT h.conversation_id
             FROM channel_helpers AS h
             WHERE h.organization_id = ?1 AND h.project_id = ?2 AND h.owner_id = ?3
               AND NOT EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = h.conversation_id)",
        )
        .map_err(failed)?
        .query_row(params![organization, project_id, owner], |row| row.get(0))
        .optional()
        .map_err(failed)?;
    raw.map(|id| ConversationId::new(&id).map_err(|_| ConversationError::Metadata))
        .transpose()
}

pub(super) fn register_channel_helper(
    connection: &mut Connection,
    organization: &str,
    project_id: &str,
    owner: &str,
    conversation_id: &ConversationId,
    created_at_ms: u64,
) -> Result<ConversationId, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    tx.prepare_cached(
        "DELETE FROM channel_helpers
         WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3
           AND EXISTS (SELECT 1 FROM deletions AS d WHERE d.conversation_id = channel_helpers.conversation_id)",
    )
    .map_err(failed)?
    .execute(params![organization, project_id, owner])
    .map_err(failed)?;
    tx.prepare_cached(
        "INSERT OR IGNORE INTO channel_helpers
            (organization_id, project_id, owner_id, conversation_id, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .map_err(failed)?
    .execute(params![
        organization,
        project_id,
        owner,
        conversation_id.to_string(),
        to_i64(created_at_ms)?,
    ])
    .map_err(failed)?;
    let chosen: String = tx
        .prepare_cached(
            "SELECT conversation_id FROM channel_helpers
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3",
        )
        .map_err(failed)?
        .query_row(params![organization, project_id, owner], |row| row.get(0))
        .map_err(failed)?;
    tx.commit().map_err(failed)?;
    ConversationId::new(&chosen).map_err(|_| ConversationError::Metadata)
}

pub(super) fn channel_helpers_in_project(
    connection: &Connection,
    organization: &str,
    project_id: &str,
) -> Result<Vec<ConversationId>, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT conversation_id FROM channel_helpers
             WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(params![organization, project_id], |row| {
            row.get::<_, String>(0)
        })
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    rows.into_iter()
        .map(|id| ConversationId::new(&id).map_err(|_| ConversationError::Metadata))
        .collect()
}

pub(super) fn helper_project_for_conversation(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> Result<Option<HelperConversationBinding>, ConversationError> {
    let row: Option<(String, String, String)> = connection
        .prepare_cached(
            "SELECT organization_id, project_id, owner_id
             FROM channel_helpers
             WHERE conversation_id = ?1",
        )
        .map_err(failed)?
        .query_row([conversation_id.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
        .map_err(failed)?;
    match row {
        None => Ok(None),
        Some((org, project_id, owner)) => Ok(Some(HelperConversationBinding {
            organization_id: OrganizationId::new(org).map_err(|_| ConversationError::Metadata)?,
            project_id,
            owner_id: PrincipalId::new(owner).map_err(|_| ConversationError::Metadata)?,
        })),
    }
}

pub(super) fn due_screening_asks(
    connection: &Connection,
) -> Result<Vec<DueScreeningAsk>, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT d.conversation_id, d.organization_id, d.project_id, d.ask, d.screening_deadline_ms
             FROM owner_decisions AS d
             WHERE d.shown_at_ms IS NULL AND d.outcome IS NULL AND d.screening_deadline_ms IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = d.conversation_id)
             ORDER BY d.screening_deadline_ms ASC",
        )
        .map_err(failed)?;
    let raw = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    let mut out = Vec::with_capacity(raw.len());
    for (conv_id, org_id, project_id, ask_json, deadline_ms) in raw {
        let (Ok(conversation_id), Ok(organization_id), Ok(ask), Ok(deadline_ms)) = (
            ConversationId::new(&conv_id),
            OrganizationId::new(org_id),
            serde_json::from_str::<OwnerAsk>(&ask_json),
            from_i64(deadline_ms),
        ) else {
            unreadable("owner_decisions", &conv_id);
            continue;
        };
        out.push(DueScreeningAsk {
            conversation_id,
            organization_id,
            project_id,
            ask,
            deadline_ms,
        });
    }
    Ok(out)
}

pub(super) fn surface_screening_ask(
    connection: &mut Connection,
    update: SurfaceScreeningUpdate,
) -> Result<Option<(OwnerAsk, Owner)>, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let conv_str = update.conversation_id.to_string();
    let existing: Option<(String, Option<i64>, Option<String>)> = tx
        .prepare_cached(
            "SELECT ask, shown_at_ms, outcome
             FROM owner_decisions
             WHERE conversation_id = ?1 AND ask_id = ?2",
        )
        .map_err(failed)?
        .query_row(params![&conv_str, &update.ask_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
        .map_err(failed)?;
    let Some((ask_json, shown_at_ms, outcome)) = existing else {
        return Ok(None);
    };
    if shown_at_ms.is_some() || outcome.is_some() {
        return Ok(None);
    }
    let mut ask: OwnerAsk =
        serde_json::from_str(&ask_json).map_err(|_| ConversationError::Metadata)?;
    ask.shown_at_ms = Some(update.shown_at_ms);
    ask.screening_deadline_ms = None;
    if let Some(stakes) = update.stakes.clone() {
        ask.stakes = Some(stakes);
    }
    if let Some(why_you) = update.why_you.clone() {
        ask.why_you = Some(why_you);
    }
    ask.check().map_err(|_| ConversationError::InvalidInput)?;
    let next_ask_json = serde_json::to_string(&ask).map_err(|_| ConversationError::Metadata)?;
    let shown_i64 = to_i64(update.shown_at_ms)?;
    let changed = tx
        .prepare_cached(
            "UPDATE owner_decisions
             SET shown_at_ms = ?3,
                 surface_cause = ?9,
                 screening_stakes = COALESCE(?4, screening_stakes),
                 screening_why_you = COALESCE(?5, screening_why_you),
                 screening_note = COALESCE(?6, screening_note),
                 prediction_json = COALESCE(?7, prediction_json),
                 ask = ?8
             WHERE conversation_id = ?1 AND ask_id = ?2
               AND shown_at_ms IS NULL AND outcome IS NULL",
        )
        .map_err(failed)?
        .execute(params![
            &conv_str,
            &update.ask_id,
            shown_i64,
            update.stakes.as_deref(),
            update.why_you.as_deref(),
            update.screening_note.as_deref(),
            update.prediction_json.as_deref(),
            &next_ask_json,
            update.cause.as_str(),
        ])
        .map_err(failed)?;
    if changed == 0 {
        return Ok(None);
    }
    let conversation = read(&tx, &update.conversation_id)?.ok_or(ConversationError::Metadata)?;
    if conversation.deletion().is_some() {
        return Err(ConversationError::Deleted);
    }
    let shown = tx
        .prepare_cached(
            "UPDATE summaries SET ask = ?2
             WHERE conversation_id = ?1 AND json_extract(ask, '$.askId') = ?3",
        )
        .map_err(failed)?
        .execute(params![&conv_str, &next_ask_json, &update.ask_id])
        .map_err(failed)?;
    if shown != 1 {
        return Err(ConversationError::Metadata);
    }
    let revision = next_revision(&tx, conversation.owner(), false)?;
    tx.prepare_cached("UPDATE conversations SET change_revision = ?1 WHERE id = ?2")
        .map_err(failed)?
        .execute(params![revision, &conv_str])
        .map_err(failed)?;
    tx.commit().map_err(failed)?;
    Ok(Some((ask, conversation.owner().clone())))
}

pub(super) fn record_screening_prediction(
    connection: &Connection,
    conversation_id: &ConversationId,
    ask_id: &str,
    screening_note: Option<&str>,
    prediction_json: Option<&str>,
) -> Result<bool, ConversationError> {
    let changed = connection
        .prepare_cached(
            "UPDATE owner_decisions
             SET screening_note = COALESCE(?3, screening_note),
                 prediction_json = COALESCE(?4, prediction_json)
             WHERE conversation_id = ?1 AND ask_id = ?2",
        )
        .map_err(failed)?
        .execute(params![
            conversation_id.to_string(),
            ask_id,
            screening_note,
            prediction_json,
        ])
        .map_err(failed)?;
    Ok(changed > 0)
}

pub(super) fn record_decision_change(
    connection: &mut Connection,
    conversation_id: &ConversationId,
    ask_id: &str,
    change: DecisionChangeRecord,
) -> Result<bool, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let kept: Option<String> = tx
        .prepare_cached(
            "SELECT changes_json FROM owner_decisions
             WHERE conversation_id = ?1 AND ask_id = ?2
               AND json_extract(outcome, '$.state') = 'decided'",
        )
        .map_err(failed)?
        .query_row(params![conversation_id.to_string(), ask_id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(failed)?;
    let Some(kept) = kept else {
        return Err(ConversationError::AskNotSettled);
    };
    let mut changes: Vec<DecisionChangeRecord> =
        serde_json::from_str(&kept).map_err(|_| ConversationError::Metadata)?;
    if changes
        .iter()
        .any(|each| each.execution == change.execution)
    {
        return Ok(false);
    }
    let place = changes.partition_point(|each| each.at_ms <= change.at_ms);
    if place == 0 && changes.len() >= MAX_DECISION_CHANGES {
        return Ok(false);
    }
    changes.insert(place, change);
    let over = changes.len().saturating_sub(MAX_DECISION_CHANGES);
    changes.drain(..over);
    let changes = serde_json::to_string(&changes).map_err(|_| ConversationError::Metadata)?;
    tx.prepare_cached(
        "UPDATE owner_decisions SET changes_json = ?3
         WHERE conversation_id = ?1 AND ask_id = ?2",
    )
    .map_err(failed)?
    .execute(params![conversation_id.to_string(), ask_id, changes])
    .map_err(failed)?;
    tx.commit().map_err(failed)?;
    Ok(true)
}

pub(super) fn changed_decisions(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> Result<HashMap<String, String>, ConversationError> {
    connection
        .prepare_cached(
            "SELECT json_extract(change.value, '$.execution'), ask_id
             FROM owner_decisions, json_each(changes_json) AS change
             WHERE conversation_id = ?1",
        )
        .map_err(failed)?
        .query_map([conversation_id.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(failed)?
        .collect::<Result<_, _>>()
        .map_err(failed)
}

pub(super) fn record_follow_up(
    connection: &Connection,
    conversation_id: &ConversationId,
    execution: &str,
    ask_id: &str,
) -> Result<(), ConversationError> {
    connection
        .prepare_cached(
            "INSERT OR IGNORE INTO decision_follow_ups (conversation_id, execution, ask_id)
             VALUES (?1, ?2, ?3)",
        )
        .map_err(failed)?
        .execute(params![conversation_id.to_string(), execution, ask_id])
        .map_err(failed)?;
    Ok(())
}

pub(super) fn follow_ups(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> Result<HashMap<String, Vec<String>>, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT execution, ask_id FROM decision_follow_ups WHERE conversation_id = ?1",
        )
        .map_err(failed)?;
    let mut rows = statement
        .query([conversation_id.to_string()])
        .map_err(failed)?;
    let mut named: HashMap<String, Vec<String>> = HashMap::new();
    while let Some(row) = rows.next().map_err(failed)? {
        named
            .entry(row.get(0).map_err(failed)?)
            .or_default()
            .push(row.get(1).map_err(failed)?);
    }
    Ok(named)
}

pub(super) fn withdraw_decision_change(
    connection: &mut Connection,
    conversation_id: &ConversationId,
    execution: &str,
) -> Result<Option<String>, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let Some(ask_id) = changed_decisions(&tx, conversation_id)?.remove(execution) else {
        return Ok(None);
    };
    tx.prepare_cached(
        "UPDATE owner_decisions SET changes_json = (
             SELECT json_group_array(json(change.value)) FROM json_each(changes_json) AS change
             WHERE json_extract(change.value, '$.execution') <> ?3)
         WHERE conversation_id = ?1 AND ask_id = ?2",
    )
    .map_err(failed)?
    .execute(params![conversation_id.to_string(), ask_id, execution])
    .map_err(failed)?;
    tx.commit().map_err(failed)?;
    Ok(Some(ask_id))
}

fn owed_where(kind: HelperTurnKind) -> (&'static str, &'static str) {
    match kind {
        HelperTurnKind::Learn => (
            "learn_closed_at_ms",
            "learn_closed_at_ms IS NULL AND outcome IS NOT NULL
             AND json_extract(outcome, '$.state') IN ('decided', 'returned')",
        ),
        HelperTurnKind::Reason => (
            "reason_closed_at_ms",
            "reason_closed_at_ms IS NULL AND reason IS NOT NULL",
        ),
    }
}

fn decision_rows(
    connection: &Connection,
    sql: &str,
    values: impl nessa_local_database::rusqlite::Params,
) -> Result<Vec<StoredDecisionLogRow>, ConversationError> {
    let mut statement = connection.prepare_cached(sql).map_err(failed)?;
    let mut rows = statement.query(values).map_err(failed)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next().map_err(failed)? {
        found.extend(decode_decision_log_row(row)?);
    }
    Ok(found)
}

pub(super) fn owed_helper_turns(
    connection: &Connection,
    kind: HelperTurnKind,
    after: i64,
) -> Result<OwedHelperTurns, ConversationError> {
    let (_, still_owed) = owed_where(kind);
    let sql = format!(
        "SELECT {DECISION_LOG_COLUMNS}
         FROM owner_decisions
         WHERE rowid > ?1 AND {still_owed}
           AND NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = owner_decisions.conversation_id)
         ORDER BY rowid
         LIMIT {MAX_OWED_TURNS_READ}"
    );
    let mut statement = connection.prepare_cached(&sql).map_err(failed)?;
    let mut rows = statement.query([after]).map_err(failed)?;
    let mut turns = Vec::new();
    let mut read = 0;
    let mut last = after;
    while let Some(row) = rows.next().map_err(failed)? {
        read += 1;
        last = row.get(0).map_err(failed)?;
        turns.extend(decode_decision_log_row(row)?.map(|row| OwedHelperTurn { kind, row }));
    }
    Ok(OwedHelperTurns {
        turns,
        next: (read == MAX_OWED_TURNS_READ).then_some(last),
    })
}

pub(super) fn close_helper_turn(
    connection: &Connection,
    conversation_id: &ConversationId,
    ask_id: &str,
    kind: HelperTurnKind,
    at_ms: u64,
) -> Result<bool, ConversationError> {
    let (closed, still_owed) = owed_where(kind);
    let changed = connection
        .prepare_cached(&format!(
            "UPDATE owner_decisions SET {closed} = ?3
             WHERE conversation_id = ?1 AND ask_id = ?2 AND {still_owed}"
        ))
        .map_err(failed)?
        .execute(params![conversation_id.to_string(), ask_id, to_i64(at_ms)?])
        .map_err(failed)?;
    Ok(changed > 0)
}

pub(super) fn claim_reopening(
    connection: &Connection,
    reopen: &crate::application::ReopenReturnedAsk,
) -> Result<bool, ConversationError> {
    let changed = connection
        .prepare_cached(
            "UPDATE owner_decisions
             SET reopened_ask_id = ?3, reopened_by = ?4, reopened_at_ms = ?5
             WHERE conversation_id = ?1 AND ask_id = ?2
               AND reopened_ask_id IS NULL
               AND json_extract(outcome, '$.state') = 'returned'
               AND json_extract(outcome, '$.settledBy') = 'helper'",
        )
        .map_err(failed)?
        .execute(params![
            reopen.conversation_id.to_string(),
            &reopen.ask_id,
            &reopen.reopened_ask_id,
            reopen.reopened_by.as_str(),
            to_i64(reopen.reopened_at_ms)?,
        ])
        .map_err(failed)?;
    Ok(changed > 0)
}

pub(super) fn helper_queue(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_id: Option<&str>,
    answered_since_ms: u64,
) -> Result<StoredHelperQueue, ConversationError> {
    let screening: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*)
             FROM owner_decisions AS d
             WHERE d.organization_id = ?1
               AND d.asked_of = ?2
               AND (?3 IS NULL OR d.project_id = ?3)
               AND d.shown_at_ms IS NULL
               AND d.outcome IS NULL
               AND NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = d.conversation_id)",
        )
        .map_err(failed)?
        .query_row(params![organization, owner, project_id], |row| row.get(0))
        .map_err(failed)?;
    let mut returned = decision_rows(
        connection,
        &format!(
            "SELECT {DECISION_LOG_COLUMNS}
             FROM owner_decisions
             WHERE organization_id = ?1
               AND asked_of = ?2
               AND (?3 IS NULL OR project_id = ?3)
               AND reopened_ask_id IS NULL
               AND json_extract(outcome, '$.state') = 'returned'
               AND json_extract(outcome, '$.settledBy') = 'helper'
               AND NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = owner_decisions.conversation_id)
             ORDER BY settled_at_ms DESC, rowid DESC
             LIMIT {}",
            MAX_QUEUE_LISTED + 1
        ),
        params![organization, owner, project_id],
    )?;
    let mut answered = decision_rows(
        connection,
        &format!(
            "SELECT {DECISION_LOG_COLUMNS}
             FROM owner_decisions
             WHERE organization_id = ?1
               AND asked_of = ?2
               AND (?3 IS NULL OR project_id = ?3)
               AND settled_at_ms >= ?4
               AND changes_json = '[]'
               AND json_extract(outcome, '$.state') = 'decided'
               AND json_extract(outcome, '$.settledBy') = 'helper'
               AND NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = owner_decisions.conversation_id)
             ORDER BY settled_at_ms DESC, rowid DESC
             LIMIT {}",
            MAX_QUEUE_LISTED + 1
        ),
        params![organization, owner, project_id, to_i64(answered_since_ms)?],
    )?;
    let truncated = returned.len() > MAX_QUEUE_LISTED || answered.len() > MAX_QUEUE_LISTED;
    returned.truncate(MAX_QUEUE_LISTED);
    answered.truncate(MAX_QUEUE_LISTED);
    Ok(StoredHelperQueue {
        screening: from_i64(screening)?,
        returned,
        answered,
        truncated,
    })
}

pub(super) fn list_helper_notes(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_id: Option<&str>,
) -> Result<StoredHelperNotes, ConversationError> {
    let mut statement = connection
        .prepare_cached(
            "SELECT project_id, note_id, text, source, topic_key, rule_id, rule_rev,
                    source_ask_id, created_at_ms, updated_at_ms
             FROM helper_notes
             WHERE organization_id = ?1
               AND owner_id = ?2
               AND (?3 IS NULL OR project_id = ?3)
             ORDER BY updated_at_ms DESC, note_id ASC
             LIMIT ?4",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(
            params![organization, owner, project_id, MAX_HELPER_NOTES as i64 + 1],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            },
        )
        .map_err(failed)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    let mut notes = Vec::with_capacity(rows.len());
    for (
        project_id,
        note_id,
        text,
        source,
        topic_key,
        rule_id,
        rule_rev,
        source_ask_id,
        created_at_ms,
        updated_at_ms,
    ) in rows
    {
        notes.push(StoredHelperNote {
            project_id,
            note_id,
            text,
            source,
            topic_key,
            rule_id,
            rule_rev: rule_rev.map(from_i64).transpose()?,
            source_ask_id,
            created_at_ms: from_i64(created_at_ms)?,
            updated_at_ms: from_i64(updated_at_ms)?,
        });
    }
    let truncated = notes.len() > MAX_HELPER_NOTES;
    notes.truncate(MAX_HELPER_NOTES);
    Ok(StoredHelperNotes { notes, truncated })
}

pub(super) fn upsert_helper_note(
    connection: &mut Connection,
    write: HelperNoteWrite,
) -> Result<StoredHelperNote, ConversationError> {
    let text = cut_utf8_prefix(&write.text, MAX_HELPER_NOTE_BYTES)
        .ok_or(ConversationError::InvalidInput)?
        .to_owned();
    let source = cut_utf8_prefix(&write.source, MAX_HELPER_NOTE_SOURCE_BYTES)
        .ok_or(ConversationError::InvalidInput)?
        .to_owned();
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    let existing: Option<String> = tx
        .prepare_cached(
            "SELECT note_id FROM helper_notes
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3 AND note_id = ?4",
        )
        .map_err(failed)?
        .query_row(
            params![
                write.organization_id.as_str(),
                &write.project_id,
                write.owner_id.as_str(),
                write.note_id.as_deref(),
            ],
            |row| row.get(0),
        )
        .optional()
        .map_err(failed)?;
    let is_new = existing.is_none();
    let note_id = existing.unwrap_or(write.new_note_id);
    if is_new {
        let count: i64 = tx
            .prepare_cached(
                "SELECT COUNT(*) FROM helper_notes
                 WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3",
            )
            .map_err(failed)?
            .query_row(
                params![
                    write.organization_id.as_str(),
                    &write.project_id,
                    write.owner_id.as_str(),
                ],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if usize::try_from(count).unwrap_or(MAX_HELPER_NOTES) >= MAX_HELPER_NOTES {
            tx.prepare_cached(
                "DELETE FROM helper_notes
                 WHERE rowid IN (
                    SELECT rowid FROM helper_notes
                    WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3
                    ORDER BY updated_at_ms ASC, note_id ASC
                    LIMIT 1
                 )",
            )
            .map_err(failed)?
            .execute(params![
                write.organization_id.as_str(),
                &write.project_id,
                write.owner_id.as_str(),
            ])
            .map_err(failed)?;
        }
    }
    let at_i64 = to_i64(write.at_ms)?;
    tx.prepare_cached(
        "INSERT INTO helper_notes (
            organization_id, project_id, owner_id, note_id,
            text, source, topic_key, rule_id, rule_rev, source_ask_id,
            created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, ?8, ?9, ?9)
         ON CONFLICT (organization_id, project_id, owner_id, note_id) DO UPDATE SET
            text = excluded.text,
            source = excluded.source,
            topic_key = COALESCE(excluded.topic_key, helper_notes.topic_key),
            source_ask_id = COALESCE(excluded.source_ask_id, helper_notes.source_ask_id),
            updated_at_ms = excluded.updated_at_ms",
    )
    .map_err(failed)?
    .execute(params![
        write.organization_id.as_str(),
        &write.project_id,
        write.owner_id.as_str(),
        &note_id,
        &text,
        &source,
        write.topic_key.as_deref(),
        write.source_ask_id.as_deref(),
        at_i64,
    ])
    .map_err(failed)?;
    let stored = tx
        .prepare_cached(
            "SELECT project_id, note_id, text, source, topic_key, rule_id, rule_rev,
                    source_ask_id, created_at_ms, updated_at_ms
             FROM helper_notes
             WHERE organization_id = ?1 AND project_id = ?2 AND owner_id = ?3 AND note_id = ?4",
        )
        .map_err(failed)?
        .query_row(
            params![
                write.organization_id.as_str(),
                &write.project_id,
                write.owner_id.as_str(),
                &note_id,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            },
        )
        .map_err(failed)?;
    tx.commit().map_err(failed)?;
    Ok(StoredHelperNote {
        project_id: stored.0,
        note_id: stored.1,
        text: stored.2,
        source: stored.3,
        topic_key: stored.4,
        rule_id: stored.5,
        rule_rev: stored.6.map(from_i64).transpose()?,
        source_ask_id: stored.7,
        created_at_ms: from_i64(stored.8)?,
        updated_at_ms: from_i64(stored.9)?,
    })
}

pub(super) fn delete_helper_note(
    connection: &Connection,
    organization: &str,
    owner: &str,
    project_id: Option<&str>,
    note_id: &str,
) -> Result<Option<String>, ConversationError> {
    connection
        .prepare_cached(
            "DELETE FROM helper_notes
             WHERE organization_id = ?1 AND owner_id = ?2 AND note_id = ?3
               AND (?4 IS NULL OR project_id = ?4)
             RETURNING project_id",
        )
        .map_err(failed)?
        .query_row(params![organization, owner, note_id, project_id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(failed)
}

pub(super) fn convert_notes_to_rule_pointer(
    connection: &Connection,
    pointer: &crate::application::HelperNoteRulePointer,
) -> Result<u64, ConversationError> {
    if pointer.topic_key.is_empty() {
        return Ok(0);
    }
    let pointer_text = cut_utf8_prefix(
        &format!(
            "Rule ({} rev {}): {}",
            pointer.rule_id, pointer.rule_rev, pointer.rule_text
        ),
        MAX_HELPER_NOTE_BYTES,
    )
    .unwrap_or(&pointer.rule_id)
    .to_owned();
    let changed = connection
        .prepare_cached(
            "UPDATE helper_notes
             SET rule_id = ?4,
                 rule_rev = ?5,
                 text = ?6,
                 updated_at_ms = ?7
             WHERE organization_id = ?1 AND project_id = ?2 AND topic_key = ?3
               AND (?8 IS NULL OR owner_id = ?8)",
        )
        .map_err(failed)?
        .execute(params![
            pointer.organization_id.as_str(),
            &pointer.project_id,
            &pointer.topic_key,
            &pointer.rule_id,
            to_i64(pointer.rule_rev)?,
            &pointer_text,
            to_i64(pointer.at_ms)?,
            pointer.owner_id.as_ref().map(PrincipalId::as_str),
        ])
        .map_err(failed)?;
    Ok(u64::try_from(changed).unwrap_or(0))
}
