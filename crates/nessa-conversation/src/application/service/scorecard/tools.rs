use super::{
    ConversationCaller, ConversationError, ConversationService, ScorecardPart, ScorecardToolAsk,
    ScorecardToolGroup, ScorecardToolRun, ScorecardToolSection, ScorecardToolSectionId,
};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_conversation_core::{scorecard::ScorecardAction, ConversationId};
use nessa_projection::scorecard::{
    extract_session_tool_facts, groups_in, part_after, part_from, runs_for_group,
    sections_for_calls,
};
use std::collections::HashSet;

impl ConversationService {
    pub async fn scorecard_tools(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardToolAsk,
        limit: u32,
    ) -> Result<Vec<ScorecardToolSection>, ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 {
            return Err(ConversationError::InvalidInput);
        }
        self.authorize_scorecard(&caller, &session_id, ScorecardAction::Tools, None)
            .await?;
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(&session_id, &caller).await;
        let facts = extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids);
        let lim = usize::try_from(limit).unwrap_or(200);
        Ok(sections_for_calls(&facts.calls, &ask, lim))
    }

    pub async fn scorecard_more_tools(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardToolAsk,
        section: ScorecardToolSectionId,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolGroup>, ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 || after.trim().is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        self.authorize_scorecard(&caller, &session_id, ScorecardAction::Tools, None)
            .await?;
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(&session_id, &caller).await;
        let facts = extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids);
        let groups = groups_in(&facts.calls, &ask, section);
        let lim = usize::try_from(limit).unwrap_or(200);
        part_after(groups, &after, lim, |g| g.key.as_str(), |g| g.key.clone())
            .ok_or(ConversationError::ScorecardMoved)
    }

    pub async fn scorecard_runs(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        group_key: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 || group_key.trim().is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        self.authorize_scorecard(&caller, &session_id, ScorecardAction::Runs, None)
            .await?;
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(&session_id, &caller).await;
        let facts = extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids);
        let runs = runs_for_group(&facts.calls, &group_key);
        let lim = usize::try_from(limit).unwrap_or(200);
        Ok(part_from(runs, 0, lim, |r| r.id.clone()))
    }

    pub async fn scorecard_more_runs(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        group_key: String,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 || group_key.trim().is_empty() || after.trim().is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        self.authorize_scorecard(&caller, &session_id, ScorecardAction::Runs, None)
            .await?;
        let snapshot = self.scorecard_snapshot(&session_id, &caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(&session_id, &caller).await;
        let facts = extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids);
        let runs = runs_for_group(&facts.calls, &group_key);
        let lim = usize::try_from(limit).unwrap_or(200);
        part_after(runs, &after, lim, |r| r.id.as_str(), |r| r.id.clone())
            .ok_or(ConversationError::ScorecardMoved)
    }

    pub(super) async fn scorecard_snapshot(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<SessionSnapshot>, ConversationError> {
        if let Some(live) = self.live_now(id, caller).await.ok().flatten() {
            if let Some(snapshot) = live.agent.session().snapshot().await {
                return Ok(Some(snapshot));
            }
        }
        match self.committed_with_order(id).await {
            Ok((committed, _)) => Ok(committed.snapshot().cloned()),
            Err(ConversationError::NotFound) => Ok(None),
            Err(err) => Err(err),
        }
    }

    pub(super) async fn live_unfinished_turn_ids(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> HashSet<String> {
        let Some(live) = self.live_now(id, caller).await.ok().flatten() else {
            return HashSet::new();
        };
        live.agent
            .state()
            .unfinished()
            .iter()
            .map(|u| u.id().to_owned())
            .collect()
    }
}
