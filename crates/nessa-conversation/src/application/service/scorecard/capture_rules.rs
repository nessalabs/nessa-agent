use super::super::{sending::turn_origins::TurnOrigin, ConversationCaller, ConversationService};
use super::capture::{clip, non_empty, steer_origin_from_caller, steer_origin_from_turn_origin};
use super::revert_watch::RevertedTurnFile;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_conversation_core::{
    scorecard::{RuleUseRecordSource, RuleUseState, SteerKind, StoredRuleUse, StoredSteer},
    ConversationId,
};
use nessa_projection::scorecard::raw_final_assistant_text;
use nessa_session_view::{
    domain::SettledAsk,
    view::{AssumptionBasis, DecisionActor, OwnerAsk, OwnerDecisionOutcome},
};
use nessa_trace_core::{
    rule_citations::{extract_rule_citations, CitedRule},
    steers::{classify_ask_answer, SteerOriginKind},
};

pub(in crate::application::service) fn validate_project_id_opt(
    project_id: Option<&str>,
) -> Result<(), crate::application::ConversationError> {
    if project_id.is_some_and(|id| id.is_empty() || id.chars().count() > 128) {
        return Err(crate::application::ConversationError::InvalidInput);
    }
    Ok(())
}

fn steer_origin_from_decision_actor(actor: DecisionActor) -> (SteerOriginKind, Option<String>) {
    match actor {
        DecisionActor::AutoPick => (SteerOriginKind::AutoPick, None),
        DecisionActor::Helper => (SteerOriginKind::DecisionHelper, None),
        DecisionActor::Voice => (SteerOriginKind::Person, Some("voice".to_owned())),
        DecisionActor::Pill => (SteerOriginKind::Person, Some("pill".to_owned())),
        DecisionActor::Chat => (SteerOriginKind::Person, Some("chat".to_owned())),
    }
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
        let tid = turn_id.unwrap_or(&ask.ask_id);
        for assumption in &ask.assumptions {
            if let AssumptionBasis::Rule { id: rule_id, rev } = &assumption.basis {
                let rule_use = StoredRuleUse {
                    use_id: format!("ruse-ask-{id}:{}:{rule_id}:{rev}", ask.ask_id),
                    org_id: org_id.to_owned(),
                    project_id: project_id.to_owned(),
                    conversation_id: id.to_string(),
                    turn_number: 1,
                    turn_id: tid.to_owned(),
                    tool_call_id: Some(ask.ask_id.clone()),
                    rule_id: rule_id.clone(),
                    rule_rev: *rev,
                    state: RuleUseState::Followed,
                    source: RuleUseRecordSource::AskOwner,
                    note: clip(&assumption.text, 512),
                    at_ms: now_ms,
                };
                let _ = store.upsert_rule_use(&rule_use);
            }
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
        for (rule_id, rev) in cited {
            let rule_use = StoredRuleUse {
                use_id: format!("ruse-helper-{target_conversation}:{ask_id}:{rule_id}:{rev}"),
                org_id: org_id.to_owned(),
                project_id: project_id.to_owned(),
                conversation_id: target_conversation.to_string(),
                turn_number: 1,
                turn_id: ask_id.to_owned(),
                tool_call_id: Some(ask_id.to_owned()),
                rule_id: rule_id.clone(),
                rule_rev: *rev,
                state: RuleUseState::Followed,
                source: RuleUseRecordSource::Helper,
                note: clip(note, 512),
                at_ms: now_ms,
            };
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
        let ask = &settled.ask;
        let rec_label = ask
            .choices
            .get(usize::from(ask.recommended))
            .map(|c| format!("Recommended {}", c.label.trim()));

        match settled.outcome.clone() {
            OwnerDecisionOutcome::Decided {
                text,
                choice,
                at_ms,
                settled_by,
            } => {
                let own_words = choice.is_none();
                let had_rec = !ask.choices.is_empty();
                let matched_rec = choice.is_some_and(|idx| idx == ask.recommended);
                if classify_ask_answer(own_words, had_rec, matched_rec).is_some() {
                    let (origin_kind, origin_detail) = steer_origin_from_decision_actor(settled_by);
                    let steer = StoredSteer {
                        steer_id: format!("steer-ask-{id}:{}", ask.ask_id),
                        org_id: org_id.clone(),
                        project_id: project_id.to_owned(),
                        owner_id,
                        conversation_id: id.to_string(),
                        chat_title,
                        turn_id: ask.ask_id.clone(),
                        turn_number: 1,
                        kind: SteerKind::OtherAnswer,
                        origin_kind: origin_kind.as_str().to_owned(),
                        origin_detail,
                        words: non_empty(&clip(&text, 2048)),
                        before_text: format!("Asked: {}", clip(&ask.question, 512)),
                        target_text: rec_label,
                        after_text: None,
                        at_ms,
                        sent_at_ms: None,
                        evaluated_at_ms: None,
                    };
                    let _ = store.upsert_steer(&steer);
                    self.mark_ask_cited_rules_corrected(
                        id,
                        &org_id,
                        project_id,
                        ask,
                        &text,
                        RuleUseRecordSource::AskOwner,
                        at_ms,
                    );
                }
            }
            OwnerDecisionOutcome::Returned {
                reason,
                settled_by,
                at_ms,
            } => {
                let (origin_kind, origin_detail) = steer_origin_from_decision_actor(settled_by);
                let steer = StoredSteer {
                    steer_id: format!("steer-ret-{id}:{}", ask.ask_id),
                    org_id: org_id.clone(),
                    project_id: project_id.to_owned(),
                    owner_id,
                    conversation_id: id.to_string(),
                    chat_title,
                    turn_id: ask.ask_id.clone(),
                    turn_number: 1,
                    kind: SteerKind::ChangedPlan,
                    origin_kind: origin_kind.as_str().to_owned(),
                    origin_detail,
                    words: non_empty(&clip(&reason, 2048)),
                    before_text: format!("Asked: {}", clip(&ask.question, 512)),
                    target_text: rec_label,
                    after_text: None,
                    at_ms,
                    sent_at_ms: None,
                    evaluated_at_ms: None,
                };
                let _ = store.upsert_steer(&steer);
                self.mark_ask_cited_rules_corrected(
                    id,
                    &org_id,
                    project_id,
                    ask,
                    &reason,
                    RuleUseRecordSource::AskOwner,
                    at_ms,
                );
            }
            OwnerDecisionOutcome::Replaced { .. } | OwnerDecisionOutcome::Withdrawn { .. } => {}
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
        let execution = change.execution.as_str();
        let text = change.text.as_str();
        let at_ms = change.at_ms;
        let Some(store) = self.scorecard_store().cloned() else {
            return;
        };
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let row = self
            .inner
            .summaries
            .decision_by_ask(Some(id), ask_id)
            .await
            .ok()
            .flatten();
        let before = row.as_ref().map_or_else(
            || "Earlier plan".to_owned(),
            |r| format!("Decided on: {}", clip(&r.ask.question, 512)),
        );
        let (origin_kind, origin_detail) = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = StoredSteer {
            steer_id: format!("steer-plan-{id}:{execution}"),
            org_id: org_id.clone(),
            project_id: project_id.clone(),
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id: execution.to_owned(),
            turn_number: 1,
            kind: SteerKind::ChangedPlan,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: non_empty(&clip(text, 2048)),
            before_text: before,
            target_text: None,
            after_text: None,
            at_ms,
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
        let _ = store.upsert_steer(&steer);
        if let Some(row) = row {
            self.mark_ask_cited_rules_corrected(
                id,
                &org_id,
                &project_id,
                &row.ask,
                text,
                RuleUseRecordSource::Steer,
                at_ms,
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
        let mut cited: Vec<(String, u64)> = ask
            .assumptions
            .iter()
            .filter_map(|a| match &a.basis {
                AssumptionBasis::Rule { id, rev } => Some((id.clone(), *rev)),
                _ => None,
            })
            .collect();
        if let Ok(existing) = store.list_conversation_rule_uses(org_id, &id.to_string()) {
            for row in existing {
                if row.tool_call_id.as_deref() == Some(ask.ask_id.as_str()) {
                    let pair = (row.rule_id, row.rule_rev);
                    if !cited.contains(&pair) {
                        cited.push(pair);
                    }
                }
            }
        }
        for (rule_id, rev) in cited {
            let rule_use = StoredRuleUse {
                use_id: format!("ruse-corr-{id}:{}:{rule_id}:{rev}:{at_ms}", ask.ask_id),
                org_id: org_id.to_owned(),
                project_id: project_id.to_owned(),
                conversation_id: id.to_string(),
                turn_number: 1,
                turn_id: ask.ask_id.clone(),
                tool_call_id: Some(ask.ask_id.clone()),
                rule_id,
                rule_rev: rev,
                state: RuleUseState::Corrected,
                source,
                note: clip(note, 512),
                at_ms,
            };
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
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let now_ms = self.inner.clock.unix_milliseconds();
        let (origin_kind, origin_detail) = steer_origin_from_caller(&Initiator::Owner, caller);
        let steer = StoredSteer {
            steer_id: format!("steer-worktree-undo-{id}:{}:{now_ms}", caller.action_id),
            org_id,
            project_id,
            owner_id,
            conversation_id: id.to_string(),
            chat_title,
            turn_id: caller.action_id.clone(),
            turn_number: 0,
            kind: SteerKind::Undone,
            origin_kind: origin_kind.as_str().to_owned(),
            origin_detail,
            words: None,
            before_text: "Added work from the chat's worktree".to_owned(),
            target_text: None,
            after_text: Some("Undid the added work".to_owned()),
            at_ms: now_ms,
            sent_at_ms: None,
            evaluated_at_ms: None,
        };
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
        let Some((org_id, owner_id, project_id, chat_title)) = self.steer_context(id).await else {
            return;
        };
        let (origin_kind, origin_detail) = steer_origin_from_turn_origin(origin, initiator, caller);
        let now_ms = self.inner.clock.unix_milliseconds();
        for reverted in reverts {
            let steer = StoredSteer {
                steer_id: format!(
                    "steer-disk-undo-{id}:{}:{next_execution_id}:{}",
                    reverted.turn_id, reverted.path
                ),
                org_id: org_id.clone(),
                project_id: project_id.clone(),
                owner_id: owner_id.clone(),
                conversation_id: id.to_string(),
                chat_title: chat_title.clone(),
                turn_id: reverted.turn_id,
                turn_number: u64::from(reverted.turn_number),
                kind: SteerKind::Undone,
                origin_kind: origin_kind.as_str().to_owned(),
                origin_detail: origin_detail.clone(),
                words: non_empty(&clip(next_words, 2048)),
                before_text: format!("Edited {}", reverted.path),
                target_text: Some(reverted.path),
                after_text: Some("Reverted on disk before the next turn".to_owned()),
                at_ms: now_ms,
                sent_at_ms: None,
                evaluated_at_ms: None,
            };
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
        let admitted: Vec<CitedRule<String>> = record
            .request
            .user_message
            .project_rules()
            .iter()
            .map(|rule| CitedRule::new(rule.id().to_owned(), rule.rev()))
            .collect();
        let raw_tail = raw_final_assistant_text(record);
        if !admitted.is_empty() && !raw_tail.is_empty() {
            let extracted = extract_rule_citations(&raw_tail, &admitted);
            let note = clip(extracted.display_text, 240);
            let now_ms = self.inner.clock.unix_milliseconds();
            for cited in extracted.verified {
                let rule_use = StoredRuleUse {
                    use_id: format!("ruse-turn-{id}:{execution_id}:{}:{}", cited.id, cited.rev),
                    org_id: org_id.clone(),
                    project_id: project_id.clone(),
                    conversation_id: id.to_string(),
                    turn_number: u64::from(turn_number),
                    turn_id: execution_id.to_owned(),
                    tool_call_id: None,
                    rule_id: cited.id.to_owned(),
                    rule_rev: cited.rev,
                    state: RuleUseState::Followed,
                    source: RuleUseRecordSource::Turn,
                    note: if note.is_empty() {
                        format!("Followed on turn {turn_number}")
                    } else {
                        note.clone()
                    },
                    at_ms: now_ms,
                };
                let _ = store.upsert_rule_use(&rule_use);
            }
        }
        let summary = extract_rule_citations(&raw_tail, &admitted)
            .display_text
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        if !summary.is_empty() {
            for steered in snapshot.invocations.iter().filter(|inv| {
                inv.scheduling
                    .last()
                    .and_then(|s| s.target.as_ref())
                    .is_some_and(|t| t.as_str() == execution_id)
            }) {
                let steer_id = format!("steer-mid-{id}:{}", steered.request.execution_id.as_str());
                let _ = store.update_steer_after_text(&steer_id, None, Some(&clip(&summary, 240)));
            }
        }
    }
}
