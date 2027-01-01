use super::{from_i64, require_non_empty, storage_err, to_i64};
use crate::infrastructure::store::unreadable;
use nessa_conversation_core::{
    project_rules::rules_are_personal,
    scorecard::{
        MarkSteersSentResult, ScorecardStoreError, SteerAskQuery, SteerKind, SteerKindFilter,
        SteerOriginFilter, SteerPageResult, SteerPlaceFilter, StoredSteer, StoredSteerSendRequest,
    },
};
use nessa_data::local::{
    rusqlite::{
        params, params_from_iter, types::Value as SqlValue, Connection, OptionalExtension, Row,
        TransactionBehavior,
    },
    OpenError,
};
use nessa_trace_core::steers::SteerOriginKind;

const STEER_COLUMNS: &str = "steer_id, org_id, project_id, owner_id, conversation_id, chat_title, turn_id, turn_number, kind, origin_kind, origin_detail, words, before_text, target_text, after_text, at_ms, sent_at_ms, evaluated_at_ms";

pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    connection
        .prepare(&format!(
            "SELECT {STEER_COLUMNS} FROM conversation_steers LIMIT 0"
        ))
        .map_err(|error| {
            OpenError::Damaged(format!(
                "conversation metadata lacks conversation_steers columns: {error}"
            ))
        })?;
    connection
        .prepare(
            "SELECT request_id, org_id, owner_id, started_conversation_id, created_at_ms FROM steer_send_requests LIMIT 0",
        )
        .map_err(|error| {
            OpenError::Damaged(format!(
                "conversation metadata lacks steer_send_requests columns: {error}"
            ))
        })?;
    Ok(())
}

fn decode_steer_row(row: &Row<'_>) -> Result<Option<StoredSteer>, ScorecardStoreError> {
    let steer_id: String = row.get(0).map_err(storage_err)?;
    let org_id: String = row.get(1).map_err(storage_err)?;
    let project_id: String = row.get(2).map_err(storage_err)?;
    let owner_id: String = row.get(3).map_err(storage_err)?;
    let conversation_id: String = row.get(4).map_err(storage_err)?;
    let chat_title: String = row.get(5).map_err(storage_err)?;
    let turn_id: String = row.get(6).map_err(storage_err)?;
    let turn_number_raw: i64 = row.get(7).map_err(storage_err)?;
    let kind_raw: String = row.get(8).map_err(storage_err)?;
    let origin_kind: String = row.get(9).map_err(storage_err)?;
    let origin_detail: Option<String> = row.get(10).map_err(storage_err)?;
    let words: Option<String> = row.get(11).map_err(storage_err)?;
    let before_text: String = row.get(12).map_err(storage_err)?;
    let target_text: Option<String> = row.get(13).map_err(storage_err)?;
    let after_text: Option<String> = row.get(14).map_err(storage_err)?;
    let at_ms_raw: i64 = row.get(15).map_err(storage_err)?;
    let sent_at_raw: Option<i64> = row.get(16).map_err(storage_err)?;
    let evaluated_at_raw: Option<i64> = row.get(17).map_err(storage_err)?;

    let Some(kind) = SteerKind::parse(&kind_raw) else {
        let _ = unreadable("conversation_steers", &steer_id);
        return Ok(None);
    };
    if SteerOriginKind::parse(&origin_kind).is_none() {
        let _ = unreadable("conversation_steers", &steer_id);
        return Ok(None);
    }

    Ok(Some(StoredSteer {
        steer_id,
        org_id,
        project_id,
        owner_id,
        conversation_id,
        chat_title,
        turn_id,
        turn_number: from_i64(turn_number_raw)?,
        kind,
        origin_kind,
        origin_detail,
        words,
        before_text,
        target_text,
        after_text,
        at_ms: from_i64(at_ms_raw)?,
        sent_at_ms: sent_at_raw.map(from_i64).transpose()?,
        evaluated_at_ms: evaluated_at_raw.map(from_i64).transpose()?,
    }))
}

pub(super) fn upsert_steer_conn(
    connection: &Connection,
    steer: &StoredSteer,
) -> Result<(), ScorecardStoreError> {
    require_non_empty(&steer.steer_id, "steer_id")?;
    require_non_empty(&steer.org_id, "org_id")?;
    require_non_empty(&steer.project_id, "project_id")?;
    require_non_empty(&steer.owner_id, "owner_id")?;
    require_non_empty(&steer.conversation_id, "conversation_id")?;
    require_non_empty(&steer.turn_id, "turn_id")?;
    let Some(origin) = SteerOriginKind::parse(&steer.origin_kind) else {
        return Err(ScorecardStoreError::InvalidInput(format!(
            "invalid steer origin_kind: {}",
            steer.origin_kind
        )));
    };
    let changed = connection
        .prepare_cached(
            "INSERT INTO conversation_steers (
                steer_id, org_id, project_id, owner_id, conversation_id, chat_title,
                turn_id, turn_number, kind, origin_kind, origin_detail, words,
                before_text, target_text, after_text, at_ms, sent_at_ms, evaluated_at_ms
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT (steer_id) DO UPDATE SET
                 project_id = excluded.project_id,
                 owner_id = excluded.owner_id,
                 chat_title = CASE
                     WHEN length(conversation_steers.chat_title) > 0 THEN conversation_steers.chat_title
                     ELSE excluded.chat_title
                 END,
                 turn_id = excluded.turn_id,
                 turn_number = excluded.turn_number,
                 kind = excluded.kind,
                 origin_kind = excluded.origin_kind,
                 origin_detail = COALESCE(excluded.origin_detail, conversation_steers.origin_detail),
                 words = COALESCE(excluded.words, conversation_steers.words),
                 before_text = excluded.before_text,
                 target_text = COALESCE(excluded.target_text, conversation_steers.target_text),
                 after_text = COALESCE(excluded.after_text, conversation_steers.after_text),
                 at_ms = excluded.at_ms,
                 sent_at_ms = COALESCE(conversation_steers.sent_at_ms, excluded.sent_at_ms),
                 evaluated_at_ms = COALESCE(conversation_steers.evaluated_at_ms, excluded.evaluated_at_ms)
             WHERE conversation_steers.org_id = excluded.org_id
               AND conversation_steers.conversation_id = excluded.conversation_id",
        )
        .map_err(storage_err)?
        .execute(params![
            &steer.steer_id,
            &steer.org_id,
            &steer.project_id,
            &steer.owner_id,
            &steer.conversation_id,
            &steer.chat_title,
            &steer.turn_id,
            to_i64(steer.turn_number)?,
            steer.kind.as_str(),
            origin.as_str(),
            steer.origin_detail.as_deref(),
            steer.words.as_deref(),
            &steer.before_text,
            steer.target_text.as_deref(),
            steer.after_text.as_deref(),
            to_i64(steer.at_ms)?,
            steer.sent_at_ms.map(to_i64).transpose()?,
            steer.evaluated_at_ms.map(to_i64).transpose()?,
        ])
        .map_err(storage_err)?;
    if changed == 0 {
        return Err(ScorecardStoreError::InvalidInput(
            "steer_id belongs to another conversation".into(),
        ));
    }
    Ok(())
}

pub(super) fn update_steer_after_text_conn(
    connection: &Connection,
    steer_id: &str,
    words: Option<&str>,
    after_text: Option<&str>,
) -> Result<bool, ScorecardStoreError> {
    require_non_empty(steer_id, "steer_id")?;
    let changed = connection
        .prepare_cached(
            "UPDATE conversation_steers
             SET words = COALESCE(?2, words),
                 after_text = COALESCE(?3, after_text)
             WHERE steer_id = ?1",
        )
        .map_err(storage_err)?
        .execute(params![steer_id, words, after_text])
        .map_err(storage_err)?;
    Ok(changed > 0)
}

pub(super) fn update_latest_unanswered_stop_steer_conn(
    connection: &Connection,
    conversation_id: &str,
    words: Option<&str>,
    after_text: &str,
) -> Result<bool, ScorecardStoreError> {
    require_non_empty(conversation_id, "conversation_id")?;
    let changed = connection
        .prepare_cached(
            "UPDATE conversation_steers
             SET words = COALESCE(?2, words),
                 after_text = ?3
             WHERE steer_id = (
                 SELECT steer_id
                 FROM conversation_steers
                 WHERE conversation_id = ?1
                   AND kind = 'stopped'
                   AND after_text IS NULL
                 ORDER BY at_ms DESC, steer_id DESC
                 LIMIT 1
             )",
        )
        .map_err(storage_err)?
        .execute(params![conversation_id, words, after_text])
        .map_err(storage_err)?;
    Ok(changed > 0)
}

pub(super) fn update_steers_chat_title_conn(
    connection: &Connection,
    conversation_id: &str,
    chat_title: &str,
) -> Result<usize, ScorecardStoreError> {
    require_non_empty(conversation_id, "conversation_id")?;
    connection
        .prepare_cached(
            "UPDATE conversation_steers
             SET chat_title = ?2
             WHERE conversation_id = ?1",
        )
        .map_err(storage_err)?
        .execute(params![conversation_id, chat_title])
        .map_err(storage_err)
}

fn build_steer_filter(
    query: &SteerAskQuery,
) -> Result<(String, Vec<SqlValue>), ScorecardStoreError> {
    require_non_empty(&query.org_id, "org_id")?;
    let mut clauses = vec![
        "org_id = ?".to_owned(),
        "NOT EXISTS (SELECT 1 FROM deletions AS del WHERE del.conversation_id = conversation_steers.conversation_id)".to_owned(),
    ];
    let mut values = vec![SqlValue::Text(query.org_id.clone())];

    match &query.place {
        SteerPlaceFilter::Chat { conversation_id } => {
            require_non_empty(conversation_id, "conversation_id")?;
            clauses.push("conversation_id = ?".to_owned());
            values.push(SqlValue::Text(conversation_id.clone()));
        }
        SteerPlaceFilter::Project { project_id } => {
            require_non_empty(project_id, "project_id")?;
            clauses.push("project_id = ?".to_owned());
            values.push(SqlValue::Text(project_id.clone()));
            if rules_are_personal(project_id) {
                require_non_empty(&query.owner_id, "owner_id")?;
                clauses.push("owner_id = ?".to_owned());
                values.push(SqlValue::Text(query.owner_id.clone()));
            }
        }
        SteerPlaceFilter::Everywhere => {
            require_non_empty(&query.owner_id, "owner_id")?;
            clauses.push("owner_id = ?".to_owned());
            values.push(SqlValue::Text(query.owner_id.clone()));
        }
    }

    match query.kind {
        SteerKindFilter::Any => {}
        SteerKindFilter::Specific(kind) => {
            clauses.push("kind = ?".to_owned());
            values.push(SqlValue::Text(kind.as_str().to_owned()));
        }
    }

    match &query.origin {
        SteerOriginFilter::Any => {}
        SteerOriginFilter::HumanOnly => {
            clauses.push("origin_kind IN ('person', 'grant')".to_owned());
        }
        SteerOriginFilter::Specific(raw) => {
            let Some(origin) = SteerOriginKind::parse(raw) else {
                return Err(ScorecardStoreError::InvalidInput(format!(
                    "invalid steer origin filter: {raw}"
                )));
            };
            clauses.push("origin_kind = ?".to_owned());
            values.push(SqlValue::Text(origin.as_str().to_owned()));
        }
    }

    if let Some(since_ms) = query.since_ms {
        clauses.push("at_ms >= ?".to_owned());
        values.push(SqlValue::Integer(to_i64(since_ms)?));
    }

    if query.unsent_only {
        clauses.push("sent_at_ms IS NULL".to_owned());
    }

    Ok((clauses.join(" AND "), values))
}

pub(super) fn query_steers_conn(
    connection: &mut Connection,
    query: &SteerAskQuery,
) -> Result<SteerPageResult, ScorecardStoreError> {
    let (mut where_sql, mut values) = build_steer_filter(query)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(storage_err)?;

    if let Some(cursor_id) = query.after_cursor.as_deref() {
        if cursor_id.trim().is_empty() {
            return Ok(SteerPageResult::Moved);
        }
        let mut cursor_values = values.clone();
        cursor_values.push(SqlValue::Text(cursor_id.to_owned()));
        let check_sql =
            format!("SELECT at_ms FROM conversation_steers WHERE {where_sql} AND steer_id = ?");
        let found_at: Option<i64> = tx
            .prepare(&check_sql)
            .map_err(storage_err)?
            .query_row(params_from_iter(cursor_values.iter()), |row| row.get(0))
            .optional()
            .map_err(storage_err)?;
        let Some(cursor_at_ms) = found_at else {
            return Ok(SteerPageResult::Moved);
        };
        where_sql.push_str(" AND (at_ms < ? OR (at_ms = ? AND steer_id < ?))");
        values.push(SqlValue::Integer(cursor_at_ms));
        values.push(SqlValue::Integer(cursor_at_ms));
        values.push(SqlValue::Text(cursor_id.to_owned()));
    }

    if query.limit == 0 {
        return Ok(SteerPageResult::Page {
            items: Vec::new(),
            more: None,
        });
    }

    let count_sql = format!("SELECT COUNT(*) FROM conversation_steers WHERE {where_sql}");
    let total_raw: i64 = tx
        .prepare(&count_sql)
        .map_err(storage_err)?
        .query_row(params_from_iter(values.iter()), |row| row.get(0))
        .map_err(storage_err)?;
    let total = usize::try_from(from_i64(total_raw)?).unwrap_or(usize::MAX);

    let limit_i64 = i64::try_from(query.limit).unwrap_or(i64::MAX);
    let mut page_values = values;
    page_values.push(SqlValue::Integer(limit_i64));
    let select_sql = format!(
        "SELECT {STEER_COLUMNS}
         FROM conversation_steers
         WHERE {where_sql}
         ORDER BY at_ms DESC, steer_id DESC
         LIMIT ?"
    );
    let mut statement = tx.prepare(&select_sql).map_err(storage_err)?;
    let mut rows = statement
        .query(params_from_iter(page_values.iter()))
        .map_err(storage_err)?;
    let mut items = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        if let Some(decoded) = decode_steer_row(row)? {
            items.push(decoded);
        }
    }
    drop(rows);
    drop(statement);
    tx.commit().map_err(storage_err)?;

    let left = total.saturating_sub(items.len());
    let more = if left > 0 {
        items.last().map(|last| (left, last.steer_id.clone()))
    } else {
        None
    };
    Ok(SteerPageResult::Page { items, more })
}

pub(super) fn get_steers_by_ids_conn(
    connection: &Connection,
    org_id: &str,
    steer_ids: &[String],
) -> Result<Vec<StoredSteer>, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    if steer_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = std::iter::repeat_n("?", steer_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT {STEER_COLUMNS}
         FROM conversation_steers
         WHERE org_id = ? AND steer_id IN ({placeholders})
         ORDER BY at_ms DESC, steer_id DESC"
    );
    let mut values = Vec::with_capacity(steer_ids.len() + 1);
    values.push(SqlValue::Text(org_id.to_owned()));
    for id in steer_ids {
        values.push(SqlValue::Text(id.clone()));
    }
    let mut statement = connection.prepare(&sql).map_err(storage_err)?;
    let mut rows = statement
        .query(params_from_iter(values.iter()))
        .map_err(storage_err)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().map_err(storage_err)? {
        if let Some(steer) = decode_steer_row(row)? {
            result.push(steer);
        }
    }
    Ok(result)
}

pub(super) fn count_conversation_steers_conn(
    connection: &Connection,
    org_id: &str,
    conversation_id: &str,
) -> Result<u64, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    require_non_empty(conversation_id, "conversation_id")?;
    let count: i64 = connection
        .prepare_cached(
            "SELECT COUNT(*) FROM conversation_steers WHERE org_id = ?1 AND conversation_id = ?2",
        )
        .map_err(storage_err)?
        .query_row(params![org_id, conversation_id], |row| row.get(0))
        .map_err(storage_err)?;
    from_i64(count)
}

pub(super) fn find_steer_send_request_conn(
    connection: &Connection,
    org_id: &str,
    owner_id: &str,
    request_id: &str,
) -> Result<Option<StoredSteerSendRequest>, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    require_non_empty(owner_id, "owner_id")?;
    require_non_empty(request_id, "request_id")?;
    let row = connection
        .prepare_cached(
            "SELECT started_conversation_id, created_at_ms
             FROM steer_send_requests
             WHERE org_id = ?1 AND owner_id = ?2 AND request_id = ?3",
        )
        .map_err(storage_err)?
        .query_row(params![org_id, owner_id, request_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .optional()
        .map_err(storage_err)?;
    row.map(|(started_conversation_id, created_raw)| {
        Ok(StoredSteerSendRequest {
            request_id: request_id.to_owned(),
            org_id: org_id.to_owned(),
            owner_id: owner_id.to_owned(),
            started_conversation_id,
            created_at_ms: from_i64(created_raw)?,
        })
    })
    .transpose()
}

pub(super) fn mark_steers_sent_conn(
    connection: &mut Connection,
    org_id: &str,
    owner_id: &str,
    request_id: &str,
    started_conversation_id: &str,
    steer_ids: &[String],
    sent_at_ms: u64,
) -> Result<MarkSteersSentResult, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    require_non_empty(owner_id, "owner_id")?;
    require_non_empty(request_id, "request_id")?;
    require_non_empty(started_conversation_id, "started_conversation_id")?;
    let sent_i64 = to_i64(sent_at_ms)?;

    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage_err)?;
    if let Some(existing) = find_steer_send_request_conn(&tx, org_id, owner_id, request_id)? {
        return Ok(MarkSteersSentResult::Existing {
            started_conversation_id: existing.started_conversation_id,
            created_at_ms: existing.created_at_ms,
        });
    }

    tx.prepare_cached(
        "INSERT INTO steer_send_requests (
            request_id, org_id, owner_id, started_conversation_id, created_at_ms
         )
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .map_err(storage_err)?
    .execute(params![
        request_id,
        org_id,
        owner_id,
        started_conversation_id,
        sent_i64,
    ])
    .map_err(storage_err)?;

    let mut updated_count = 0usize;
    if !steer_ids.is_empty() {
        let mut statement = tx
            .prepare_cached(
                "UPDATE conversation_steers
                 SET sent_at_ms = ?1
                 WHERE org_id = ?2 AND steer_id = ?3",
            )
            .map_err(storage_err)?;
        for steer_id in steer_ids {
            updated_count += statement
                .execute(params![sent_i64, org_id, steer_id])
                .map_err(storage_err)?;
        }
    }

    tx.commit().map_err(storage_err)?;
    Ok(MarkSteersSentResult::Recorded {
        started_conversation_id: started_conversation_id.to_owned(),
        updated_count,
    })
}

pub(super) fn mark_steers_evaluated_conn(
    connection: &mut Connection,
    org_id: &str,
    steer_ids: &[String],
    evaluated_at_ms: u64,
) -> Result<usize, ScorecardStoreError> {
    require_non_empty(org_id, "org_id")?;
    if steer_ids.is_empty() {
        return Ok(0);
    }
    let eval_i64 = to_i64(evaluated_at_ms)?;
    let tx = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage_err)?;
    let mut updated = 0usize;
    {
        let mut statement = tx
            .prepare_cached(
                "UPDATE conversation_steers
                 SET evaluated_at_ms = ?1
                 WHERE org_id = ?2 AND steer_id = ?3",
            )
            .map_err(storage_err)?;
        for steer_id in steer_ids {
            updated += statement
                .execute(params![eval_i64, org_id, steer_id])
                .map_err(storage_err)?;
        }
    }
    tx.commit().map_err(storage_err)?;
    Ok(updated)
}
