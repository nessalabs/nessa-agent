use super::{from_i64, require_non_empty, storage_err, to_i64};
use crate::infrastructure::store::unreadable;
use nessa_conversation_core::scorecard::{
    RuleUseRecordSource, RuleUseState, ScorecardStoreError, StoredRuleUse,
};
use nessa_data::local::{
    rusqlite::{params, Connection, Row},
    OpenError,
};

const RULE_USE_COLUMNS: &str = "use_id, org_id, project_id, conversation_id, turn_number, turn_id, tool_call_id, rule_id, rule_rev, state, source, note, at_ms";

pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    connection
        .prepare(&format!(
            "SELECT {RULE_USE_COLUMNS} FROM project_rule_uses LIMIT 0"
        ))
        .map_err(|error| {
            OpenError::Damaged(format!(
                "conversation metadata lacks project_rule_uses columns: {error}"
            ))
        })?;
    Ok(())
}

fn decode_rule_use_row(row: &Row<'_>) -> Result<Option<StoredRuleUse>, ScorecardStoreError> {
    let use_id: String = row.get(0).map_err(storage_err)?;
    let org_id: String = row.get(1).map_err(storage_err)?;
    let project_id: String = row.get(2).map_err(storage_err)?;
    let conversation_id: String = row.get(3).map_err(storage_err)?;
    let turn_number_raw: i64 = row.get(4).map_err(storage_err)?;
    let turn_id: String = row.get(5).map_err(storage_err)?;
    let tool_call_id: Option<String> = row.get(6).map_err(storage_err)?;
    let rule_id: String = row.get(7).map_err(storage_err)?;
    let rule_rev_raw: i64 = row.get(8).map_err(storage_err)?;
    let state_raw: String = row.get(9).map_err(storage_err)?;
    let source_raw: String = row.get(10).map_err(storage_err)?;
    let note: String = row.get(11).map_err(storage_err)?;
    let at_ms_raw: i64 = row.get(12).map_err(storage_err)?;

    let Some(state) = RuleUseState::parse(&state_raw) else {
        let _ = unreadable("project_rule_uses", &use_id);
        return Ok(None);
    };
    let Some(source) = RuleUseRecordSource::parse(&source_raw) else {
        let _ = unreadable("project_rule_uses", &use_id);
        return Ok(None);
    };

    Ok(Some(StoredRuleUse {
        use_id,
        org_id,
        project_id,
        conversation_id,
        turn_number: from_i64(turn_number_raw)?,
        turn_id,
        tool_call_id,
        rule_id,
        rule_rev: from_i64(rule_rev_raw)?,
        state,
        source,
        note,
        at_ms: from_i64(at_ms_raw)?,
    }))
}

pub(super) fn upsert_rule_use_conn(
    connection: &Connection,
    rule_use: &StoredRuleUse,
) -> Result<(), ScorecardStoreError> {
    require_non_empty(&rule_use.use_id, "use_id")?;
    require_non_empty(&rule_use.org_id, "org_id")?;
    require_non_empty(&rule_use.project_id, "project_id")?;
    require_non_empty(&rule_use.conversation_id, "conversation_id")?;
    require_non_empty(&rule_use.turn_id, "turn_id")?;
    require_non_empty(&rule_use.rule_id, "rule_id")?;
    if rule_use.rule_rev == 0 {
        return Err(ScorecardStoreError::InvalidInput(
            "rule_rev must be >= 1".into(),
        ));
    }
    let changed = connection
        .prepare_cached(
            "INSERT INTO project_rule_uses (
                use_id, org_id, project_id, conversation_id, turn_number, turn_id,
                tool_call_id, rule_id, rule_rev, state, source, note, at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (use_id) DO UPDATE SET
                 project_id = excluded.project_id,
                 turn_number = excluded.turn_number,
                 turn_id = excluded.turn_id,
                 tool_call_id = excluded.tool_call_id,
                 rule_id = excluded.rule_id,
                 rule_rev = excluded.rule_rev,
                 state = excluded.state,
                 source = excluded.source,
                 note = excluded.note,
                 at_ms = excluded.at_ms
             WHERE project_rule_uses.org_id = excluded.org_id
               AND project_rule_uses.conversation_id = excluded.conversation_id",
        )
        .map_err(storage_err)?
        .execute(params![
            &rule_use.use_id,
            &rule_use.org_id,
            &rule_use.project_id,
            &rule_use.conversation_id,
            to_i64(rule_use.turn_number)?,
            &rule_use.turn_id,
            rule_use.tool_call_id.as_deref(),
            &rule_use.rule_id,
            to_i64(rule_use.rule_rev)?,
            rule_use.state.as_str(),
            rule_use.source.as_str(),
            &rule_use.note,
            to_i64(rule_use.at_ms)?,
        ])
        .map_err(storage_err)?;
    if changed == 0 {
        return Err(ScorecardStoreError::InvalidInput(
            "use_id belongs to another conversation".into(),
        ));
    }
    Ok(())
}

pub(super) fn list_conversation_rule_uses_conn(
    connection: &Connection,
    org_id: &str,
    conversation_id: &str,
) -> Result<Vec<StoredRuleUse>, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    require_non_empty(conversation_id, "conversation_id")?;
    let sql = format!(
        "SELECT {RULE_USE_COLUMNS}
         FROM project_rule_uses
         WHERE org_id = ?1 AND conversation_id = ?2
         ORDER BY at_ms ASC, use_id ASC"
    );
    let mut statement = connection.prepare_cached(&sql).map_err(storage_err)?;
    let mut rows = statement
        .query(params![org_id, conversation_id])
        .map_err(storage_err)?;
    let mut uses = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        if let Some(decoded) = decode_rule_use_row(row)? {
            uses.push(decoded);
        }
    }
    Ok(uses)
}

pub(super) fn list_project_rule_uses_conn(
    connection: &Connection,
    org_id: &str,
    project_id: &str,
    rule_id: Option<&str>,
) -> Result<Vec<StoredRuleUse>, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    require_non_empty(project_id, "project_id")?;
    let sql = format!(
        "SELECT {RULE_USE_COLUMNS}
         FROM project_rule_uses
         WHERE org_id = ?1
           AND project_id = ?2
           AND (?3 IS NULL OR rule_id = ?3)
         ORDER BY at_ms ASC, use_id ASC"
    );
    let mut statement = connection.prepare_cached(&sql).map_err(storage_err)?;
    let mut rows = statement
        .query(params![org_id, project_id, rule_id])
        .map_err(storage_err)?;
    let mut uses = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        if let Some(decoded) = decode_rule_use_row(row)? {
            uses.push(decoded);
        }
    }
    Ok(uses)
}
