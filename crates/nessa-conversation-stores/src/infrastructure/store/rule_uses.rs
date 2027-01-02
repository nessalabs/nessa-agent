use super::{failed, project_rules, unreadable};
use crate::application::{ConversationError, RuleUseRecordSource, RuleUseState, StoredRuleUse};
use nessa_data::local::{
    rusqlite::{params, Connection, Row, TransactionBehavior},
    OpenError,
};

const COLS: &str = "use_id, org_id, project_id, conversation_id, turn_number, turn_id, tool_call_id, rule_id, rule_rev, state, source, note, at_ms";

pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    connection
        .prepare(&format!("SELECT {COLS} FROM project_rule_uses LIMIT 0"))
        .map_err(|e| {
            OpenError::Damaged(format!(
                "conversation metadata lacks project_rule_uses columns: {e}"
            ))
        })?;
    connection
        .prepare("SELECT answer_attempt, call_pause_ended_at_ms, organization_id, project_id, asked_of, shown_at_ms, settled_by_principal, settled_at_ms, reason, explained_at_ms, changes_json, prediction_json, surface_cause, reopened_ask_id, reopened_by, reopened_at_ms, learn_closed_at_ms, reason_closed_at_ms FROM owner_decisions LIMIT 0")
        .map_err(|e| OpenError::Damaged(format!("conversation metadata lacks decision columns: {e}")))?;
    Ok(())
}

fn to_i64(v: u64) -> Result<i64, ConversationError> {
    i64::try_from(v).map_err(|_| ConversationError::InvalidInput)
}

fn from_i64(v: i64) -> Result<u64, ConversationError> {
    u64::try_from(v).map_err(|_| ConversationError::Metadata)
}

fn non_empty(v: &str) -> Result<(), ConversationError> {
    (!v.trim().is_empty())
        .then_some(())
        .ok_or(ConversationError::InvalidInput)
}

fn decode_row(row: &Row<'_>) -> Result<Option<StoredRuleUse>, ConversationError> {
    let use_id: String = row.get(0).map_err(failed)?;
    let (s_raw, src_raw): (String, String) =
        (row.get(9).map_err(failed)?, row.get(10).map_err(failed)?);
    let (Some(state), Some(source)) = (
        RuleUseState::parse(&s_raw),
        RuleUseRecordSource::parse(&src_raw),
    ) else {
        unreadable("project_rule_uses", &use_id);
        return Ok(None);
    };
    Ok(Some(StoredRuleUse {
        use_id,
        org_id: row.get(1).map_err(failed)?,
        project_id: row.get(2).map_err(failed)?,
        conversation_id: row.get(3).map_err(failed)?,
        turn_number: from_i64(row.get(4).map_err(failed)?)?,
        turn_id: row.get(5).map_err(failed)?,
        tool_call_id: row.get(6).map_err(failed)?,
        rule_id: row.get(7).map_err(failed)?,
        rule_rev: from_i64(row.get(8).map_err(failed)?)?,
        state,
        source,
        note: row.get(11).map_err(failed)?,
        at_ms: from_i64(row.get(12).map_err(failed)?)?,
    }))
}

pub(super) fn upsert_rule_use(
    connection: &Connection,
    u: &StoredRuleUse,
) -> Result<(), ConversationError> {
    for f in [
        &u.use_id,
        &u.org_id,
        &u.project_id,
        &u.conversation_id,
        &u.turn_id,
        &u.rule_id,
    ] {
        non_empty(f)?;
    }
    if u.rule_rev == 0 {
        return Err(ConversationError::InvalidInput);
    }
    let changed = connection
        .prepare_cached(
            "INSERT INTO project_rule_uses (use_id, org_id, project_id, conversation_id, turn_number, turn_id, tool_call_id, rule_id, rule_rev, state, source, note, at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (use_id) DO UPDATE SET
                 project_id = excluded.project_id, turn_number = excluded.turn_number, turn_id = excluded.turn_id,
                 tool_call_id = excluded.tool_call_id, rule_id = excluded.rule_id, rule_rev = excluded.rule_rev,
                 state = excluded.state, source = excluded.source, note = excluded.note, at_ms = excluded.at_ms
             WHERE project_rule_uses.org_id = excluded.org_id AND project_rule_uses.conversation_id = excluded.conversation_id",
        )
        .map_err(failed)?
        .execute(params![
            &u.use_id, &u.org_id, &u.project_id, &u.conversation_id, to_i64(u.turn_number)?, &u.turn_id,
            u.tool_call_id.as_deref(), &u.rule_id, to_i64(u.rule_rev)?, u.state.as_str(), u.source.as_str(), &u.note, to_i64(u.at_ms)?,
        ])
        .map_err(failed)?;
    (changed > 0)
        .then_some(())
        .ok_or(ConversationError::InvalidInput)
}

pub(super) fn list_conversation_rule_uses(
    connection: &Connection,
    org_id: &str,
    conversation_id: &str,
) -> Result<Vec<StoredRuleUse>, ConversationError> {
    non_empty(org_id)?;
    non_empty(conversation_id)?;
    let mut stmt = connection
        .prepare_cached(&format!("SELECT {COLS} FROM project_rule_uses WHERE org_id = ?1 AND conversation_id = ?2 ORDER BY at_ms ASC, use_id ASC"))
        .map_err(failed)?;
    let mut rows = stmt
        .query(params![org_id, conversation_id])
        .map_err(failed)?;
    let mut uses = Vec::new();
    while let Some(row) = rows.next().map_err(failed)? {
        if let Some(decoded) = decode_row(row)? {
            uses.push(decoded);
        }
    }
    Ok(uses)
}

pub(super) fn delete_project_decisions(
    connection: &mut Connection,
    org: &str,
    project_id: &str,
) -> Result<usize, ConversationError> {
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    project_rules::delete_project_rule_rows(&tx, org, project_id)?;
    tx.prepare_cached("DELETE FROM project_rule_uses WHERE org_id = ?1 AND project_id = ?2")
        .map_err(failed)?
        .execute(params![org, project_id])
        .map_err(failed)?;
    let n = tx
        .prepare_cached(
            "DELETE FROM owner_decisions WHERE organization_id = ?1 AND project_id = ?2",
        )
        .map_err(failed)?
        .execute(params![org, project_id])
        .map_err(failed)?;
    tx.commit().map_err(failed)?;
    Ok(n)
}

pub(super) fn delete_decision(
    connection: &Connection,
    org: &str,
    principal: &str,
    ask_id: &str,
) -> Result<bool, ConversationError> {
    let n = connection
        .prepare_cached("DELETE FROM owner_decisions WHERE organization_id = ?1 AND asked_of = ?2 AND ask_id = ?3")
        .map_err(failed)?
        .execute(params![org, principal, ask_id])
        .map_err(failed)?;
    Ok(n > 0)
}
