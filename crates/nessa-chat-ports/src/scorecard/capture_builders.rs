use super::raw_final_assistant_text;
use nessa_agent_ports::agent_execution::sessions::{InvocationRecord, SessionSnapshot};
use nessa_conversation_core::{
    scorecard::{RuleUseRecordSource, RuleUseState, SteerKind, StoredRuleUse, StoredSteer},
    ConversationId,
};
use nessa_session_view::{
    domain::SettledAsk,
    view::{AssumptionBasis, DecisionActor, OwnerAsk, OwnerDecisionOutcome},
};
use nessa_trace_core::{
    rule_citations::{extract_rule_citations, CitedRule},
    steers::{classify_ask_answer, SteerOriginKind},
};

pub fn non_empty_trimmed(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

pub fn clip_chars(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
}

pub fn steer_origin_from_decision_actor(actor: DecisionActor) -> (SteerOriginKind, Option<String>) {
    match actor {
        DecisionActor::AutoPick => (SteerOriginKind::AutoPick, None),
        DecisionActor::Helper => (SteerOriginKind::DecisionHelper, None),
        DecisionActor::Voice => (SteerOriginKind::Person, Some("voice".to_owned())),
        DecisionActor::Pill => (SteerOriginKind::Person, Some("pill".to_owned())),
        DecisionActor::Chat => (SteerOriginKind::Person, Some("chat".to_owned())),
    }
}

pub fn build_ask_assumption_rule_uses(
    id: &ConversationId,
    org_id: &str,
    project_id: &str,
    ask: &OwnerAsk,
    turn_id: Option<&str>,
    now_ms: u64,
) -> Vec<StoredRuleUse> {
    let tid = turn_id.unwrap_or(&ask.ask_id);
    let mut out = Vec::new();
    for assumption in &ask.assumptions {
        if let AssumptionBasis::Rule { id: rule_id, rev } = &assumption.basis {
            out.push(StoredRuleUse {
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
                note: clip_chars(&assumption.text, 512),
                at_ms: now_ms,
            });
        }
    }
    out
}

pub fn build_helper_cited_rule_uses(
    target_conversation: &ConversationId,
    org_id: &str,
    project_id: &str,
    ask_id: &str,
    cited: &[(String, u64)],
    note: &str,
    now_ms: u64,
) -> Vec<StoredRuleUse> {
    cited
        .iter()
        .map(|(rule_id, rev)| StoredRuleUse {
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
            note: clip_chars(note, 512),
            at_ms: now_ms,
        })
        .collect()
}

pub fn build_settled_ask_steer_and_correction(
    id: &ConversationId,
    context: &(String, String, String, String),
    settled: &SettledAsk,
) -> Option<(StoredSteer, String, u64)> {
    let (org_id, owner_id, project_id, chat_title) = context;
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
            classify_ask_answer(own_words, had_rec, matched_rec)?;
            let (origin_kind, origin_detail) = steer_origin_from_decision_actor(settled_by);
            let steer = StoredSteer {
                steer_id: format!("steer-ask-{id}:{}", ask.ask_id),
                org_id: org_id.clone(),
                project_id: project_id.clone(),
                owner_id: owner_id.clone(),
                conversation_id: id.to_string(),
                chat_title: chat_title.clone(),
                turn_id: ask.ask_id.clone(),
                turn_number: 1,
                kind: SteerKind::OtherAnswer,
                origin_kind: origin_kind.as_str().to_owned(),
                origin_detail,
                words: non_empty_trimmed(&clip_chars(&text, 2048)),
                before_text: format!("Asked: {}", clip_chars(&ask.question, 512)),
                target_text: rec_label,
                after_text: None,
                at_ms,
                sent_at_ms: None,
                evaluated_at_ms: None,
            };
            Some((steer, text, at_ms))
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
                project_id: project_id.clone(),
                owner_id: owner_id.clone(),
                conversation_id: id.to_string(),
                chat_title: chat_title.clone(),
                turn_id: ask.ask_id.clone(),
                turn_number: 1,
                kind: SteerKind::ChangedPlan,
                origin_kind: origin_kind.as_str().to_owned(),
                origin_detail,
                words: non_empty_trimmed(&clip_chars(&reason, 2048)),
                before_text: format!("Asked: {}", clip_chars(&ask.question, 512)),
                target_text: rec_label,
                after_text: None,
                at_ms,
                sent_at_ms: None,
                evaluated_at_ms: None,
            };
            Some((steer, reason, at_ms))
        }
        OwnerDecisionOutcome::Replaced { .. } | OwnerDecisionOutcome::Withdrawn { .. } => None,
    }
}

pub fn build_corrected_rule_uses(
    id: &ConversationId,
    scope: (&str, &str),
    ask: &OwnerAsk,
    existing: &[StoredRuleUse],
    note: &str,
    source: RuleUseRecordSource,
    at_ms: u64,
) -> Vec<StoredRuleUse> {
    let (org_id, project_id) = scope;
    let mut cited: Vec<(String, u64)> = ask
        .assumptions
        .iter()
        .filter_map(|a| match &a.basis {
            AssumptionBasis::Rule { id, rev } => Some((id.clone(), *rev)),
            _ => None,
        })
        .collect();
    for row in existing {
        if row.tool_call_id.as_deref() == Some(ask.ask_id.as_str()) {
            let pair = (row.rule_id.clone(), row.rule_rev);
            if !cited.contains(&pair) {
                cited.push(pair);
            }
        }
    }
    cited
        .into_iter()
        .map(|(rule_id, rev)| StoredRuleUse {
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
            note: clip_chars(note, 512),
            at_ms,
        })
        .collect()
}

pub fn build_settled_turn_effects(
    id: &ConversationId,
    scope: (&str, &str),
    snapshot: &SessionSnapshot,
    record: &InvocationRecord,
    execution_id: &str,
    turn_number: u32,
    now_ms: u64,
) -> (Vec<StoredRuleUse>, Vec<(String, String)>) {
    let (org_id, project_id) = scope;
    let admitted: Vec<CitedRule<String>> = record
        .request
        .user_message
        .project_rules()
        .iter()
        .map(|rule| CitedRule::new(rule.id().to_owned(), rule.rev()))
        .collect();
    let raw_tail = raw_final_assistant_text(record);
    let mut uses = Vec::new();
    if !admitted.is_empty() && !raw_tail.is_empty() {
        let extracted = extract_rule_citations(&raw_tail, &admitted);
        let note = clip_chars(extracted.display_text, 240);
        for cited in extracted.verified {
            uses.push(StoredRuleUse {
                use_id: format!("ruse-turn-{id}:{execution_id}:{}:{}", cited.id, cited.rev),
                org_id: org_id.to_owned(),
                project_id: project_id.to_owned(),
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
            });
        }
    }
    let summary = extract_rule_citations(&raw_tail, &admitted)
        .display_text
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    let mut steered_updates = Vec::new();
    if !summary.is_empty() {
        let clipped_summary = clip_chars(&summary, 240);
        for steered in snapshot.invocations.iter().filter(|inv| {
            inv.scheduling
                .last()
                .and_then(|s| s.target.as_ref())
                .is_some_and(|t| t.as_str() == execution_id)
        }) {
            let steer_id = format!("steer-mid-{id}:{}", steered.request.execution_id.as_str());
            steered_updates.push((steer_id, clipped_summary.clone()));
        }
    }
    (uses, steered_updates)
}

pub fn build_mid_turn_steer(
    id: &ConversationId,
    ctx: (String, String, String, String),
    execution_id: &str,
    words: &str,
    origin: (SteerOriginKind, Option<String>),
    snapshot: Option<&SessionSnapshot>,
    at_ms: u64,
) -> StoredSteer {
    let turn_ctx =
        snapshot.and_then(|snap| super::latest_active_turn_context(snap, Some(execution_id)));
    build_mid_turn_steer_from_context(id, ctx, execution_id, words, origin, turn_ctx, at_ms)
}

pub fn build_mid_turn_steer_from_context(
    id: &ConversationId,
    ctx: (String, String, String, String),
    execution_id: &str,
    words: &str,
    origin: (SteerOriginKind, Option<String>),
    turn_ctx: Option<(String, u64, String, Option<String>)>,
    at_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (origin_kind, origin_detail) = origin;
    let (turn_id, turn_number, before_text, target_text) =
        turn_ctx.unwrap_or_else(|| (execution_id.to_owned(), 1, "Working on turn".into(), None));
    StoredSteer {
        steer_id: format!("steer-mid-{id}:{execution_id}"),
        org_id,
        project_id,
        owner_id,
        conversation_id: id.to_string(),
        chat_title,
        turn_id,
        turn_number,
        kind: SteerKind::Steered,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail,
        words: non_empty_trimmed(&clip_chars(words, 2048)),
        before_text,
        target_text,
        after_text: None,
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub fn build_stopped_steer(
    id: &ConversationId,
    ctx: (String, String, String, String),
    stopped_turn_id: &str,
    origin: (SteerOriginKind, Option<String>),
    snapshot: Option<&SessionSnapshot>,
    at_ms: u64,
) -> StoredSteer {
    let stop_ctx = snapshot.and_then(|snap| super::turn_context_for_id(snap, stopped_turn_id));
    build_stopped_steer_from_context(id, ctx, stopped_turn_id, origin, stop_ctx, at_ms)
}

pub fn build_stopped_steer_from_context(
    id: &ConversationId,
    ctx: (String, String, String, String),
    stopped_turn_id: &str,
    origin: (SteerOriginKind, Option<String>),
    stop_ctx: Option<(u64, String, Option<String>)>,
    at_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (origin_kind, origin_detail) = origin;
    let (turn_number, before_text, target_text) =
        stop_ctx.unwrap_or_else(|| (1, "Running turn".into(), None));
    StoredSteer {
        steer_id: format!("steer-stop-{id}:{stopped_turn_id}"),
        org_id,
        project_id,
        owner_id,
        conversation_id: id.to_string(),
        chat_title,
        turn_id: stopped_turn_id.to_owned(),
        turn_number,
        kind: SteerKind::Stopped,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail,
        words: None,
        before_text,
        target_text,
        after_text: None,
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub fn build_review_refusal_steer(
    id: &ConversationId,
    ctx: (String, String, String, String),
    ids: (&str, &str),
    texts: (&str, &str),
    origin: (SteerOriginKind, Option<String>),
    at_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (execution_id, permission_id) = ids;
    let (target, before) = texts;
    let (origin_kind, origin_detail) = origin;
    StoredSteer {
        steer_id: format!("steer-refuse-{id}:{execution_id}:{permission_id}"),
        org_id,
        project_id,
        owner_id,
        conversation_id: id.to_string(),
        chat_title,
        turn_id: execution_id.to_owned(),
        turn_number: 1,
        kind: SteerKind::Refused,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail,
        words: None,
        before_text: clip_chars(before, 512),
        target_text: non_empty_trimmed(&clip_chars(target, 512)),
        after_text: Some("Stopped and waited".to_owned()),
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub fn build_question_override_steer(
    id: &ConversationId,
    ctx: (String, String, String, String),
    ids: (&str, &str),
    texts: (&str, Option<&str>),
    origin: (SteerOriginKind, Option<String>),
    at_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (execution_id, question_id) = ids;
    let (prompt, own_words) = texts;
    let (origin_kind, origin_detail) = origin;
    StoredSteer {
        steer_id: format!("steer-q-{id}:{execution_id}:{question_id}"),
        org_id,
        project_id,
        owner_id,
        conversation_id: id.to_string(),
        chat_title,
        turn_id: execution_id.to_owned(),
        turn_number: 1,
        kind: SteerKind::OtherAnswer,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail,
        words: own_words.and_then(|w| non_empty_trimmed(&clip_chars(w, 2048))),
        before_text: format!("Asked: {}", clip_chars(prompt, 512)),
        target_text: None,
        after_text: None,
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub fn build_plan_follow_up_steer(
    id: &ConversationId,
    ctx: &(String, String, String, String),
    execution: &str,
    text: &str,
    ask_question: Option<&str>,
    origin: (SteerOriginKind, Option<String>),
    at_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (origin_kind, origin_detail) = origin;
    let before_text = ask_question.map_or_else(
        || "Earlier plan".to_owned(),
        |q| format!("Decided on: {}", clip_chars(q, 512)),
    );
    StoredSteer {
        steer_id: format!("steer-plan-{id}:{execution}"),
        org_id: org_id.clone(),
        project_id: project_id.clone(),
        owner_id: owner_id.clone(),
        conversation_id: id.to_string(),
        chat_title: chat_title.clone(),
        turn_id: execution.to_owned(),
        turn_number: 1,
        kind: SteerKind::ChangedPlan,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail,
        words: non_empty_trimmed(&clip_chars(text, 2048)),
        before_text,
        target_text: None,
        after_text: None,
        at_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub fn build_worktree_undo_steer(
    id: &ConversationId,
    ctx: (String, String, String, String),
    action_id: &str,
    origin: (SteerOriginKind, Option<String>),
    now_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (origin_kind, origin_detail) = origin;
    StoredSteer {
        steer_id: format!("steer-worktree-undo-{id}:{action_id}:{now_ms}"),
        org_id,
        project_id,
        owner_id,
        conversation_id: id.to_string(),
        chat_title,
        turn_id: action_id.to_owned(),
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
    }
}

pub fn build_disk_revert_steer(
    id: &ConversationId,
    ctx: &(String, String, String, String),
    revert: (String, u32, String),
    next: (&str, &str),
    origin: &(SteerOriginKind, Option<String>),
    now_ms: u64,
) -> StoredSteer {
    let (org_id, owner_id, project_id, chat_title) = ctx;
    let (turn_id, turn_number, path) = revert;
    let (next_execution_id, next_words) = next;
    let (origin_kind, origin_detail) = origin;
    StoredSteer {
        steer_id: format!("steer-disk-undo-{id}:{turn_id}:{next_execution_id}:{path}"),
        org_id: org_id.clone(),
        project_id: project_id.clone(),
        owner_id: owner_id.clone(),
        conversation_id: id.to_string(),
        chat_title: chat_title.clone(),
        turn_id,
        turn_number: u64::from(turn_number),
        kind: SteerKind::Undone,
        origin_kind: origin_kind.as_str().to_owned(),
        origin_detail: origin_detail.clone(),
        words: non_empty_trimmed(&clip_chars(next_words, 2048)),
        before_text: format!("Edited {path}"),
        target_text: Some(path),
        after_text: Some("Reverted on disk before the next turn".to_owned()),
        at_ms: now_ms,
        sent_at_ms: None,
        evaluated_at_ms: None,
    }
}

pub type ExtractedSettledTurn = (
    u32,
    Vec<String>,
    Option<(Vec<StoredRuleUse>, Vec<(String, String)>)>,
);

pub fn extract_settled_turn_from_snapshot(
    id: &ConversationId,
    folder: Option<&std::path::Path>,
    scope: Option<&(String, String)>,
    snap: &SessionSnapshot,
    execution_id: &str,
    now_ms: u64,
) -> Option<ExtractedSettledTurn> {
    let (idx, record) = snap
        .invocations
        .iter()
        .enumerate()
        .find(|(_, r)| r.request.execution_id.as_str() == execution_id)?;
    let turn_number = u32::try_from(idx + 1).unwrap_or(u32::MAX);
    let paths = folder
        .map(|dir| super::edited_relative_paths(dir, record))
        .unwrap_or_default();
    let effects = scope.map(|(org_id, project_id)| {
        build_settled_turn_effects(
            id,
            (org_id.as_str(), project_id.as_str()),
            snap,
            record,
            execution_id,
            turn_number,
            now_ms,
        )
    });
    Some((turn_number, paths, effects))
}

pub struct ScorecardOverviewInputs<'a> {
    pub snapshot: Option<&'a SessionSnapshot>,
    pub tool_facts: &'a super::SessionToolFacts,
    pub live_turn_ids: &'a std::collections::HashSet<String>,
    pub waiting_tool: Option<String>,
    pub waiting_question: Option<String>,
    pub app_waits: &'a [super::ScorecardExternalWait],
    pub decisions: &'a [nessa_session_view::view::OwnerDecision],
    pub changes: Option<super::ScorecardChanges>,
    pub cost_micros: Option<u64>,
    pub store: Option<&'a dyn nessa_conversation_core::scorecard::ScorecardStore>,
    pub org_id: &'a str,
    pub conv_id: &'a str,
    pub now_ms: u64,
}

pub fn assemble_scorecard_overview(
    inputs: ScorecardOverviewInputs<'_>,
) -> super::ScorecardOverview {
    let (standing, tests) = super::resolve_standing_and_tests(
        inputs.snapshot,
        inputs.tool_facts,
        inputs.live_turn_ids,
        inputs.waiting_tool,
        inputs.waiting_question,
        inputs.changes.is_some(),
    );
    let (steers, rules) = match inputs.store {
        Some(store) => {
            let steer_count = store
                .count_conversation_steers(inputs.org_id, inputs.conv_id)
                .ok();
            let uses = store
                .list_conversation_rule_uses(inputs.org_id, inputs.conv_id)
                .unwrap_or_default();
            (steer_count, super::summarize_rule_uses(&uses))
        }
        None => (None, None),
    };
    let tool_calls = Some(u64::try_from(inputs.tool_facts.calls.len()).unwrap_or(u64::MAX));
    let time = super::compute_session_time_spent(
        inputs.snapshot,
        &inputs.tool_facts.calls,
        inputs.app_waits,
        inputs.decisions,
        inputs.live_turn_ids,
        inputs.now_ms,
    );
    super::ScorecardOverview {
        standing,
        tests,
        changes: inputs.changes,
        rules,
        steers,
        tool_calls,
        cost_micros: inputs.cost_micros,
        time,
    }
}
