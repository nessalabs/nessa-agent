use nessa_conversation_core::ConversationId;
use nessa_data::local::rusqlite::{params, Connection};

use super::super::{decode_decision_log_row, DECISION_LOG_COLUMNS};
use super::{failed, to_i64};
use crate::application::{
    ConversationError, HelperTurnClaim, HelperTurnKind, OwedHelperTurn, OwedHelperTurns,
};

const MAX_OWED_TURNS_READ: usize = 32;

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

pub(in super::super) fn owed_helper_turns(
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

pub(in super::super) fn close_helper_turn(
    connection: &Connection,
    conversation_id: &ConversationId,
    ask_id: &str,
    claim: HelperTurnClaim,
    at_ms: u64,
) -> Result<bool, ConversationError> {
    let at = to_i64(at_ms)?;
    let conv = conversation_id.to_string();
    let changed = match claim {
        HelperTurnClaim::Learn {
            change_count: 0, ..
        } => {
            let (closed, still_owed) = owed_where(HelperTurnKind::Learn);
            connection
                .prepare_cached(&format!(
                    "UPDATE owner_decisions SET {closed} = ?3
                     WHERE conversation_id = ?1 AND ask_id = ?2 AND {still_owed}
                       AND changes_json = '[]'"
                ))
                .map_err(failed)?
                .execute(params![conv, ask_id, at])
                .map_err(failed)?
        }
        HelperTurnClaim::Learn {
            change_count,
            latest_execution,
        } => {
            let (closed, still_owed) = owed_where(HelperTurnKind::Learn);
            let count = i64::try_from(change_count).map_err(|_| ConversationError::InvalidInput)?;
            let path = format!("$[{}].execution", change_count - 1);
            connection
                .prepare_cached(&format!(
                    "UPDATE owner_decisions SET {closed} = ?3
                     WHERE conversation_id = ?1 AND ask_id = ?2 AND {still_owed}
                       AND json_array_length(changes_json) = ?4
                       AND json_extract(changes_json, ?5) IS ?6"
                ))
                .map_err(failed)?
                .execute(params![
                    conv,
                    ask_id,
                    at,
                    count,
                    path,
                    latest_execution.as_deref()
                ])
                .map_err(failed)?
        }
        HelperTurnClaim::Reason { reason } => {
            let (closed, still_owed) = owed_where(HelperTurnKind::Reason);
            connection
                .prepare_cached(&format!(
                    "UPDATE owner_decisions SET {closed} = ?3
                     WHERE conversation_id = ?1 AND ask_id = ?2 AND {still_owed}
                       AND reason IS ?4"
                ))
                .map_err(failed)?
                .execute(params![conv, ask_id, at, reason.as_deref()])
                .map_err(failed)?
        }
    };
    Ok(changed > 0)
}
