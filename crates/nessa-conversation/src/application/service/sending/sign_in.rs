use super::super::ConversationService;
use crate::application::sign_in_reports::TurnSignIn;
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::sessions::{InvocationRecord, SessionSnapshot};
use nessa_types::agents::AgentId;

pub(in crate::application::service) fn settled_sign_in(
    snapshot: &SessionSnapshot,
    execution: &str,
) -> Option<(Option<u64>, TurnSignIn)> {
    let invocation = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == execution)?;
    let outcome = sign_in_outcome(invocation)?;
    let settled_at_ms = invocation
        .scheduling
        .iter()
        .rev()
        .find_map(|edge| edge.at_ms);
    Some((settled_at_ms, outcome))
}

impl ConversationService {
    pub(in crate::application::service) fn report_sign_in(
        &self,
        agent: AgentId,
        settled: Option<(Option<u64>, TurnSignIn)>,
    ) {
        let Some(reports) = self.inner.sending.sign_in_reports.get() else {
            return;
        };
        let Some((settled_at_ms, outcome)) = settled else {
            return;
        };
        let settled_at_ms = settled_at_ms.unwrap_or_else(|| self.inner.clock.unix_milliseconds());
        reports.turn_settled(agent, settled_at_ms, outcome);
    }

    pub fn bind_sign_in_reports(
        &self,
        reports: std::sync::Arc<dyn crate::application::sign_in_reports::AgentSignInReports>,
    ) {
        assert!(
            self.inner.sending.sign_in_reports.set(reports).is_ok(),
            "sign_in_reports wired once"
        );
    }
}

fn sign_in_outcome(invocation: &InvocationRecord) -> Option<TurnSignIn> {
    match invocation.result.as_ref()? {
        Err(AgentError::AuthenticationRequired { .. }) => Some(TurnSignIn::Refused),
        Ok(ExecutionOutcome::Cancelled) | Err(_) => None,
        Ok(_) => Some(TurnSignIn::Worked),
    }
}
