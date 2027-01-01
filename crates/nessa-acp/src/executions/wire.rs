use super::super::fields::string;
use super::event_queue::EventSender;
use crate::json_rpc::{protocol, Envelope, Reader};
use crate::process::ProcessOutput;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionOutcome, permissions::ReviewDeclineReason,
};
use nessa_agent_ports::{
    agent_execution::{
        agents::AgentError,
        executions::PlanProgress,
        permissions::{ApprovalRuleReference, StopKind},
    },
    clock::{Clock, ClockInstant, ClockSleep},
};
use serde_json::Value;
use std::time::Duration;
use tokio::sync::mpsc;

pub(crate) fn outcome(value: &Value) -> Result<ExecutionOutcome, AgentError> {
    match string(value, "stopReason")? {
        "end_turn" => Ok(ExecutionOutcome::Completed),
        "max_tokens" => Ok(ExecutionOutcome::OutputLimit),
        "max_turn_requests" => Ok(ExecutionOutcome::RequestLimit),
        "refusal" => Ok(ExecutionOutcome::Refused),
        "cancelled" => Ok(ExecutionOutcome::Cancelled),
        _ => Err(protocol("unknown prompt stop reason")),
    }
}

pub(crate) fn plan_progress(update: &Value) -> Option<PlanProgress> {
    let entries = update.get("entries")?.as_array()?;
    let total = u16::try_from(entries.len()).ok()?;
    let mut completed = 0u16;
    let mut in_progress = 0u16;
    for entry in entries {
        match entry.get("status")?.as_str()? {
            "completed" => completed += 1,
            "in_progress" => in_progress += 1,
            "pending" => {}
            _ => return None,
        }
    }
    PlanProgress::new(completed, in_progress, total)
}

const CONSUMER_PATIENCE: Duration = Duration::from_secs(1);

pub(crate) async fn next_with_room(
    events: &EventSender,
    reader: &mut Reader<ProcessOutput>,
    frame_bytes: usize,
    clock: &dyn Clock,
) -> Result<Envelope, AgentError> {
    events.room(frame_bytes, || consumer_stall(clock)).await;
    reader.next().await
}

pub(crate) fn consumer_stall(clock: &dyn Clock) -> ClockSleep {
    clock.sleep_until(clock.now() + CONSUMER_PATIENCE)
}

pub(crate) fn wait_for_deadline(clock: &dyn Clock, deadline: Option<ClockInstant>) -> ClockSleep {
    match deadline {
        Some(deadline) => clock.sleep_until(deadline),
        None => Box::pin(std::future::pending()),
    }
}

pub(crate) fn log_policy_stop(
    session_id: &str,
    execution_id: &str,
    tool: &str,
    rule: &ApprovalRuleReference,
    kind: StopKind,
    reason: ReviewDeclineReason,
) {
    tracing::warn!(
        session_id,
        execution_id,
        tool,
        rule_id = %rule.rule_id(),
        revision = %rule.revision(),
        ?reason,
        ?kind,
        "tool review declined and the execution stopped"
    );
}

pub(crate) fn admitted_before_deadline<T>(
    queue: &mut mpsc::Receiver<T>,
    admitted: usize,
) -> Vec<T> {
    let mut ready = Vec::with_capacity(admitted);
    while ready.len() < admitted {
        match queue.try_recv() {
            Ok(command) => ready.push(command),
            Err(_) => break,
        }
    }
    ready
}
