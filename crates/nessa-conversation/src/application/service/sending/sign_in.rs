use super::super::ConversationService;
use crate::application::sign_in_reports::TurnSignIn;
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::sessions::{InvocationRecord, SessionSnapshot};
use nessa_types::agents::AgentId;

impl ConversationService {
    /// Report what the settled `execution`, run by `agent`, said about sign-in.
    pub(in crate::application::service) fn report_sign_in(
        &self,
        agent: AgentId,
        snapshot: Option<&SessionSnapshot>,
        execution: &str,
    ) {
        let Some(reports) = self.inner.sending.sign_in_reports.get() else {
            return;
        };
        let Some(invocation) = snapshot.and_then(|snapshot| {
            snapshot
                .invocations
                .iter()
                .find(|record| record.request.execution_id.as_str() == execution)
        }) else {
            return;
        };
        let Some(outcome) = sign_in_outcome(invocation) else {
            return;
        };
        let settled_at_ms = invocation
            .scheduling
            .iter()
            .rev()
            .find_map(|edge| edge.at_ms)
            .unwrap_or_else(|| self.inner.clock.unix_milliseconds());
        reports.turn_settled(agent, settled_at_ms, outcome);
    }

    /// Bind where settled turns' sign-in outcomes go. A second bind is ignored.
    pub fn bind_sign_in_reports(
        &self,
        reports: std::sync::Arc<dyn crate::application::sign_in_reports::AgentSignInReports>,
    ) {
        let _ = self.inner.sending.sign_in_reports.set(reports);
    }
}

fn sign_in_outcome(invocation: &InvocationRecord) -> Option<TurnSignIn> {
    match invocation.result.as_ref()? {
        Err(AgentError::AuthenticationRequired { .. }) => Some(TurnSignIn::Refused),
        Ok(ExecutionOutcome::Cancelled) | Err(_) => None,
        Ok(_) => Some(TurnSignIn::Worked),
    }
}
