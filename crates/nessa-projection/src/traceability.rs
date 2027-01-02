use crate::projection::clipped;
use nessa_agent_domain::agent_execution::{
    executions::InvocationStage,
    permissions::PermissionEffect,
    tools::{ToolKind, ToolOutcomeClass, ToolStatus},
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
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub(crate) struct ProjectionUsage {
    permission_requests: HashMap<(String, String), String>,
    approved_starts: HashMap<(String, String), u64>,
    denied_tools: HashMap<String, HashSet<String>>,
}

impl ProjectionUsage {
    pub(crate) fn begin_record(&mut self, message: &mut ConversationMessage, id: &str) {
        self.remove(id);
        message.submitted_at_ms = None;
        message.started_at_ms = None;
        message.ended_at_ms = None;
        message.permission_denials = None;
        message.usage = None;
    }

    pub(crate) fn remove(&mut self, id: &str) {
        self.permission_requests.retain(|(exec, _), _| exec != id);
        self.approved_starts.retain(|(exec, _), _| exec != id);
        self.denied_tools.remove(id);
    }

    pub(crate) fn observe_event(
        &mut self,
        event: &ExecutionEvent,
        message: &mut ConversationMessage,
        tools: &mut [ConversationTool],
        tool_rows: &HashMap<(String, String), usize>,
    ) {
        let exec = event.execution_id().as_str();
        let at = bounded_time(event.observed_at_ms());
        match event.update() {
            ExecutionUpdate::PermissionRequested { id, tool_id, .. } => {
                self.permission_requests.insert(
                    (exec.to_owned(), id.as_str().to_owned()),
                    clipped(tool_id.as_str(), 256),
                );
            }
            ExecutionUpdate::PermissionAnswered {
                id,
                tool_id,
                effect,
                basis,
            } => {
                let had_req = self
                    .permission_requests
                    .remove(&(exec.to_owned(), id.as_str().to_owned()))
                    .is_some();
                let clipped_tool = clipped(tool_id.as_str(), 256);
                if *basis == PermissionAnswerBasis::Person && *effect == PermissionEffect::Deny {
                    self.note_denial(exec, clipped_tool, message);
                } else if *effect == PermissionEffect::Allow && had_req {
                    self.note_approval(exec, clipped_tool, at, tools, tool_rows);
                }
            }
            ExecutionUpdate::DeadlineAnswered { id, effect, .. } => {
                if let Some(clipped_tool) = self
                    .permission_requests
                    .remove(&(exec.to_owned(), id.as_str().to_owned()))
                {
                    if *effect == PermissionEffect::Allow {
                        self.note_approval(exec, clipped_tool, at, tools, tool_rows);
                    }
                }
            }
            ExecutionUpdate::Tool(update) => {
                let clipped_tool = clipped(update.id().as_str(), 256);
                if update.outcome_class() == Some(ToolOutcomeClass::DeniedByPerson) {
                    self.note_denial(exec, clipped_tool.clone(), message);
                }
                let key = (exec.to_owned(), clipped_tool);
                if let (Some(&approved), Some(&pos)) =
                    (self.approved_starts.get(&key), tool_rows.get(&key))
                {
                    if tools[pos].started_at_ms.is_none_or(|s| s < approved) {
                        tools[pos].started_at_ms = Some(approved);
                    }
                }
            }
            _ => {}
        }
    }

    fn note_denial(&mut self, exec: &str, tool_id: String, message: &mut ConversationMessage) {
        let set = self.denied_tools.entry(exec.to_owned()).or_default();
        set.insert(tool_id);
        let count = u32::try_from(set.len()).unwrap_or(u32::MAX);
        message.permission_denials = (count > 0).then_some(count);
    }

    fn note_approval(
        &mut self,
        exec: &str,
        tool_id: String,
        at: Option<u64>,
        tools: &mut [ConversationTool],
        tool_rows: &HashMap<(String, String), usize>,
    ) {
        let Some(ans_ms) = at else {
            return;
        };
        let key = (exec.to_owned(), tool_id);
        self.approved_starts.insert(key.clone(), ans_ms);
        if let Some(&pos) = tool_rows.get(&key) {
            tools[pos].started_at_ms = Some(ans_ms);
        }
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

fn report_usage_view(report: &ExecutionReport) -> Option<ConversationPromptUsage> {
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
    let mut banked_usd_micros = 0u64;
    let mut current_usd_micros = 0u64;
    let mut saw_usd = false;
    for record in &snapshot.invocations {
        let Some(usage) = record
            .provider_report
            .as_ref()
            .and_then(ExecutionReport::usage)
        else {
            continue;
        };
        if let Some(t) = usage.input() {
            folded.input_tokens = Some(folded.input_tokens.unwrap_or(0).saturating_add(t));
        }
        if let Some(t) = usage.output() {
            folded.output_tokens = Some(folded.output_tokens.unwrap_or(0).saturating_add(t));
        }
        if let Some(t) = usage.reasoning() {
            folded.reasoning_tokens = Some(folded.reasoning_tokens.unwrap_or(0).saturating_add(t));
        }
        if let Some(t) = usage.cache_read() {
            folded.cache_read_tokens =
                Some(folded.cache_read_tokens.unwrap_or(0).saturating_add(t));
        }
        if let Some(used) = usage.context_used() {
            folded.context_used_tokens = Some(used);
        }
        if let Some(size) = usage.context_size() {
            folded.context_size_tokens = Some(size);
        }
        if let Some(cost) = usage.cost() {
            if cost.currency().eq_ignore_ascii_case("USD") {
                if let Some(micros) = parse_usd_micros(cost.amount()) {
                    if !saw_usd || micros >= current_usd_micros {
                        current_usd_micros = micros;
                    } else {
                        banked_usd_micros = banked_usd_micros.saturating_add(current_usd_micros);
                        current_usd_micros = micros;
                    }
                    saw_usd = true;
                    folded.cost_amount = Some(if banked_usd_micros == 0 {
                        cost.amount().to_owned()
                    } else {
                        let total = banked_usd_micros.saturating_add(current_usd_micros);
                        format!("{}.{:06}", total / 1_000_000, total % 1_000_000)
                    });
                    folded.cost_currency = Some(cost.currency().to_owned());
                    continue;
                }
            }
            folded.cost_amount = Some(cost.amount().to_owned());
            folded.cost_currency = Some(cost.currency().to_owned());
        }
    }
    (!folded.is_empty()).then_some(folded)
}

fn parse_usd_micros(amount: &str) -> Option<u64> {
    let trimmed = amount.trim().strip_prefix('$').unwrap_or(amount.trim());
    if trimmed.is_empty() {
        return None;
    }
    let (w, f) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    let whole: u64 = if w.is_empty() { 0 } else { w.parse().ok()? };
    if !f.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut padded = [b'0'; 6];
    for (idx, byte) in f.bytes().take(6).enumerate() {
        padded[idx] = byte;
    }
    let mut frac: u64 = std::str::from_utf8(&padded).ok()?.parse().ok()?;
    if f.len() > 6 && f.as_bytes()[6] >= b'5' {
        frac = frac.saturating_add(1);
    }
    whole.checked_mul(1_000_000)?.checked_add(frac)
}

pub(crate) fn tool_kind_name(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Search => "search",
        ToolKind::Fetch => "fetch",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::SwitchMode => "switch_mode",
        ToolKind::Other => "other",
    }
}

pub(crate) fn tool_status_name(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Pending => "pending",
        ToolStatus::Running => "running",
        ToolStatus::Completed => "completed",
        ToolStatus::Failed => "failed",
    }
}
