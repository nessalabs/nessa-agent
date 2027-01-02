use super::super::{ConversationCaller, ConversationError, ConversationService};
use super::decision_log::{is_against_recommendation, is_person_actor};
use super::project_rules::RuleChangeRequest;
use crate::application::access_policy::RuleChangeOp;
use crate::application::metadata_target::load_conversation;
use crate::application::{
    DecisionChangeRecord, RuleUseRecordSource, RuleUseState, StoredRuleSource, StoredRuleUse,
};
use crate::domain::Conversation;
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, MessageKind};
use nessa_agent_ports::agent_execution::{executions::ExecutionUpdate, sessions::SessionSnapshot};
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::{
    project_rules::{MAX_RULES_IN_FORCE, MAX_RULE_ID_BYTES},
    rule_citations::{extract_rule_citations, CitedRule},
    ConversationId,
};
use nessa_session_view::{
    domain::SettledAsk,
    view::{AssumptionBasis, OwnerAsk, OwnerDecisionOutcome},
};
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct HelperProposeRuleInput {
    pub text: String,
    pub rule_id: Option<String>,
    pub base_rev: Option<u64>,
    pub ask_id: Option<String>,
    pub label: Option<String>,
}

pub(super) fn invalid_cited_rule_ids(ids: Option<&Vec<String>>) -> bool {
    ids.is_some_and(|list| {
        list.len() > MAX_RULES_IN_FORCE
            || list
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > MAX_RULE_ID_BYTES)
    })
}

fn clip(raw: &str, n: usize) -> String {
    raw.trim().chars().take(n).collect()
}

pub(in crate::application::service) struct SettledTurnCitations {
    pub turn_number: u64,
    pub cited: Vec<(String, u64)>,
    pub note: String,
}

pub(in crate::application::service) fn settled_turn_rule_citations(
    snapshot: &SessionSnapshot,
    execution: &str,
) -> Option<SettledTurnCitations> {
    let (idx, rec) = snapshot
        .invocations
        .iter()
        .enumerate()
        .find(|(_, r)| r.request.execution_id.as_str() == execution)?;
    let rules = rec.request.user_message.project_rules();
    if !matches!(rec.result, Some(Ok(ExecutionOutcome::Completed))) || rules.is_empty() {
        return None;
    }
    let from = rec
        .events
        .iter()
        .rposition(|e| matches!(e.update(), ExecutionUpdate::Tool(_)))
        .map_or(0, |i| i + 1);
    let mut tail = String::new();
    for ev in &rec.events[from..] {
        if let ExecutionUpdate::Message(c) = ev.update() {
            if c.kind() == MessageKind::Text {
                tail.push_str(c.as_str());
            }
        }
    }
    let admitted: Vec<_> = rules
        .iter()
        .map(|r| CitedRule::new(r.id(), r.rev()))
        .collect();
    let ex = extract_rule_citations(&tail, &admitted);
    if ex.verified.is_empty() {
        return None;
    }
    let turn_number = u64::try_from(idx + 1).unwrap_or(u64::MAX);
    let note = match clip(ex.display_text, 240) {
        s if s.is_empty() => format!("Followed on turn {turn_number}"),
        s => s,
    };
    let cited = ex
        .verified
        .into_iter()
        .map(|c| (c.id.to_owned(), c.rev))
        .collect();
    Some(SettledTurnCitations {
        turn_number,
        cited,
        note,
    })
}

impl ConversationService {
    pub async fn helper_propose_rule(
        &self,
        source: &ConversationId,
        caller: &ConversationCaller,
        input: HelperProposeRuleInput,
    ) -> Result<Value, ConversationError> {
        let (_rec, binding) = self.resolve_helper_binding(source).await?;
        let label = input
            .label
            .unwrap_or_else(|| "Proposed by decision helper".into());
        let src = StoredRuleSource {
            kind: "helper_note".into(),
            label,
            ask_id: input.ask_id,
            assumption: None,
            vision_url: None,
            content_hash: None,
        };
        let req = RuleChangeRequest {
            project_id: binding.project_id,
            op: RuleChangeOp::Propose,
            rule_id: input.rule_id,
            proposal_id: None,
            base_rev: input.base_rev,
            text: Some(input.text),
            source: Some(src),
        };
        let out = self
            .change_rule_as_helper(caller.clone(), source, req)
            .await?;
        Ok(
            json!({ "projectId": out.project_id, "proposalId": out.proposal.map(|p| p.proposal.id) }),
        )
    }

    pub(super) async fn record_decision_change_with_rules(
        &self,
        conv: &ConversationId,
        ask_id: &str,
        change: DecisionChangeRecord,
    ) -> Result<bool, ConversationError> {
        let saved = change.clone();
        let kept = self
            .inner
            .summaries
            .record_decision_change(conv, ask_id, change)
            .await?;
        if kept {
            if let Some(r) = self
                .inner
                .summaries
                .decision_by_ask(Some(conv), ask_id)
                .await
                .ok()
                .flatten()
            {
                if let Ok(org) = OrganizationId::new(&r.organization_id) {
                    let tag = format!("steer:{}", saved.execution);
                    let src = RuleUseRecordSource::Steer;
                    self.mark_corrected(
                        (conv, &org, &r.project_id),
                        &r.ask,
                        (&tag, &saved.execution),
                        &saved.text,
                        src,
                        saved.at_ms,
                    )
                    .await;
                }
            }
        }
        Ok(kept)
    }

    async fn put(
        &self,
        (conv, org, proj): (&ConversationId, &str, &str),
        (kind, rest): (&str, &str),
        (turn_number, turn_id, tool_id): (u64, &str, Option<&str>),
        (rule_id, rule_rev): (&str, u64),
        (state, source): (RuleUseState, RuleUseRecordSource),
        (note, at_ms): (&str, u64),
    ) {
        let row = StoredRuleUse {
            use_id: StoredRuleUse::namespaced_id(conv, kind, rest),
            org_id: org.to_owned(),
            project_id: proj.to_owned(),
            conversation_id: conv.to_string(),
            turn_number,
            turn_id: turn_id.to_owned(),
            tool_call_id: tool_id.map(ToOwned::to_owned),
            rule_id: rule_id.to_owned(),
            rule_rev,
            state,
            source,
            note: clip(note, 512),
            at_ms,
        };
        let _ = self.inner.summaries.upsert_rule_use(row).await;
    }

    pub(in crate::application::service) async fn record_turn_rule_citations(
        &self,
        conv: &ConversationId,
        exec: &str,
        no: u64,
        cited: &[(String, u64)],
        note: &str,
    ) {
        let Some(rec) = load_conversation(self.inner.metadata.as_ref(), conv)
            .await
            .ok()
            .flatten()
        else {
            return;
        };
        let Ok(proj) = self.project_id_of(conv).await else {
            return;
        };
        let (ctx, at, fs) = (
            (conv, rec.organization().as_str(), proj.as_str()),
            self.inner.clock.unix_milliseconds(),
            (RuleUseState::Followed, RuleUseRecordSource::Turn),
        );
        for (id, rev) in cited {
            let k = format!("{exec}:{id}:{rev}");
            self.put(
                ctx,
                ("turn", &k),
                (no, exec, None),
                (id, *rev),
                fs,
                (note, at),
            )
            .await;
        }
    }

    pub(in crate::application::service) async fn record_ask_rule_assumptions(
        &self,
        conv: &ConversationId,
        org: &OrganizationId,
        proj: &str,
        ask: &OwnerAsk,
        turn_id: Option<&str>,
    ) {
        let (ctx, tid, fs) = (
            (conv, org.as_str(), proj),
            turn_id.unwrap_or(&ask.ask_id),
            (RuleUseState::Followed, RuleUseRecordSource::AskOwner),
        );
        for a in &ask.assumptions {
            if let AssumptionBasis::Rule { id, rev } = &a.basis {
                let k = format!("{}:{id}:{rev}", ask.ask_id);
                self.put(
                    ctx,
                    ("ask", &k),
                    (1, tid, Some(&ask.ask_id)),
                    (id, *rev),
                    fs,
                    (&a.text, ask.asked_at_ms),
                )
                .await;
            }
        }
    }

    pub(in crate::application::service) async fn record_screening_cited_rules(
        &self,
        target: &Conversation,
        proj: &str,
        ask_id: &str,
        cited_ids: Option<&[String]>,
        note: Option<&str>,
    ) {
        let Some(ids) = cited_ids.filter(|l| !l.is_empty()) else {
            return;
        };
        let Ok(confirmed) = self.confirmed_project_rule_contexts(target.id()).await else {
            return;
        };
        let mut matched: Vec<(String, u64)> = Vec::new();
        for id in ids {
            if let Some(r) = confirmed.iter().find(|r| r.id() == id.as_str()) {
                if !matched.contains(&(r.id().to_owned(), r.rev())) {
                    matched.push((r.id().to_owned(), r.rev()));
                }
            }
        }
        let (ctx, at, fs, txt) = (
            (target.id(), target.organization().as_str(), proj),
            self.inner.clock.unix_milliseconds(),
            (RuleUseState::Followed, RuleUseRecordSource::Helper),
            note.unwrap_or("Cited by decision helper"),
        );
        for (id, rev) in matched {
            let k = format!("{ask_id}:{id}:{rev}");
            self.put(
                ctx,
                ("helper", &k),
                (1, ask_id, Some(ask_id)),
                (&id, rev),
                fs,
                (txt, at),
            )
            .await;
        }
    }

    pub(in crate::application::service) async fn record_settled_ask_rule_correction(
        &self,
        conv: &ConversationId,
        proj: &str,
        settled: &SettledAsk,
    ) {
        let (note, at_ms) = match &settled.outcome {
            OwnerDecisionOutcome::Decided {
                text,
                settled_by,
                at_ms,
                ..
            } if is_person_actor(*settled_by)
                && is_against_recommendation(&settled.ask, Some(&settled.outcome)) =>
            {
                (text.as_str(), *at_ms)
            }
            OwnerDecisionOutcome::Returned {
                reason,
                settled_by,
                at_ms,
            } if is_person_actor(*settled_by) => (reason.as_str(), *at_ms),
            _ => return,
        };
        let Some(rec) = load_conversation(self.inner.metadata.as_ref(), conv)
            .await
            .ok()
            .flatten()
        else {
            return;
        };
        self.mark_corrected(
            (conv, rec.organization(), proj),
            &settled.ask,
            ("ask", &settled.ask.ask_id),
            note,
            RuleUseRecordSource::AskOwner,
            at_ms,
        )
        .await;
    }

    async fn mark_corrected(
        &self,
        (conv, org, proj): (&ConversationId, &OrganizationId, &str),
        ask: &OwnerAsk,
        (tag, tid): (&str, &str),
        note: &str,
        source: RuleUseRecordSource,
        at_ms: u64,
    ) {
        let existing = self
            .inner
            .summaries
            .list_conversation_rule_uses(org, conv)
            .await
            .unwrap_or_default();
        let mut cited: Vec<(String, u64)> = Vec::new();
        for a in &ask.assumptions {
            if let AssumptionBasis::Rule { id, rev } = &a.basis {
                if !cited.contains(&(id.clone(), *rev)) {
                    cited.push((id.clone(), *rev));
                }
            }
        }
        for r in existing
            .into_iter()
            .filter(|r| r.tool_call_id.as_deref() == Some(ask.ask_id.as_str()))
        {
            if !cited.contains(&(r.rule_id.clone(), r.rule_rev)) {
                cited.push((r.rule_id, r.rule_rev));
            }
        }
        let (ctx, cs) = (
            (conv, org.as_str(), proj),
            (RuleUseState::Corrected, source),
        );
        for (id, rev) in cited {
            let k = format!("{tag}:{}:{id}:{rev}", ask.ask_id);
            self.put(
                ctx,
                ("corr", &k),
                (1, tid, Some(&ask.ask_id)),
                (&id, rev),
                cs,
                (note, at_ms),
            )
            .await;
        }
    }
}
