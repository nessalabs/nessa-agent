use super::{usage::TurnUsage, worker::ExecutionReply};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    permissions::{RefusalOutcome, ReviewDeclineReason},
    sessions::ExecutionSessionId,
};
use nessa_agent_ports::{
    agent_execution::permissions::{ApprovalRuleReference, StopKind},
    clock::ClockInstant,
};

/// A prompt a refusal already stopped, still waiting for the provider's reply.
///
/// The execution reply stays here until that reply arrives or the shutdown grace
/// expires. A later provider result for `prompt_id` is evidence, not a second
/// outcome for that execution.
pub(super) struct StoppedPrompt {
    pub(super) prompt_id: i64,
    pub(super) execution_id: ExecutionId,
    pub(super) session_id: ExecutionSessionId,
    pub(super) reply: ExecutionReply,
    pub(super) kind: StopKind,
    pub(super) usage: TurnUsage,
}
pub(super) struct TurnCancel {
    pub(super) turn: ExecutionId,
    pub(super) ends_by: ClockInstant,
}
/// Why later prompts on this generation cannot run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopCleanup {
    /// No stop has required cleanup.
    None,
    /// A configured refusal closed the session.
    Policy,
    /// An end-turn stop's provider missed the reply grace.
    Deadline,
    /// The agent may hold a steered message outside any turn this runtime
    /// owns (MIDTURN-006). Nothing more is sent: the turn that runs ends,
    /// reported cleanup-required, and the next prompt goes to a fresh process.
    RestartOwed,
}
/// Whether nothing more may be sent to this agent, because a restart is owed
/// or a stop closed the session.
pub(super) fn takes_no_input(cleanup: StopCleanup) -> bool {
    cleanup != StopCleanup::None
}
pub(super) fn refusal_outcome(kind: StopKind) -> RefusalOutcome {
    match kind {
        StopKind::EndTurn => RefusalOutcome::EndTurn,
        StopKind::CloseSession => RefusalOutcome::CloseSession,
    }
}
/// A stopped prompt whose caller was already told the grace expired.
///
/// The provider may still answer. That reply is a late result, not a prompt
/// this worker is missing.
pub(super) struct ExpiredStop {
    pub(super) prompt_id: i64,
    pub(super) execution_id: ExecutionId,
    pub(super) session_id: ExecutionSessionId,
}
/// The gateway log for a configured stop: the rule, its revision, and the tool.
///
/// The grantor stays on the audit record. Tool arguments are not logged.
pub(super) fn log_policy_stop(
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
