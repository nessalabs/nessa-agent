use super::super::{sending::turn_origins::TurnOrigin, ConversationCaller, ConversationService};
use super::capture::{steer_origin_from_caller, steer_origin_from_turn_origin};
use super::revert_watch::RevertedTurnFile;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_chat_ports::scorecard::{
    build_ask_assumption_rule_uses, build_corrected_rule_uses, build_disk_revert_steer,
    build_helper_cited_rule_uses, build_plan_follow_up_steer,
    build_settled_ask_steer_and_correction, build_settled_turn_effects, build_worktree_undo_steer,
};
use nessa_conversation_core::{scorecard::RuleUseRecordSource, ConversationId};
use nessa_session_view::{domain::SettledAsk, view::OwnerAsk};

pub(in crate::application::service) fn validate_project_id_opt(
    project_id: Option<&str>,
) -> Result<(), crate::application::ConversationError> {
    if project_id.is_some_and(|id| id.is_empty() || id.chars().count() > 128) {
        return Err(crate::application::ConversationError::InvalidInput);
    }
    Ok(())
}

impl ConversationService {
    pub(in crate::application::service) async fn record_ask_rule_assumptions(
        &self,
        id: &ConversationId,
        project_id: &str,
        org_id: &str,
        ask: &OwnerAsk,
        turn_id: Option<&str>,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let now_ms = self.inner.clock.unix_milliseconds();
        for rule_use in build_ask_assumption_rule_uses(id, org_id, project_id, ask, turn_id, now_ms)
        {
            let _ = store.upsert_rule_use(&rule_use);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn record_helper_cited_rules(
        &self,
        target_conversation: &ConversationId,
        org_id: &str,
        project_id: &str,
        ask_id: &str,
        cited: &[(String, u64)],
        note: &str,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let now_ms = self.inner.clock.unix_milliseconds();
        for rule_use in build_helper_cited_rule_uses(
            target_conversation,
            org_id,
            project_id,
            ask_id,
            cited,
            note,
            now_ms,
        ) {
            let _ = store.upsert_rule_use(&rule_use);
        }
    }

    pub(in crate::application::service) async fn record_screening_cited_rules(
        &self,
        target: &crate::domain::Conversation,
        project_id: &str,
        ask_id: &str,
        verdict: &nessa_conversation_core::decision_helper::ScreeningVerdictResult,
        input: &crate::application::DecisionScreenInput,
        screening_note: Option<&str>,
    ) {
        if matches!(
            verdict,
            nessa_conversation_core::decision_helper::ScreeningVerdictResult::DroppedLate
        ) {
            return;
        }
        let note = screening_note
            .or(input.answer_reason.as_deref())
            .or(input.return_reason.as_deref())
            .or(input.why_you.as_deref());
        self.record_helper_cited_rule_ids(
            target,
            project_id,
            ask_id,
            input.cited_rule_ids.as_deref(),
            note,
        )
        .await;
    }

    pub(in crate::application::service) async fn record_helper_cited_rule_ids(
        &self,
        target: &crate::domain::Conversation,
        project_id: &str,
        ask_id: &str,
        cited_ids: Option<&[String]>,
        note: Option<&str>,
    ) {
        let Some(ids) = cited_ids.filter(|list| !list.is_empty()) else {
            return;
        };
        let Ok(confirmed) = self.confirmed_project_rule_contexts(target.id()).await else {
            return;
        };
        let matched: Vec<(String, u64)> = ids
            .iter()
            .filter_map(|id| {
                confirmed
                    .iter()
                    .find(|r| r.id() == id.as_str())
                    .map(|r| (r.id().to_owned(), r.rev()))
            })
            .collect();
        if !matched.is_empty() {
            self.record_helper_cited_rules(
                target.id(),
                target.organization().as_str(),
                project_id,
                ask_id,
                &matched,
                note.unwrap_or("Cited by decision helper"),
            )
            .await;
        }
    }

    pub(in crate::application::service) async fn record_settled_ask_effects(
        &self,
        id: &ConversationId,
        project_id: &str,
        settled: &SettledAsk,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some((org_id, owner_id, _, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let ctx = (org_id, owner_id, project_id.to_owned(), chat_title);
        if let Some((steer, note, at_ms)) =
            build_settled_ask_steer_and_correction(id, &ctx, settled)
        {
            let _ = store.upsert_steer(&steer);
            self.mark_ask_cited_rules_corrected(
                id,
                &ctx.0,
                project_id,
                &settled.ask,
                &note,
                RuleUseRecordSource::AskOwner,
                at_ms,
            );
        }
    }

    pub(in crate::application::service) async fn record_decision_change_with_scorecard(
        &self,
        conversation: &ConversationId,
        ask_id: &str,
        change: crate::application::DecisionChangeRecord,
        caller: &ConversationCaller,
    ) -> Result<bool, crate::application::ConversationError> {
        let saved = change.clone();
        let kept = self
            .inner
            .summaries
            .record_decision_change(conversation, ask_id, change)
            .await?;
        if kept {
            self.record_plan_follow_up(conversation, ask_id, &saved, caller)
                .await;
        }
        Ok(kept)
    }

    pub(in crate::application::service) async fn record_plan_follow_up(
        &self,
        id: &ConversationId,
        ask_id: &str,
        change: &crate::application::DecisionChangeRecord,
        caller: &ConversationCaller,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let row = self
            .inner
            .summaries
            .decision_by_ask(Some(id), ask_id)
            .await
            .ok()
            .flatten();
        let origin = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = build_plan_follow_up_steer(
            id,
            &ctx,
            change.execution.as_str(),
            change.text.as_str(),
            row.as_ref().map(|r| r.ask.question.as_str()),
            origin,
            change.at_ms,
        );
        let _ = store.upsert_steer(&steer);
        if let Some(row) = row {
            self.mark_ask_cited_rules_corrected(
                id,
                &ctx.0,
                &ctx.2,
                &row.ask,
                change.text.as_str(),
                RuleUseRecordSource::Steer,
                change.at_ms,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mark_ask_cited_rules_corrected(
        &self,
        id: &ConversationId,
        org_id: &str,
        project_id: &str,
        ask: &OwnerAsk,
        note: &str,
        source: RuleUseRecordSource,
        at_ms: u64,
    ) {
        let Some(store) = self.scorecard_store() else {
            return;
        };
        let existing = store
            .list_conversation_rule_uses(org_id, &id.to_string())
            .unwrap_or_default();
        for rule_use in build_corrected_rule_uses(
            id,
            (org_id, project_id),
            ask,
            &existing,
            note,
            source,
            at_ms,
        ) {
            let _ = store.upsert_rule_use(&rule_use);
        }
    }

    pub(in crate::application::service) async fn record_worktree_undo(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) {
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let origin = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = build_worktree_undo_steer(
            id,
            ctx,
            &caller.action_id,
            origin,
            self.inner.clock.unix_milliseconds(),
        );
        let _ = store.upsert_steer(&steer);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::service) async fn record_pre_turn_disk_reverts(
        &self,
        id: &ConversationId,
        next_execution_id: &str,
        next_words: &str,
        reverts: Vec<RevertedTurnFile>,
        origin: Option<&TurnOrigin>,
        initiator: &Initiator,
        caller: &ConversationCaller,
    ) {
        if reverts.is_empty() {
            return;
        }
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some(ctx) = self.steer_context(id).await else {
            return;
        };
        let resolved_origin = steer_origin_from_turn_origin(origin, initiator, caller);
        let now_ms = self.inner.clock.unix_milliseconds();
        for r in reverts {
            let steer = build_disk_revert_steer(
                id,
                &ctx,
                (r.turn_id, r.turn_number, r.path),
                (next_execution_id, next_words),
                &resolved_origin,
                now_ms,
            );
            let _ = store.upsert_steer(&steer);
        }
    }

    pub(in crate::application::service) async fn record_settled_turn_scorecard_effects(
        &self,
        id: &ConversationId,
        snapshot: &SessionSnapshot,
        execution_id: &str,
    ) {
        let Some((idx, record)) = snapshot
            .invocations
            .iter()
            .enumerate()
            .find(|(_, r)| r.request.execution_id.as_str() == execution_id)
        else {
            return;
        };
        let turn_number = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        self.snapshot_non_worktree_turn_edits(id, record, turn_number)
            .await;

        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some((org_id, _, project_id, _)) = self.steer_context(id).await else {
            return;
        };
        let now_ms = self.inner.clock.unix_milliseconds();
        let (uses, steered_updates) = build_settled_turn_effects(
            id,
            (&org_id, &project_id),
            snapshot,
            record,
            execution_id,
            turn_number,
            now_ms,
        );
        for rule_use in uses {
            let _ = store.upsert_rule_use(&rule_use);
        }
        for (steer_id, summary) in steered_updates {
            let _ = store.update_steer_after_text(&steer_id, None, Some(&summary));
        }
    }
}
