use super::{
    tool_extract::ExtractedCall, ScorecardExternalWait, ScorecardLongestWait, ScorecardTimeSpent,
};
use nessa_agent_domain::agent_execution::executions::InvocationStage;
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    permissions::PermissionAnswerBasis,
    providers::ExecutionReport,
    sessions::{InvocationRecord, SessionSnapshot},
};
use nessa_session_view::{
    domain::LATEST_TIME_MS,
    view::{OwnerDecision, OwnerDecisionOutcome},
};
use nessa_trace_core::timeline::{
    fold_turn_timeline, owner_ask_windows, SessionTimeline, TimelineWindow, TurnBounds,
};
use std::collections::{HashMap, HashSet};

pub fn sum_snapshot_usd_cost_micros(snapshot: &SessionSnapshot) -> Option<u64> {
    let mut banked_series = 0u64;
    let mut current_series = 0u64;
    let mut saw = false;
    for inv in &snapshot.invocations {
        let Some(cost) = inv
            .provider_report
            .as_ref()
            .and_then(ExecutionReport::usage)
            .and_then(|u| u.cost())
        else {
            continue;
        };
        if !cost.currency().eq_ignore_ascii_case("USD") {
            continue;
        }
        if let Some(micros) = parse_usd_to_micros(cost.amount()) {
            if !saw || micros >= current_series {
                current_series = micros;
            } else {
                banked_series = banked_series.saturating_add(current_series);
                current_series = micros;
            }
            saw = true;
        }
    }
    saw.then_some(banked_series.saturating_add(current_series))
}

pub fn parse_usd_to_micros(amount: &str) -> Option<u64> {
    let trimmed = amount.trim().strip_prefix('$').unwrap_or(amount.trim());
    if trimmed.is_empty() {
        return None;
    }
    let (whole_str, frac_str) = match trimmed.split_once('.') {
        Some((w, f)) => (w, f),
        None => (trimmed, ""),
    };
    let whole: u64 = if whole_str.is_empty() {
        0
    } else {
        whole_str.parse().ok()?
    };
    if !frac_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut padded = [b'0'; 6];
    for (idx, byte) in frac_str.bytes().take(6).enumerate() {
        padded[idx] = byte;
    }
    let frac_text = std::str::from_utf8(&padded).ok()?;
    let mut frac: u64 = frac_text.parse().ok()?;
    if frac_str.len() > 6 && frac_str.as_bytes()[6] >= b'5' {
        frac = frac.saturating_add(1);
    }
    whole.checked_mul(1_000_000)?.checked_add(frac)
}

fn bounded(at: Option<u64>) -> Option<u64> {
    at.filter(|ms| *ms <= LATEST_TIME_MS)
}

pub fn compute_session_time_spent(
    snapshot: Option<&SessionSnapshot>,
    calls: &[ExtractedCall],
    app_waits: &[ScorecardExternalWait],
    decisions: &[OwnerDecision],
    live_turn_ids: &HashSet<String>,
    now_ms: u64,
) -> Option<ScorecardTimeSpent> {
    let invocations: &[InvocationRecord] = snapshot.map_or(&[], |s| s.invocations.as_slice());
    if invocations.is_empty() && decisions.is_empty() {
        return None;
    }

    let mut calls_by_turn: HashMap<&str, Vec<&ExtractedCall>> = HashMap::new();
    for call in calls {
        calls_by_turn
            .entry(call.turn_id.as_str())
            .or_default()
            .push(call);
    }

    let mut app_by_turn: HashMap<&str, Vec<&ScorecardExternalWait>> = HashMap::new();
    for wait in app_waits {
        app_by_turn
            .entry(wait.execution_id.as_str())
            .or_default()
            .push(wait);
    }

    let mut session = SessionTimeline::new();
    let mut turn_spans: Vec<(u64, u64)> = Vec::new();
    let mut longest: Option<ScorecardLongestWait> = None;
    let mut consider_wait = |ms: u64, on: &str| {
        if ms == 0 || on.trim().is_empty() {
            return;
        }
        let replace = longest.as_ref().is_none_or(|cur| ms > cur.ms);
        if replace {
            longest = Some(ScorecardLongestWait {
                ms,
                on: on.trim().chars().take(240).collect(),
            });
        }
    };

    for record in invocations {
        let exec_id = record.request.execution_id.as_str();
        let Some(submitted_ms) = record.scheduling.first().and_then(|e| bounded(e.at_ms)) else {
            continue;
        };
        let started_ms = record
            .scheduling
            .iter()
            .find(|e| e.stage == InvocationStage::Running)
            .and_then(|e| bounded(e.at_ms));
        let ended_ms = record
            .ending()
            .and_then(|e| bounded(e.at_ms))
            .or_else(|| live_turn_ids.contains(exec_id).then_some(now_ms));
        let Some(settled_ms) = ended_ms else {
            continue;
        };
        let settled_ms = settled_ms.max(submitted_ms);
        turn_spans.push((submitted_ms, settled_ms));

        let mut windows: Vec<TimelineWindow> = Vec::new();
        if let Some(turn_calls) = calls_by_turn.get(exec_id) {
            for call in turn_calls {
                if let Some(s) = call.exec_start_ms {
                    let e = call.exec_end_ms.unwrap_or(settled_ms);
                    if e > s {
                        windows.push(TimelineWindow::tool_exec(s, e));
                    }
                }
            }
        }

        collect_invocation_human_waits(record, settled_ms, &mut windows, &mut consider_wait);

        if let Some(turn_apps) = app_by_turn.get(exec_id) {
            for wait in turn_apps {
                let end = wait.ended_at_ms.unwrap_or(settled_ms);
                if end > wait.requested_at_ms {
                    windows.push(TimelineWindow::user_permission(wait.requested_at_ms, end));
                    consider_wait(end - wait.requested_at_ms, &wait.tool_name);
                }
            }
        }

        for row in decisions {
            let ask_end = decision_end_ms(row, now_ms);
            let (screening, question) =
                owner_ask_windows(row.ask.asked_at_ms, row.ask.shown_at_ms, ask_end);
            if let Some(w) = screening {
                windows.push(w);
            }
            if let Some(w) = question {
                windows.push(w);
            }
        }

        let turn_tl = fold_turn_timeline(
            TurnBounds {
                submitted_ms,
                started_ms,
                settled_ms,
            },
            &windows,
        );
        session.record_turn(turn_tl);
    }

    let mut extra_between_turn_wait_ms = 0u64;
    for row in decisions {
        let ask_end = decision_end_ms(row, now_ms);
        let (_, question) = owner_ask_windows(row.ask.asked_at_ms, row.ask.shown_at_ms, ask_end);
        if let Some(w) = question {
            if w.end_ms > w.start_ms {
                consider_wait(w.end_ms - w.start_ms, &row.ask.question);
                extra_between_turn_wait_ms = extra_between_turn_wait_ms
                    .saturating_add(uncovered_duration(w.start_ms, w.end_ms, &turn_spans));
            }
        }
    }

    let waited_on_you_ms = session
        .waiting_on_user_permission_ms
        .saturating_add(session.waiting_on_user_question_ms)
        .saturating_add(extra_between_turn_wait_ms);
    let total_ms = session
        .total_ms()
        .saturating_add(extra_between_turn_wait_ms)
        .max(waited_on_you_ms);

    if total_ms == 0 && invocations.is_empty() {
        return None;
    }

    Some(ScorecardTimeSpent {
        total_ms,
        waited_on_you_ms,
        longest_wait: longest.filter(|w| w.ms > 0),
    })
}

fn collect_invocation_human_waits(
    record: &InvocationRecord,
    settled_ms: u64,
    windows: &mut Vec<TimelineWindow>,
    consider_wait: &mut impl FnMut(u64, &str),
) {
    let mut open_perms: HashMap<String, (u64, String)> = HashMap::new();
    let mut open_questions: HashMap<String, (u64, String)> = HashMap::new();

    for event in &record.events {
        let Some(at) = bounded(event.observed_at_ms()) else {
            continue;
        };
        match event.update() {
            ExecutionUpdate::PermissionRequested {
                id, observation, ..
            } => {
                let label = observation
                    .tool_name()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| observation.title().as_deref())
                    .unwrap_or("Permission")
                    .to_owned();
                open_perms.insert(id.as_str().to_owned(), (at, label));
            }
            ExecutionUpdate::PermissionAnswered { id, basis, .. } => {
                if let Some((req_ms, label)) = open_perms.remove(id.as_str()) {
                    if *basis == PermissionAnswerBasis::Person && at > req_ms {
                        windows.push(TimelineWindow::user_permission(req_ms, at));
                        consider_wait(at - req_ms, &label);
                    }
                }
            }
            ExecutionUpdate::PermissionCancelled(record) => {
                if let Some((req_ms, label)) = open_perms.remove(record.request().id().as_str()) {
                    if at > req_ms {
                        windows.push(TimelineWindow::user_permission(req_ms, at));
                        consider_wait(at - req_ms, &label);
                    }
                }
            }
            ExecutionUpdate::DeadlineAnswered { id, .. } => {
                if let Some((req_ms, label)) = open_perms.remove(id.as_str()) {
                    if at > req_ms {
                        windows.push(TimelineWindow::user_permission(req_ms, at));
                        consider_wait(at - req_ms, &label);
                    }
                }
            }
            ExecutionUpdate::QuestionAsked { id, question } => {
                let label = question
                    .questions()
                    .first()
                    .map(|q| q.prompt().to_owned())
                    .unwrap_or_else(|| question.message().to_owned());
                open_questions.insert(id.as_str().to_owned(), (at, label));
            }
            ExecutionUpdate::QuestionAnswered { id, .. }
            | ExecutionUpdate::QuestionClosed { id } => {
                if let Some((req_ms, label)) = open_questions.remove(id.as_str()) {
                    if at > req_ms {
                        windows.push(TimelineWindow::user_question(req_ms, at));
                        consider_wait(at - req_ms, &label);
                    }
                }
            }
            _ => {}
        }
    }

    for (_, (req_ms, label)) in open_perms {
        if settled_ms > req_ms {
            windows.push(TimelineWindow::user_permission(req_ms, settled_ms));
            consider_wait(settled_ms - req_ms, &label);
        }
    }
    for (_, (req_ms, label)) in open_questions {
        if settled_ms > req_ms {
            windows.push(TimelineWindow::user_question(req_ms, settled_ms));
            consider_wait(settled_ms - req_ms, &label);
        }
    }
}

fn decision_end_ms(row: &OwnerDecision, now_ms: u64) -> u64 {
    match &row.outcome {
        Some(OwnerDecisionOutcome::Decided { at_ms, .. })
        | Some(OwnerDecisionOutcome::Returned { at_ms, .. })
        | Some(OwnerDecisionOutcome::Replaced { at_ms, .. })
        | Some(OwnerDecisionOutcome::Withdrawn { at_ms }) => *at_ms,
        None => now_ms,
    }
}

fn uncovered_duration(start: u64, end: u64, covered: &[(u64, u64)]) -> u64 {
    if end <= start {
        return 0;
    }
    let mut intervals: Vec<(u64, u64)> = covered
        .iter()
        .copied()
        .filter_map(|(s, e)| {
            let cs = s.max(start);
            let ce = e.min(end);
            (ce > cs).then_some((cs, ce))
        })
        .collect();
    if intervals.is_empty() {
        return end - start;
    }
    intervals.sort_unstable_by_key(|&(s, _)| s);
    let mut covered_sum = 0u64;
    let (mut cur_s, mut cur_e) = intervals[0];
    for (s, e) in intervals.into_iter().skip(1) {
        if s <= cur_e {
            cur_e = cur_e.max(e);
        } else {
            covered_sum = covered_sum.saturating_add(cur_e - cur_s);
            cur_s = s;
            cur_e = e;
        }
    }
    covered_sum = covered_sum.saturating_add(cur_e - cur_s);
    (end - start).saturating_sub(covered_sum)
}
