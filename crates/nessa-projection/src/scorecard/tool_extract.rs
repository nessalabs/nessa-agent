use super::{
    tools::{group_key_of, groups_of},
    ScorecardTestsStand, ScorecardTestsState, ScorecardToolFailure, ScorecardToolGroupKind,
    ScorecardToolNotRunBy, ScorecardToolRunEnd,
};
use nessa_agent_domain::agent_execution::{
    executions::InvocationStage,
    permissions::PermissionEffect,
    tools::{ToolContentView, ToolKind, ToolOutcomeClass, ToolStatus},
};
use nessa_agent_ports::agent_execution::{
    agents::resumed_request,
    executions::ExecutionUpdate,
    permissions::PermissionAnswerBasis,
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_session_view::domain::LATEST_TIME_MS;
use nessa_trace_core::tools::ToolOutcomeClass as TraceToolOutcome;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct ExtractedCall {
    pub id: String,
    pub turn: u32,
    pub turn_text: String,
    pub turn_id: String,
    pub tool_call_id: String,
    pub kind: ScorecardToolGroupKind,
    pub target: String,
    pub end: ScorecardToolRunEnd,
    pub exec_start_ms: Option<u64>,
    pub exec_end_ms: Option<u64>,
    pub diff_additions: u64,
    pub diff_deletions: u64,
}

#[derive(Clone, Debug, Default)]
pub struct SessionToolFacts {
    pub calls: Vec<ExtractedCall>,
    pub trailing_fail_streak: u32,
    pub newest_still_failing_command: Option<String>,
    pub tests: Option<ScorecardTestsStand>,
    pub is_pushed: Option<bool>,
    pub diff_totals: Option<(u64, u64)>,
}

pub fn extract_session_tool_facts(
    snapshot: Option<&SessionSnapshot>,
    live_turn_ids: &HashSet<String>,
) -> SessionToolFacts {
    let Some(snapshot) = snapshot else {
        return SessionToolFacts::default();
    };
    let mut calls = Vec::new();
    let mut command_fail_streaks: HashMap<String, u32> = HashMap::new();
    let mut total_additions = 0u64;
    let mut total_deletions = 0u64;
    let mut saw_diff = false;
    let mut saw_unpushed_edit = false;
    let mut saw_completed_push = false;

    for (inv_idx, record) in snapshot.invocations.iter().enumerate() {
        let turn_num = u32::try_from(inv_idx + 1).unwrap_or(u32::MAX);
        let turn_id = record.request.execution_id.as_str().to_owned();
        let turn_text = clip_str(
            resumed_request(record).unwrap_or_else(|| record.request.user_message.text_str()),
            240,
        );
        let turn_cancelled = record
            .scheduling
            .last()
            .is_some_and(|e| e.stage == InvocationStage::Cancelled);
        let turn_is_live =
            record.result.is_none() && !turn_cancelled && live_turn_ids.contains(&turn_id);

        let inv_calls = extract_invocation_calls(
            record,
            turn_num,
            &turn_id,
            &turn_text,
            turn_cancelled,
            turn_is_live,
        );

        for call in inv_calls {
            if matches!(call.end, ScorecardToolRunEnd::Completed { .. })
                && (call.diff_additions > 0 || call.diff_deletions > 0)
            {
                saw_diff = true;
                total_additions = total_additions.saturating_add(call.diff_additions);
                total_deletions = total_deletions.saturating_add(call.diff_deletions);
            }
            if call.kind == ScorecardToolGroupKind::Edit
                && matches!(call.end, ScorecardToolRunEnd::Completed { .. })
            {
                saw_unpushed_edit = true;
                saw_completed_push = false;
            }
            if call.kind == ScorecardToolGroupKind::Command
                && is_git_push_command(&call.target)
                && matches!(call.end, ScorecardToolRunEnd::Completed { .. })
            {
                saw_completed_push = true;
                saw_unpushed_edit = false;
            }

            if call.kind == ScorecardToolGroupKind::Command {
                let group_key = group_key_of(call.kind, &call.target);
                match &call.end {
                    ScorecardToolRunEnd::Completed { .. } => {
                        command_fail_streaks.insert(group_key, 0);
                    }
                    ScorecardToolRunEnd::Failed { why } => {
                        let outcome = match why {
                            Some(ScorecardToolFailure::ExitCode) => {
                                TraceToolOutcome::NonZeroExit { code: 1 }
                            }
                            Some(ScorecardToolFailure::TimedOut) => TraceToolOutcome::TimedOut,
                            Some(ScorecardToolFailure::RefusedByRule) => {
                                TraceToolOutcome::DeniedByPolicy
                            }
                            Some(ScorecardToolFailure::Connection) => {
                                TraceToolOutcome::McpTransportFailure
                            }
                            Some(ScorecardToolFailure::AgentError) | None => {
                                TraceToolOutcome::ProviderToolError
                            }
                        };
                        if outcome.is_executed_fault() {
                            let entry = command_fail_streaks.entry(group_key).or_insert(0);
                            *entry = entry.saturating_add(1);
                        }
                    }
                    ScorecardToolRunEnd::NotRun { .. }
                    | ScorecardToolRunEnd::Waiting
                    | ScorecardToolRunEnd::Running => {}
                }
            }
            calls.push(call);
        }
    }

    let mut newest_still_failing_command = None;
    let mut newest_failing_key = None;
    let groups = groups_of(&calls);
    let failing_cmd_keys: HashSet<&str> = groups
        .iter()
        .filter(|g| g.kind == ScorecardToolGroupKind::Command && g.is_failing)
        .map(|g| g.key.as_str())
        .collect();
    for call in calls.iter().rev() {
        if call.kind == ScorecardToolGroupKind::Command {
            let key = group_key_of(call.kind, &call.target);
            if failing_cmd_keys.contains(key.as_str()) {
                newest_still_failing_command = Some(call.target.clone());
                newest_failing_key = Some(key);
                break;
            }
        }
    }

    let newest_streak = newest_failing_key
        .as_deref()
        .and_then(|k| command_fail_streaks.get(k).copied())
        .unwrap_or(0);
    let max_active_streak = failing_cmd_keys
        .iter()
        .filter_map(|k| command_fail_streaks.get(*k).copied())
        .max()
        .unwrap_or(0);
    let trailing_fail_streak = if newest_streak >= 3 {
        newest_streak
    } else {
        max_active_streak
    };

    let mut latest_test: Option<ScorecardTestsStand> = None;
    for call in calls.iter().rev() {
        if call.kind == ScorecardToolGroupKind::Command && is_test_command(&call.target) {
            match call.end {
                ScorecardToolRunEnd::Completed { .. } => {
                    latest_test = Some(ScorecardTestsStand::Ran {
                        state: ScorecardTestsState::Passed,
                        command: call.target.clone(),
                    });
                    break;
                }
                ScorecardToolRunEnd::Failed { .. } => {
                    latest_test = Some(ScorecardTestsStand::Ran {
                        state: ScorecardTestsState::Failing,
                        command: call.target.clone(),
                    });
                    break;
                }
                _ => {}
            }
        }
    }
    let tests = latest_test.or_else(|| (!calls.is_empty()).then_some(ScorecardTestsStand::NotRun));

    let is_pushed = if saw_completed_push {
        Some(true)
    } else if saw_unpushed_edit {
        Some(false)
    } else {
        None
    };

    SessionToolFacts {
        calls,
        trailing_fail_streak,
        newest_still_failing_command,
        tests,
        is_pushed,
        diff_totals: saw_diff.then_some((total_additions, total_deletions)),
    }
}

#[derive(Default)]
struct RawCallAcc {
    tool_id: String,
    kind: Option<ToolKind>,
    status: Option<ToolStatus>,
    title: Option<String>,
    tool_name: Option<String>,
    mcp_label: Option<String>,
    input_raw: Option<String>,
    path: Option<String>,
    outcome_class: Option<ToolOutcomeClass>,
    denied_by_person: bool,
    first_seen_ms: Option<u64>,
    approved_at_ms: Option<u64>,
    started_at_ms: Option<u64>,
    ended_at_ms: Option<u64>,
    had_perm_request: bool,
    diff_additions: u64,
    diff_deletions: u64,
}

fn bounded(at: Option<u64>) -> Option<u64> {
    at.filter(|ms| *ms <= LATEST_TIME_MS)
}

fn extract_invocation_calls(
    record: &InvocationRecord,
    turn: u32,
    turn_id: &str,
    turn_text: &str,
    turn_cancelled: bool,
    turn_is_live: bool,
) -> Vec<ExtractedCall> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, RawCallAcc> = HashMap::new();

    for event in &record.events {
        let at_ms = bounded(event.observed_at_ms());
        match event.update() {
            ExecutionUpdate::PermissionRequested { tool_id, .. } => {
                let id = tool_id.as_str().to_owned();
                let acc = map.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    RawCallAcc {
                        tool_id: id,
                        first_seen_ms: at_ms,
                        ..Default::default()
                    }
                });
                acc.had_perm_request = true;
            }
            ExecutionUpdate::PermissionAnswered {
                tool_id,
                effect,
                basis,
                ..
            } => {
                let id = tool_id.as_str().to_owned();
                let acc = map.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    RawCallAcc {
                        tool_id: id,
                        first_seen_ms: at_ms,
                        ..Default::default()
                    }
                });
                if *effect == PermissionEffect::Deny && *basis == PermissionAnswerBasis::Person {
                    acc.denied_by_person = true;
                    acc.ended_at_ms = at_ms.or(acc.ended_at_ms);
                } else if *effect == PermissionEffect::Allow && acc.had_perm_request {
                    acc.approved_at_ms = at_ms;
                }
            }
            ExecutionUpdate::Tool(update) => {
                let id = update.id().as_str().to_owned();
                let acc = map.entry(id.clone()).or_insert_with(|| {
                    order.push(id.clone());
                    RawCallAcc {
                        tool_id: id,
                        first_seen_ms: at_ms,
                        ..Default::default()
                    }
                });
                if let Some(k) = update.kind() {
                    acc.kind = Some(*k);
                }
                if let Some(st) = update.status() {
                    acc.status = Some(*st);
                    match st {
                        ToolStatus::Running if acc.started_at_ms.is_none() => {
                            acc.started_at_ms = at_ms;
                        }
                        ToolStatus::Completed | ToolStatus::Failed => {
                            if acc.started_at_ms.is_none() {
                                acc.started_at_ms = acc.first_seen_ms.or(at_ms);
                            }
                            acc.ended_at_ms = at_ms;
                        }
                        _ => {}
                    }
                }
                if let Some(t) = update.title().as_ref().filter(|s| !s.trim().is_empty()) {
                    acc.title = Some(t.clone());
                }
                if let Some(name) = update.tool_name() {
                    acc.tool_name = Some(name.to_owned());
                }
                if let Some(mcp) = update.mcp_tool() {
                    acc.mcp_label = Some(format!("{}/{}", mcp.server(), mcp.tool()));
                }
                if let Some(inp) = update.input() {
                    acc.input_raw = Some(inp.as_str().to_owned());
                } else if acc.input_raw.is_none() {
                    if let Some(args) = update.mcp_arguments() {
                        acc.input_raw = Some(args.as_str().to_owned());
                    }
                }
                if let Some(locs) = update.locations().as_ref() {
                    if let Some(first) = locs.first() {
                        acc.path = Some(first.path().as_str().to_owned());
                    }
                }
                if let Some(content) = update.content().as_ref() {
                    for item in content {
                        if let ToolContentView::Diff { path, old, new } = item.view() {
                            if acc.path.is_none() {
                                acc.path = Some(path.as_str().to_owned());
                            }
                            let (add, del) = count_diff_lines(old, new);
                            acc.diff_additions = acc.diff_additions.saturating_add(add);
                            acc.diff_deletions = acc.diff_deletions.saturating_add(del);
                        }
                    }
                }
                if let Some(oc) = update.outcome_class() {
                    acc.outcome_class = Some(oc);
                    if oc == ToolOutcomeClass::DeniedByPerson {
                        acc.denied_by_person = true;
                    }
                    if acc.started_at_ms.is_none() {
                        acc.started_at_ms = acc.first_seen_ms.or(at_ms);
                    }
                    if acc.ended_at_ms.is_none() {
                        acc.ended_at_ms = at_ms;
                    }
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::with_capacity(order.len());
    for id in order {
        let Some(acc) = map.remove(&id) else {
            continue;
        };
        let kind = map_group_kind(acc.kind);
        let target = derive_target(kind, &acc);
        let exec_start = acc
            .approved_at_ms
            .or(acc.started_at_ms)
            .or(acc.first_seen_ms);
        let exec_end = acc.ended_at_ms;
        let duration_ms = match (exec_start, exec_end) {
            (Some(s), Some(e)) => Some(e.saturating_sub(s)),
            _ => None,
        };
        let end = resolve_run_end(&acc, duration_ms, turn_cancelled, turn_is_live);
        let (exec_start_ms, exec_end_ms) = match &end {
            ScorecardToolRunEnd::Completed { .. } | ScorecardToolRunEnd::Failed { .. } => {
                (exec_start, exec_end)
            }
            ScorecardToolRunEnd::Running => (exec_start, None),
            _ => (None, None),
        };
        out.push(ExtractedCall {
            id: format!("{turn_id}:{id}"),
            turn,
            turn_text: turn_text.to_owned(),
            turn_id: turn_id.to_owned(),
            tool_call_id: id,
            kind,
            target,
            end,
            exec_start_ms,
            exec_end_ms,
            diff_additions: acc.diff_additions,
            diff_deletions: acc.diff_deletions,
        });
    }
    out
}

fn map_group_kind(kind: Option<ToolKind>) -> ScorecardToolGroupKind {
    match kind {
        Some(ToolKind::Execute) => ScorecardToolGroupKind::Command,
        Some(ToolKind::Edit | ToolKind::Delete | ToolKind::Move) => ScorecardToolGroupKind::Edit,
        Some(ToolKind::Read) => ScorecardToolGroupKind::Read,
        Some(ToolKind::Search) => ScorecardToolGroupKind::Search,
        _ => ScorecardToolGroupKind::Other,
    }
}

fn resolve_run_end(
    acc: &RawCallAcc,
    duration_ms: Option<u64>,
    turn_cancelled: bool,
    turn_is_live: bool,
) -> ScorecardToolRunEnd {
    if acc.denied_by_person || acc.outcome_class == Some(ToolOutcomeClass::DeniedByPerson) {
        return ScorecardToolRunEnd::NotRun {
            by: ScorecardToolNotRunBy::You,
        };
    }
    if acc.outcome_class == Some(ToolOutcomeClass::CancelledByStop) {
        return ScorecardToolRunEnd::NotRun {
            by: ScorecardToolNotRunBy::Stop,
        };
    }
    if let Some(why) = map_failure_cause(acc.outcome_class) {
        return ScorecardToolRunEnd::Failed { why: Some(why) };
    }
    match acc.status {
        Some(ToolStatus::Completed) => ScorecardToolRunEnd::Completed { ms: duration_ms },
        Some(ToolStatus::Failed) => ScorecardToolRunEnd::Failed {
            why: map_failure_cause(acc.outcome_class),
        },
        Some(ToolStatus::Running) if turn_is_live => ScorecardToolRunEnd::Running,
        Some(ToolStatus::Pending) | None if turn_is_live => ScorecardToolRunEnd::Waiting,
        _ if turn_cancelled => ScorecardToolRunEnd::NotRun {
            by: ScorecardToolNotRunBy::Stop,
        },
        _ => match acc.outcome_class {
            Some(ToolOutcomeClass::Ok) => ScorecardToolRunEnd::Completed { ms: duration_ms },
            Some(_) => ScorecardToolRunEnd::Failed {
                why: map_failure_cause(acc.outcome_class),
            },
            None => ScorecardToolRunEnd::NotRun {
                by: ScorecardToolNotRunBy::Stop,
            },
        },
    }
}

fn map_failure_cause(outcome: Option<ToolOutcomeClass>) -> Option<ScorecardToolFailure> {
    match outcome? {
        ToolOutcomeClass::NonZeroExit { .. } => Some(ScorecardToolFailure::ExitCode),
        ToolOutcomeClass::TimedOut => Some(ScorecardToolFailure::TimedOut),
        ToolOutcomeClass::DeniedByPolicy => Some(ScorecardToolFailure::RefusedByRule),
        ToolOutcomeClass::McpTransportFailure => Some(ScorecardToolFailure::Connection),
        ToolOutcomeClass::ProviderToolError => Some(ScorecardToolFailure::AgentError),
        ToolOutcomeClass::Ok
        | ToolOutcomeClass::DeniedByPerson
        | ToolOutcomeClass::CancelledByStop => None,
    }
}

fn derive_target(kind: ScorecardToolGroupKind, acc: &RawCallAcc) -> String {
    let parsed: Option<Value> = acc
        .input_raw
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok());
    let json_field = |keys: &[&str]| -> Option<String> {
        let obj = parsed.as_ref()?.as_object()?;
        for key in keys {
            if let Some(val) = obj.get(*key) {
                if let Some(s) = val.as_str().filter(|s| !s.trim().is_empty()) {
                    return Some(s.trim().to_owned());
                }
                if let Some(arr) = val.as_array() {
                    let parts: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
                    if !parts.is_empty() {
                        return Some(parts.join(" "));
                    }
                }
            }
        }
        None
    };

    let raw = match kind {
        ScorecardToolGroupKind::Command => json_field(&["command", "cmd", "script", "argv"])
            .or_else(|| acc.title.clone())
            .or_else(|| acc.tool_name.clone()),
        ScorecardToolGroupKind::Edit | ScorecardToolGroupKind::Read => acc
            .path
            .clone()
            .or_else(|| {
                json_field(&[
                    "path",
                    "file_path",
                    "filePath",
                    "target_file",
                    "AbsolutePath",
                    "TargetFile",
                ])
            })
            .or_else(|| acc.title.clone())
            .or_else(|| acc.tool_name.clone()),
        ScorecardToolGroupKind::Search => {
            json_field(&["pattern", "query", "q", "regex", "glob", "find"])
                .or_else(|| acc.path.clone())
                .or_else(|| acc.title.clone())
                .or_else(|| acc.tool_name.clone())
        }
        ScorecardToolGroupKind::Other => acc
            .mcp_label
            .clone()
            .or_else(|| json_field(&["url", "query", "topic", "question"]))
            .or_else(|| acc.title.clone())
            .or_else(|| acc.tool_name.clone()),
    };

    let chosen = raw
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| acc.tool_id.clone());
    clip_str(&chosen, 512)
}

fn count_diff_lines(old_text: Option<&str>, new_text: &str) -> (u64, u64) {
    let old_lines: Vec<&str> = old_text.map_or_else(Vec::new, |t| t.lines().collect());
    let new_lines: Vec<&str> = new_text.lines().collect();
    let min_len = old_lines.len().min(new_lines.len());
    let mut prefix = 0usize;
    while prefix < min_len && old_lines[prefix] == new_lines[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while prefix + suffix < min_len
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];
    if old_mid.is_empty() || new_mid.is_empty() {
        return (
            u64::try_from(new_mid.len()).unwrap_or(0),
            u64::try_from(old_mid.len()).unwrap_or(0),
        );
    }
    let unchanged = if old_mid.len().saturating_mul(new_mid.len()) <= 1_048_576 {
        lcs_len(old_mid, new_mid)
    } else {
        multiset_common_len(old_mid, new_mid)
    };
    (
        u64::try_from(new_mid.len().saturating_sub(unchanged)).unwrap_or(0),
        u64::try_from(old_mid.len().saturating_sub(unchanged)).unwrap_or(0),
    )
}

fn lcs_len(a: &[&str], b: &[&str]) -> usize {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut prev = vec![0u32; short.len() + 1];
    let mut curr = vec![0u32; short.len() + 1];
    for &line in long {
        for (idx, &other) in short.iter().enumerate() {
            curr[idx + 1] = if line == other {
                prev[idx].saturating_add(1)
            } else {
                prev[idx + 1].max(curr[idx])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    usize::try_from(prev[short.len()]).unwrap_or(0)
}

fn multiset_common_len<'a>(a: &[&'a str], b: &[&'a str]) -> usize {
    let mut counts: HashMap<&'a str, usize> = HashMap::new();
    for &line in a {
        *counts.entry(line).or_insert(0) += 1;
    }
    let mut common = 0usize;
    for &line in b {
        if let Some(left) = counts.get_mut(line) {
            if *left > 0 {
                *left -= 1;
                common += 1;
            }
        }
    }
    common
}

fn is_test_command(cmd: &str) -> bool {
    let lower = cmd.trim().to_ascii_lowercase();
    let segments: Vec<&str> = lower.split_whitespace().collect();
    if segments.is_empty() {
        return false;
    }
    let prog = segments[0].rsplit('/').next().unwrap_or(segments[0]);
    match prog {
        "pytest" | "vitest" | "jest" | "rspec" | "ctest" | "phpunit" => true,
        "cargo" => segments
            .get(1)
            .is_some_and(|s| matches!(*s, "test" | "nextest")),
        "pnpm" | "npm" | "yarn" | "bun" => segments
            .iter()
            .skip(1)
            .any(|s| matches!(*s, "test" | "vitest" | "jest" | "playwright")),
        "go" | "dotnet" | "mix" | "gradle" | "mvn" => segments.get(1).is_some_and(|s| *s == "test"),
        "npx" => segments
            .get(1)
            .is_some_and(|s| matches!(*s, "vitest" | "jest" | "playwright")),
        _ => false,
    }
}

fn is_git_push_command(cmd: &str) -> bool {
    let lower = cmd.trim().to_ascii_lowercase();
    let segments: Vec<&str> = lower.split_whitespace().collect();
    segments.len() >= 2 && segments[0].rsplit('/').next() == Some("git") && segments[1] == "push"
}

fn clip_str(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
}
