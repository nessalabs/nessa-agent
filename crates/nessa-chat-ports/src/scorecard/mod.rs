mod access_facts;
mod capture_builders;
mod rules_steers;
mod timeline;
mod tool_extract;
mod tools;
mod types;

pub use access_facts::{
    build_session_scorecard_access_facts, map_scorecard_owner_parts, map_scorecard_send_place,
    ScorecardCallerFacts, ScorecardSessionTargetFacts,
};

pub use capture_builders::{
    assemble_scorecard_overview, build_ask_assumption_rule_uses, build_corrected_rule_uses,
    build_disk_revert_steer, build_helper_cited_rule_uses, build_mid_turn_steer,
    build_mid_turn_steer_from_context, build_plan_follow_up_steer, build_question_override_steer,
    build_review_refusal_steer, build_settled_ask_steer_and_correction, build_settled_turn_effects,
    build_stopped_steer, build_stopped_steer_from_context, build_worktree_undo_steer, clip_chars,
    extract_settled_turn_from_snapshot, non_empty_trimmed, steer_origin_from_decision_actor,
    ScorecardOverviewInputs,
};
pub use rules_steers::{
    build_steer_ask_query, build_steer_send_prompt, derive_steer_conversation_id,
    derive_steer_execution_id, edited_relative_paths, fallback_changes, project_scorecard_rules,
    project_steer_page, resolve_standing_and_tests, select_accessible_steers,
    snapshot_needs_confirmed_rules, summarize_rule_uses,
};
pub use timeline::{compute_session_time_spent, parse_usd_to_micros, sum_snapshot_usd_cost_micros};
pub use tool_extract::{extract_session_tool_facts, ExtractedCall, SessionToolFacts};
pub use tools::{
    group_key_of, groups_in, groups_of, part_after, part_from, runs_for_group, sections_for_calls,
    sections_shown,
};
pub use types::*;

use nessa_agent_domain::agent_execution::{
    executions::{ExecutionOutcome, InvocationStage, MessageKind},
    tools::ToolContentView,
};
use nessa_agent_ports::agent_execution::{
    executions::ExecutionUpdate,
    sessions::{InvocationRecord, SessionSnapshot},
};

pub fn snapshot_last_cancelled(snapshot: Option<&SessionSnapshot>) -> bool {
    snapshot
        .and_then(|s| s.invocations.last())
        .is_some_and(|inv| {
            inv.scheduling
                .last()
                .is_some_and(|e| e.stage == InvocationStage::Cancelled)
                || matches!(inv.result, Some(Ok(ExecutionOutcome::Cancelled)))
                || inv.local_cancellation.is_some()
        })
}

pub fn latest_active_turn_context(
    snapshot: &SessionSnapshot,
    exclude_execution: Option<&str>,
) -> Option<(String, u64, String, Option<String>)> {
    let (idx, record) = snapshot
        .invocations
        .iter()
        .enumerate()
        .rev()
        .find(|(_, r)| Some(r.request.execution_id.as_str()) != exclude_execution)?;
    let (turn_number, before, target) = record_before_and_target(idx, record);
    Some((
        record.request.execution_id.as_str().to_owned(),
        u64::from(turn_number),
        before,
        target,
    ))
}

pub fn turn_context_for_id(
    snapshot: &SessionSnapshot,
    turn_id: &str,
) -> Option<(u64, String, Option<String>)> {
    let (idx, record) = snapshot
        .invocations
        .iter()
        .enumerate()
        .find(|(_, r)| r.request.execution_id.as_str() == turn_id)?;
    let (turn_number, before, target) = record_before_and_target(idx, record);
    Some((u64::from(turn_number), before, target))
}

pub fn record_before_and_target(
    idx: usize,
    record: &InvocationRecord,
) -> (u32, String, Option<String>) {
    let turn_number = u32::try_from(idx + 1).unwrap_or(u32::MAX);
    let mut latest_target = None;
    let mut latest_before = None;
    for event in &record.events {
        match event.update() {
            ExecutionUpdate::Tool(update) => {
                if let Some(content) = update.content().as_ref() {
                    for item in content {
                        if let ToolContentView::Diff { path, .. } = item.view() {
                            latest_target = Some(path.as_str().to_owned());
                            latest_before = Some(format!("Edited {}", path.as_str()));
                        }
                    }
                }
                if let Some(locs) = update.locations().as_ref() {
                    if let Some(first) = locs.first() {
                        latest_target = Some(first.path().as_str().to_owned());
                    }
                }
                if let Some(title) = update.title().as_ref().filter(|t| !t.trim().is_empty()) {
                    latest_before = Some(clip_chars(title, 240));
                } else if let Some(name) = update.tool_name() {
                    latest_before = Some(format!("Called {name}"));
                }
            }
            ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                if let Some(line) = chunk.as_str().lines().find(|l| !l.trim().is_empty()) {
                    latest_before = Some(clip_chars(line, 240));
                }
            }
            _ => {}
        }
    }
    let before = latest_before.unwrap_or_else(|| {
        let prompt = record.request.user_message.text_str();
        if prompt.trim().is_empty() {
            format!("Working on turn {turn_number}")
        } else {
            clip_chars(prompt, 240)
        }
    });
    (turn_number, before, latest_target)
}

pub fn raw_final_assistant_text(record: &InvocationRecord) -> String {
    let mut text = String::new();
    let mut after_tool = false;
    for event in &record.events {
        match event.update() {
            ExecutionUpdate::Message(chunk) if chunk.kind() == MessageKind::Text => {
                if after_tool {
                    text.clear();
                    after_tool = false;
                }
                text.push_str(chunk.as_str());
            }
            ExecutionUpdate::Tool(_) => after_tool = true,
            _ => {}
        }
    }
    text
}
