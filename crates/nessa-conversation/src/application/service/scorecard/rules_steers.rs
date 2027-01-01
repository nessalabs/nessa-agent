use super::{
    ConversationCaller, ConversationError, ConversationService, ScorecardPart, ScorecardRule,
    ScorecardSteer, ScorecardSteerAsk, ScorecardSteerPlace,
};
use nessa_chat_ports::scorecard::{
    build_steer_ask_query, project_scorecard_rules, project_steer_page,
    snapshot_needs_confirmed_rules,
};
use nessa_conversation_core::{scorecard::ScorecardAction, ConversationId};

impl ConversationService {
    pub async fn scorecard_rules(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
    ) -> Result<Vec<ScorecardRule>, ConversationError> {
        let _admission = self.admit().await?;
        let target = self
            .authorize_scorecard(&caller, &session_id, ScorecardAction::Rules, None)
            .await?;
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let stored_uses = match self.scorecard_store() {
            Some(store) => store
                .list_conversation_rule_uses(
                    target.record.organization().as_str(),
                    &session_id.to_string(),
                )
                .map_err(|_| ConversationError::Unavailable)?,
            None => Vec::new(),
        };
        let confirmed = if snapshot_needs_confirmed_rules(snapshot.as_ref(), &stored_uses) {
            self.confirmed_project_rule_contexts(&session_id)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        Ok(project_scorecard_rules(
            snapshot.as_ref(),
            &stored_uses,
            &confirmed,
        ))
    }

    pub async fn scorecard_steers(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardSteerAsk,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, ConversationError> {
        self.query_scorecard_steers(caller, session_id, ask, None, limit)
            .await
    }

    pub async fn scorecard_more_steers(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardSteerAsk,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, ConversationError> {
        if after.trim().is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        self.query_scorecard_steers(caller, session_id, ask, Some(after), limit)
            .await
    }

    async fn query_scorecard_steers(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardSteerAsk,
        after_cursor: Option<String>,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 {
            return Err(ConversationError::InvalidInput);
        }
        let action = match ask.place {
            ScorecardSteerPlace::Chat => ScorecardAction::SteersChat,
            ScorecardSteerPlace::Project => ScorecardAction::SteersProject,
            ScorecardSteerPlace::Everywhere => ScorecardAction::SteersEverywhere,
        };
        let target = self
            .authorize_scorecard(&caller, &session_id, action, None)
            .await?;
        let store = self
            .scorecard_store()
            .ok_or(ConversationError::MethodUnavailable)?;
        let now_ms = self.inner.clock.unix_milliseconds();
        let query = build_steer_ask_query(
            (
                target.record.organization().as_str().to_owned(),
                target.catalogue_owner_id,
                target.project_id,
            ),
            &session_id,
            &ask,
            after_cursor,
            limit,
            now_ms,
        )
        .ok_or(ConversationError::InvalidInput)?;
        let page = store
            .query_steers(&query)
            .map_err(|_| ConversationError::Unavailable)?;
        project_steer_page(page).ok_or(ConversationError::ScorecardMoved)
    }

    pub async fn mark_steers_evaluated(
        &self,
        caller: ConversationCaller,
        project_id: Option<String>,
        steer_ids: Vec<String>,
    ) -> Result<u32, ConversationError> {
        let _admission = self.admit().await?;
        if steer_ids.is_empty() || steer_ids.len() > 500 {
            return Err(ConversationError::InvalidInput);
        }
        let scope = self
            .authorize_mark_steers_evaluated(&caller, project_id.as_deref())
            .await?;
        let store = self
            .scorecard_store()
            .ok_or(ConversationError::MethodUnavailable)?;
        let org_str = caller.organization_id.as_str();
        let loaded = store
            .get_steers_by_ids(org_str, &steer_ids)
            .map_err(|_| ConversationError::Unavailable)?;
        let allowed_ids: Vec<String> = loaded
            .into_iter()
            .filter(|s| match &scope {
                super::access::AuthorizedSteerEvalScope::Personal {
                    owner_id,
                    default_project_only,
                } => {
                    s.owner_id == *owner_id
                        && (!*default_project_only
                            || s.project_id == crate::domain::ChannelId::DEFAULT)
                }
                super::access::AuthorizedSteerEvalScope::Project { project_id } => {
                    s.project_id == *project_id
                }
            })
            .map(|s| s.steer_id)
            .collect();
        if allowed_ids.is_empty() {
            return Ok(0);
        }
        let now_ms = self.inner.clock.unix_milliseconds();
        let count = store
            .mark_steers_evaluated(org_str, &allowed_ids, now_ms)
            .map_err(|_| ConversationError::Unavailable)?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }
}
