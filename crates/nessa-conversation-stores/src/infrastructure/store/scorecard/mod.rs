mod rule_uses;
mod steers;

use super::{failed, LocalConversationStore};
use crate::application::{ConversationError, ConversationFuture};
use nessa_conversation_core::scorecard::{
    MarkSteersSentResult, ScorecardStore, ScorecardStoreError, SteerAskQuery, SteerPageResult,
    StoredRuleUse, StoredSteer, StoredSteerSendRequest,
};
use nessa_data::local::{
    rusqlite::{params, Connection},
    OpenError,
};

pub(super) fn validate_shape(connection: &Connection) -> Result<(), OpenError> {
    steers::validate_shape(connection)?;
    rule_uses::validate_shape(connection)?;
    Ok(())
}

pub(super) fn delete_project_scorecard_rows(
    connection: &Connection,
    organization: &str,
    project_id: &str,
) -> Result<(), ConversationError> {
    connection
        .prepare_cached("DELETE FROM project_rule_uses WHERE org_id = ?1 AND project_id = ?2")
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    connection
        .prepare_cached("DELETE FROM conversation_steers WHERE org_id = ?1 AND project_id = ?2")
        .map_err(failed)?
        .execute(params![organization, project_id])
        .map_err(failed)?;
    Ok(())
}

pub(super) fn to_i64(value: u64) -> Result<i64, ScorecardStoreError> {
    i64::try_from(value)
        .map_err(|_| ScorecardStoreError::InvalidInput("timestamp exceeds i64".into()))
}

pub(super) fn from_i64(value: i64) -> Result<u64, ScorecardStoreError> {
    u64::try_from(value)
        .map_err(|_| ScorecardStoreError::Storage("negative integer in unsigned column".into()))
}

pub(super) fn storage_err(error: nessa_data::local::rusqlite::Error) -> ScorecardStoreError {
    tracing::error!(%error, "scorecard metadata query failed");
    ScorecardStoreError::Storage(error.to_string())
}

pub(super) fn require_non_empty(
    value: &str,
    field: &'static str,
) -> Result<(), ScorecardStoreError> {
    if value.trim().is_empty() {
        return Err(ScorecardStoreError::InvalidInput(format!(
            "{field} must not be empty"
        )));
    }
    Ok(())
}

fn to_conv_err(error: ScorecardStoreError) -> ConversationError {
    match error {
        ScorecardStoreError::InvalidInput(_) => ConversationError::InvalidInput,
        ScorecardStoreError::Storage(_) => ConversationError::Metadata,
    }
}

impl LocalConversationStore {
    fn with_scorecard_conn<T>(
        &self,
        work: impl FnOnce(&mut Connection) -> Result<T, ScorecardStoreError>,
    ) -> Result<T, ScorecardStoreError> {
        let mut connection = self
            .connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        work(&mut connection)
    }

    pub fn upsert_steer_async(&self, steer: StoredSteer) -> ConversationFuture<'_, ()> {
        self.run(move |conn| steers::upsert_steer_conn(conn, &steer).map_err(to_conv_err))
    }

    pub fn query_steers_async(
        &self,
        query: SteerAskQuery,
    ) -> ConversationFuture<'_, SteerPageResult> {
        self.run(move |conn| steers::query_steers_conn(conn, &query).map_err(to_conv_err))
    }

    pub fn mark_steers_sent_async(
        &self,
        org_id: String,
        owner_id: String,
        request_id: String,
        started_conversation_id: String,
        steer_ids: Vec<String>,
        sent_at_ms: u64,
    ) -> ConversationFuture<'_, MarkSteersSentResult> {
        self.run(move |conn| {
            steers::mark_steers_sent_conn(
                conn,
                &org_id,
                &owner_id,
                &request_id,
                &started_conversation_id,
                &steer_ids,
                sent_at_ms,
            )
            .map_err(to_conv_err)
        })
    }

    pub fn mark_steers_evaluated_async(
        &self,
        org_id: String,
        steer_ids: Vec<String>,
        evaluated_at_ms: u64,
    ) -> ConversationFuture<'_, usize> {
        self.run(move |conn| {
            steers::mark_steers_evaluated_conn(conn, &org_id, &steer_ids, evaluated_at_ms)
                .map_err(to_conv_err)
        })
    }

    pub fn upsert_rule_use_async(&self, rule_use: StoredRuleUse) -> ConversationFuture<'_, ()> {
        self.run(move |conn| rule_uses::upsert_rule_use_conn(conn, &rule_use).map_err(to_conv_err))
    }

    pub fn list_conversation_rule_uses_async(
        &self,
        org_id: String,
        conversation_id: String,
    ) -> ConversationFuture<'_, Vec<StoredRuleUse>> {
        self.run(move |conn| {
            rule_uses::list_conversation_rule_uses_conn(conn, &org_id, &conversation_id)
                .map_err(to_conv_err)
        })
    }

    pub fn list_project_rule_uses_async(
        &self,
        org_id: String,
        project_id: String,
        rule_id: Option<String>,
    ) -> ConversationFuture<'_, Vec<StoredRuleUse>> {
        self.run(move |conn| {
            rule_uses::list_project_rule_uses_conn(conn, &org_id, &project_id, rule_id.as_deref())
                .map_err(to_conv_err)
        })
    }
}

impl ScorecardStore for LocalConversationStore {
    fn upsert_steer(&self, steer: &StoredSteer) -> Result<(), ScorecardStoreError> {
        self.with_scorecard_conn(|conn| steers::upsert_steer_conn(conn, steer))
    }

    fn update_steer_after_text(
        &self,
        steer_id: &str,
        words: Option<&str>,
        after_text: Option<&str>,
    ) -> Result<bool, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::update_steer_after_text_conn(conn, steer_id, words, after_text)
        })
    }

    fn update_latest_unanswered_stop_steer(
        &self,
        conversation_id: &str,
        words: Option<&str>,
        after_text: &str,
    ) -> Result<bool, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::update_latest_unanswered_stop_steer_conn(
                conn,
                conversation_id,
                words,
                after_text,
            )
        })
    }

    fn update_steers_chat_title(
        &self,
        conversation_id: &str,
        chat_title: &str,
    ) -> Result<usize, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::update_steers_chat_title_conn(conn, conversation_id, chat_title)
        })
    }

    fn query_steers(&self, query: &SteerAskQuery) -> Result<SteerPageResult, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| steers::query_steers_conn(conn, query))
    }

    fn get_steers_by_ids(
        &self,
        org_id: &str,
        steer_ids: &[String],
    ) -> Result<Vec<StoredSteer>, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| steers::get_steers_by_ids_conn(conn, org_id, steer_ids))
    }

    fn count_conversation_steers(
        &self,
        org_id: &str,
        conversation_id: &str,
    ) -> Result<u64, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::count_conversation_steers_conn(conn, org_id, conversation_id)
        })
    }

    fn find_steer_send_request(
        &self,
        org_id: &str,
        owner_id: &str,
        request_id: &str,
    ) -> Result<Option<StoredSteerSendRequest>, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::find_steer_send_request_conn(conn, org_id, owner_id, request_id)
        })
    }

    fn mark_steers_sent(
        &self,
        org_id: &str,
        owner_id: &str,
        request_id: &str,
        started_conversation_id: &str,
        steer_ids: &[String],
        sent_at_ms: u64,
    ) -> Result<MarkSteersSentResult, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::mark_steers_sent_conn(
                conn,
                org_id,
                owner_id,
                request_id,
                started_conversation_id,
                steer_ids,
                sent_at_ms,
            )
        })
    }

    fn mark_steers_evaluated(
        &self,
        org_id: &str,
        steer_ids: &[String],
        evaluated_at_ms: u64,
    ) -> Result<usize, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            steers::mark_steers_evaluated_conn(conn, org_id, steer_ids, evaluated_at_ms)
        })
    }

    fn upsert_rule_use(&self, rule_use: &StoredRuleUse) -> Result<(), ScorecardStoreError> {
        self.with_scorecard_conn(|conn| rule_uses::upsert_rule_use_conn(conn, rule_use))
    }

    fn list_conversation_rule_uses(
        &self,
        org_id: &str,
        conversation_id: &str,
    ) -> Result<Vec<StoredRuleUse>, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            rule_uses::list_conversation_rule_uses_conn(conn, org_id, conversation_id)
        })
    }

    fn list_project_rule_uses(
        &self,
        org_id: &str,
        project_id: &str,
        rule_id: Option<&str>,
    ) -> Result<Vec<StoredRuleUse>, ScorecardStoreError> {
        self.with_scorecard_conn(|conn| {
            rule_uses::list_project_rule_uses_conn(conn, org_id, project_id, rule_id)
        })
    }
}
