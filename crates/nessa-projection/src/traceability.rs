use crate::projection::clipped;
use nessa_agent_domain::agent_execution::{
    executions::InvocationStage, permissions::PermissionEffect, tools::ToolOutcomeClass,
};
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionEvent, ExecutionUpdate},
    permissions::PermissionAnswerBasis,
    providers::ExecutionReport,
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_session_view::{
    domain::LATEST_TIME_MS,
    view::{ConversationMessage, ConversationPromptUsage, ConversationTool},
};
use nessa_trace_core::rule_citations::{extract_rule_citations, CitedRule};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
struct PermissionRequestTiming {
    requested_at_ms: Option<u64>,
    clipped_tool: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ToolApprovalTiming {
    pub(crate) first_requested_at_ms: Option<u64>,
    pub(crate) post_approval_start_ms: Option<u64>,
    pub(crate) human_wait_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ProjectionTraceability {
    admitted_rules: HashMap<String, Vec<CitedRule<String>>>,
    permission_requests: HashMap<(String, String), PermissionRequestTiming>,
    tool_approvals: HashMap<(String, String), ToolApprovalTiming>,
    turn_human_wait_ms: HashMap<String, u64>,
    turn_denied_tools: HashMap<String, HashSet<String>>,
    snapshot_base_denials: u32,
}

impl ProjectionTraceability {
    pub(crate) fn set_snapshot_base(&mut self, snapshot: Option<&SessionSnapshot>) {
        self.snapshot_base_denials = snapshot.map_or(0, count_snapshot_permission_denials);
    }

    pub(crate) fn set_admitted_rules(&mut self, execution_id: &str, rules: Vec<(String, u64)>) {
        let mapped = rules
            .into_iter()
            .map(|(id, rev)| CitedRule::new(id, rev))
            .collect();
        self.admitted_rules.insert(execution_id.to_owned(), mapped);
    }

    pub(crate) fn begin_record(&mut self, record: &InvocationRecord) {
        let id = record.request.execution_id.as_str();
        self.reset_execution_events(id);
        let rules: Vec<CitedRule<String>> = record
            .request
            .user_message
            .project_rules()
            .iter()
            .map(|rule| CitedRule::new(rule.id().to_owned(), rule.rev()))
            .collect();
        if rules.is_empty() {
            self.admitted_rules.remove(id);
        } else {
            self.admitted_rules.insert(id.to_owned(), rules);
        }
    }

    fn reset_execution_events(&mut self, execution_id: &str) {
        self.permission_requests
            .retain(|(exec, _), _| exec != execution_id);
        self.tool_approvals
            .retain(|(exec, _), _| exec != execution_id);
        self.turn_human_wait_ms.remove(execution_id);
        self.turn_denied_tools.remove(execution_id);
    }

    pub(crate) fn remove_execution(&mut self, execution_id: &str) {
        self.reset_execution_events(execution_id);
        self.admitted_rules.remove(execution_id);
    }

    pub(crate) fn observe_permission_requested(&mut self, event: &ExecutionEvent) {
        let ExecutionUpdate::PermissionRequested {
            id: permission,
            tool_id,
            ..
        } = event.update()
        else {
            return;
        };
        let execution = event.execution_id().as_str();
        let at = bounded_time(event.observed_at_ms());
        let clipped_tool = clipped(tool_id.as_str(), 256);
        self.permission_requests.insert(
            (execution.to_owned(), permission.as_str().to_owned()),
            PermissionRequestTiming {
                requested_at_ms: at,
                clipped_tool: clipped_tool.clone(),
            },
        );
        let entry = self
            .tool_approvals
            .entry((execution.to_owned(), clipped_tool))
            .or_default();
        if entry.first_requested_at_ms.is_none() {
            entry.first_requested_at_ms = at;
        }
    }

    pub(crate) fn observe_permission_answered(
        &mut self,
        event: &ExecutionEvent,
        message: &mut ConversationMessage,
        tools: &mut [ConversationTool],
        tool_rows: &HashMap<(String, String), usize>,
    ) {
        let ExecutionUpdate::PermissionAnswered {
            id: permission,
            tool_id,
            effect,
            basis,
        } = event.update()
        else {
            return;
        };
        let execution = event.execution_id().as_str();
        let answered_at = bounded_time(event.observed_at_ms());
        let clipped_tool = clipped(tool_id.as_str(), 256);
        let perm_key = (execution.to_owned(), permission.as_str().to_owned());
        let tool_key = (execution.to_owned(), clipped_tool.clone());
        let removed_req = self.permission_requests.remove(&perm_key);
        let had_request = removed_req.is_some()
            || self
                .tool_approvals
                .get(&tool_key)
                .is_some_and(|state| state.first_requested_at_ms.is_some());
        let requested_at = removed_req.and_then(|req| req.requested_at_ms).or_else(|| {
            self.tool_approvals
                .get(&tool_key)
                .and_then(|state| state.first_requested_at_ms)
        });

        if *basis == PermissionAnswerBasis::Person {
            if let (Some(req_ms), Some(ans_ms)) = (requested_at, answered_at) {
                let wait = ans_ms.saturating_sub(req_ms);
                let turn_wait = self
                    .turn_human_wait_ms
                    .entry(execution.to_owned())
                    .or_default();
                *turn_wait = turn_wait.saturating_add(wait);
                let approval = self.tool_approvals.entry(tool_key.clone()).or_default();
                approval.human_wait_ms = approval.human_wait_ms.saturating_add(wait);
            }
            if *effect == PermissionEffect::Deny {
                self.turn_denied_tools
                    .entry(execution.to_owned())
                    .or_default()
                    .insert(clipped_tool);
            }
        }

        if *effect == PermissionEffect::Allow && had_request {
            if let Some(ans_ms) = answered_at {
                let approval = self.tool_approvals.entry(tool_key.clone()).or_default();
                approval.post_approval_start_ms = Some(ans_ms);
                if let Some(&pos) = tool_rows.get(&tool_key) {
                    tools[pos].started_at_ms = Some(ans_ms);
                }
            }
        }

        if let Some(&pos) = tool_rows.get(&tool_key) {
            if let Some(approval) = self.tool_approvals.get(&tool_key) {
                tools[pos].permission_wait_ms =
                    (approval.human_wait_ms > 0).then_some(approval.human_wait_ms);
            }
        }

        self.sync_message_counters(execution, message);
    }

    pub(crate) fn observe_permission_closed(
        &mut self,
        event: &ExecutionEvent,
        message: &mut ConversationMessage,
        tools: &mut [ConversationTool],
        tool_rows: &HashMap<(String, String), usize>,
    ) {
        let (perm_id, fallback_tool, allowed) = match event.update() {
            ExecutionUpdate::PermissionCancelled(record) => (
                record.request().id().as_str(),
                Some(clipped(record.request().tool_id().as_str(), 256)),
                false,
            ),
            ExecutionUpdate::DeadlineAnswered { id, effect, .. } => {
                (id.as_str(), None, *effect == PermissionEffect::Allow)
            }
            _ => return,
        };
        let execution = event.execution_id().as_str();
        let closed_at = bounded_time(event.observed_at_ms());
        let perm_key = (execution.to_owned(), perm_id.to_owned());
        let Some(removed) = self.permission_requests.remove(&perm_key) else {
            return;
        };
        let clipped_tool = fallback_tool.unwrap_or(removed.clipped_tool);
        let tool_key = (execution.to_owned(), clipped_tool);
        if let (Some(req_ms), Some(end_ms)) = (removed.requested_at_ms, closed_at) {
            let wait = end_ms.saturating_sub(req_ms);
            if wait > 0 {
                let turn_wait = self
                    .turn_human_wait_ms
                    .entry(execution.to_owned())
                    .or_default();
                *turn_wait = turn_wait.saturating_add(wait);
                let approval = self.tool_approvals.entry(tool_key.clone()).or_default();
                approval.human_wait_ms = approval.human_wait_ms.saturating_add(wait);
                if let Some(&pos) = tool_rows.get(&tool_key) {
                    tools[pos].permission_wait_ms = Some(approval.human_wait_ms);
                }
            }
            if allowed {
                let approval = self.tool_approvals.entry(tool_key.clone()).or_default();
                approval.post_approval_start_ms = Some(end_ms);
                if let Some(&pos) = tool_rows.get(&tool_key) {
                    tools[pos].started_at_ms = Some(end_ms);
                }
            }
        }
        self.sync_message_counters(execution, message);
    }

    pub(crate) fn observe_tool_outcome(
        &mut self,
        execution: &str,
        clipped_tool_id: &str,
        outcome: Option<ToolOutcomeClass>,
        message: &mut ConversationMessage,
    ) {
        if outcome == Some(ToolOutcomeClass::DeniedByPerson) {
            self.turn_denied_tools
                .entry(execution.to_owned())
                .or_default()
                .insert(clipped_tool_id.to_owned());
            self.sync_message_counters(execution, message);
        }
    }

    pub(crate) fn tool_approval(
        &self,
        execution: &str,
        clipped_tool_id: &str,
    ) -> Option<&ToolApprovalTiming> {
        self.tool_approvals
            .get(&(execution.to_owned(), clipped_tool_id.to_owned()))
    }

    pub(crate) fn total_permission_denials(&self, messages: &[ConversationMessage]) -> Option<u32> {
        let visible_denials: u32 = messages
            .iter()
            .filter_map(|m| m.permission_denials)
            .fold(0u32, u32::saturating_add);
        let total = self.snapshot_base_denials.max(visible_denials);
        (total > 0).then_some(total)
    }

    pub(crate) fn finalize_messages(&self, messages: &mut [ConversationMessage]) {
        for message in messages {
            let admitted = self
                .admitted_rules
                .get(&message.execution_id)
                .map_or(&[][..], Vec::as_slice);
            strip_and_populate_message(message, admitted);
        }
    }

    fn sync_message_counters(&self, execution: &str, message: &mut ConversationMessage) {
        let wait = self.turn_human_wait_ms.get(execution).copied().unwrap_or(0);
        message.human_permission_wait_ms = (wait > 0).then_some(wait);
        let denies = self
            .turn_denied_tools
            .get(execution)
            .map_or(0usize, HashSet::len);
        let count = u32::try_from(denies).unwrap_or(u32::MAX);
        message.permission_denials = (count > 0).then_some(count);
    }
}

fn bounded_time(at: Option<u64>) -> Option<u64> {
    at.filter(|at| *at <= LATEST_TIME_MS)
}

pub(crate) fn apply_invocation_metadata(
    message: &mut ConversationMessage,
    record: &InvocationRecord,
) {
    message.submitted_at_ms = record
        .scheduling
        .first()
        .and_then(|event| bounded_time(event.at_ms));
    message.started_at_ms = record
        .scheduling
        .iter()
        .find(|event| event.stage == InvocationStage::Running)
        .and_then(|event| bounded_time(event.at_ms));
    message.ended_at_ms = record.ending().and_then(|event| bounded_time(event.at_ms));
    message.usage = record.provider_report.as_ref().and_then(report_usage_view);
}

pub(crate) fn report_usage_view(report: &ExecutionReport) -> Option<ConversationPromptUsage> {
    let usage = report.usage()?;
    let view = ConversationPromptUsage {
        input_tokens: usage.input(),
        output_tokens: usage.output(),
        reasoning_tokens: usage.reasoning(),
        cache_read_tokens: usage.cache_read(),
        context_used_tokens: usage.context_used(),
        context_size_tokens: usage.context_size(),
        cost_amount: usage.cost().map(|cost| cost.amount().to_owned()),
        cost_currency: usage.cost().map(|cost| cost.currency().to_owned()),
    };
    (!view.is_empty()).then_some(view)
}

pub(crate) fn session_usage_view(snapshot: &SessionSnapshot) -> Option<ConversationPromptUsage> {
    let mut folded = ConversationPromptUsage::default();
    for record in &snapshot.invocations {
        let Some(usage) = record
            .provider_report
            .as_ref()
            .and_then(ExecutionReport::usage)
        else {
            continue;
        };
        if let Some(tokens) = usage.input() {
            folded.input_tokens = Some(folded.input_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = usage.output() {
            folded.output_tokens = Some(folded.output_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = usage.reasoning() {
            folded.reasoning_tokens =
                Some(folded.reasoning_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = usage.cache_read() {
            folded.cache_read_tokens =
                Some(folded.cache_read_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(used) = usage.context_used() {
            folded.context_used_tokens = Some(used);
        }
        if let Some(size) = usage.context_size() {
            folded.context_size_tokens = Some(size);
        }
        if let Some(cost) = usage.cost() {
            folded.cost_amount = Some(cost.amount().to_owned());
            folded.cost_currency = Some(cost.currency().to_owned());
        }
    }
    (!folded.is_empty()).then_some(folded)
}

pub(crate) fn count_invocation_permission_denials(record: &InvocationRecord) -> u32 {
    let mut denied_tools: HashSet<String> = HashSet::new();
    for event in &record.events {
        match event.update() {
            ExecutionUpdate::PermissionAnswered {
                tool_id,
                effect: PermissionEffect::Deny,
                basis: PermissionAnswerBasis::Person,
                ..
            } => {
                denied_tools.insert(clipped(tool_id.as_str(), 256));
            }
            ExecutionUpdate::Tool(update)
                if update.outcome_class() == Some(ToolOutcomeClass::DeniedByPerson) =>
            {
                denied_tools.insert(clipped(update.id().as_str(), 256));
            }
            _ => {}
        }
    }
    u32::try_from(denied_tools.len()).unwrap_or(u32::MAX)
}

pub(crate) fn count_snapshot_permission_denials(snapshot: &SessionSnapshot) -> u32 {
    snapshot
        .invocations
        .iter()
        .map(count_invocation_permission_denials)
        .fold(0u32, u32::saturating_add)
}

pub(crate) fn recompute_display_text(message: &mut ConversationMessage) {
    let mut text = String::new();
    for part in &message.parts {
        if part.kind == "text" {
            text.push_str(&part.text);
        }
    }
    message.display_text = text;
}

fn strip_and_populate_message(message: &mut ConversationMessage, admitted: &[CitedRule<String>]) {
    message.rule_citations.clear();
    let last_text_idx = message.parts.iter().rposition(|part| part.kind == "text");
    let has_later_tool = last_text_idx.is_some_and(|idx| {
        message.parts[idx + 1..]
            .iter()
            .any(|part| part.kind == "tool")
    });
    let mut stripped_empty_tail = false;
    if let Some(idx) = last_text_idx.filter(|_| !has_later_tool) {
        let extracted = extract_rule_citations(&message.parts[idx].text, admitted);
        if extracted.stripped_trailer {
            let clean = extracted.display_text.to_owned();
            stripped_empty_tail = clean.is_empty();
            let verified: Vec<(String, u64)> = extracted
                .verified
                .into_iter()
                .map(|rule| (rule.id.to_owned(), rule.rev))
                .collect();
            let old_len = message.parts[idx].text.len();
            message.retained_text = message
                .retained_text
                .saturating_sub(old_len)
                .saturating_add(clean.len());
            message.parts[idx].text = clean;
            message.rule_citations = verified;
        }
    }
    if stripped_empty_tail {
        if let Some(idx) = last_text_idx {
            if let Some(prev_idx) = message.parts[..idx]
                .iter()
                .rposition(|part| part.kind == "text" && !part.text.is_empty())
            {
                let trimmed_len = message.parts[prev_idx]
                    .text
                    .trim_end_matches([' ', '\t', '\r', '\n'])
                    .len();
                let old_len = message.parts[prev_idx].text.len();
                if trimmed_len < old_len {
                    message.parts[prev_idx].text.truncate(trimmed_len);
                    message.retained_text =
                        message.retained_text.saturating_sub(old_len - trimmed_len);
                }
            }
        }
    }
    recompute_display_text(message);
}
