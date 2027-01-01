use super::{
    ConversationCaller, ConversationError, ConversationService, ScorecardPart, ScorecardToolAsk,
    ScorecardToolGroup, ScorecardToolRun, ScorecardToolSection, ScorecardToolSectionId,
};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_chat_ports::scorecard::{
    extract_session_tool_facts, groups_in, part_after, part_from, runs_for_group,
    sections_for_calls, SessionToolFacts,
};
use nessa_conversation_core::{scorecard::ScorecardAction, ConversationId};
use std::collections::HashSet;

impl ConversationService {
    pub async fn scorecard_tools(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        ask: ScorecardToolAsk,
        limit: u32,
    ) -> Result<Vec<ScorecardToolSection>, ConversationError> {
        let (facts, lim) = self
            .authorized_tool_facts(&caller, &session_id, ScorecardAction::Tools, limit, true)
            .await?;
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
        let (facts, lim) = self
            .authorized_tool_facts(
                &caller,
                &session_id,
                ScorecardAction::Tools,
                limit,
                !after.trim().is_empty(),
            )
            .await?;
        part_after(
            groups_in(&facts.calls, &ask, section),
            &after,
            lim,
            |g| g.key.as_str(),
            |g| g.key.clone(),
        )
        .ok_or(ConversationError::ScorecardMoved)
    }

    pub async fn scorecard_runs(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        group_key: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, ConversationError> {
        let (facts, lim) = self
            .authorized_tool_facts(
                &caller,
                &session_id,
                ScorecardAction::Runs,
                limit,
                !group_key.trim().is_empty(),
            )
            .await?;
        Ok(part_from(
            runs_for_group(&facts.calls, &group_key),
            0,
            lim,
            |r| r.id.clone(),
        ))
    }

    pub async fn scorecard_more_runs(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        group_key: String,
        after: String,
        limit: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, ConversationError> {
        let valid = !group_key.trim().is_empty() && !after.trim().is_empty();
        let (facts, lim) = self
            .authorized_tool_facts(&caller, &session_id, ScorecardAction::Runs, limit, valid)
            .await?;
        part_after(
            runs_for_group(&facts.calls, &group_key),
            &after,
            lim,
            |r| r.id.as_str(),
            |r| r.id.clone(),
        )
        .ok_or(ConversationError::ScorecardMoved)
    }

    async fn authorized_tool_facts(
        &self,
        caller: &ConversationCaller,
        session_id: &ConversationId,
        action: ScorecardAction,
        limit: u32,
        valid_args: bool,
    ) -> Result<(SessionToolFacts, usize), ConversationError> {
        let _admission = self.admit().await?;
        if limit == 0 || limit > 200 || !valid_args {
            return Err(ConversationError::InvalidInput);
        }
        self.authorize_scorecard(caller, session_id, action, None)
            .await?;
        let snapshot = self.scorecard_snapshot(session_id, caller).await?;
        let live_turn_ids = self.live_unfinished_turn_ids(session_id, caller).await;
        Ok((
            extract_session_tool_facts(snapshot.as_ref(), &live_turn_ids),
            usize::try_from(limit).unwrap_or(200),
        ))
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
