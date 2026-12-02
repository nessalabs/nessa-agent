use super::{ConversationId, ConversationService};
use crate::application::sign_in_reports::TurnSignIn;
use nessa_sdk::application::agent_execution::agents::AgentError;
use nessa_sdk::application::agent_execution::sessions::InvocationRecord;
use nessa_sdk::domain::agent_execution::executions::ExecutionOutcome;

impl ConversationService {
    pub(super) async fn report_sign_in(&self, id: &ConversationId) {
        let Some(reports) = self.inner.sign_in_reports.get().cloned() else {
            return;
        };
        let Ok(Some(record)) = super::load_conversation(self.inner.metadata.as_ref(), id).await
        else {
            return;
        };
        let Some(agent) = record.agent() else {
            return;
        };
        let session = super::conversation_session(id);
        let Ok(Some(committed)) = self.inner.storage.read_committed(session).await else {
            return;
        };
        let Some(snapshot) = committed.snapshot() else {
            return;
        };
        let Some((invocation, outcome)) =
            snapshot.invocations.iter().rev().find_map(|invocation| {
                sign_in_outcome(invocation).map(|outcome| (invocation, outcome))
            })
        else {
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
        let _ = self.inner.sign_in_reports.set(reports);
    }
}

fn sign_in_outcome(invocation: &InvocationRecord) -> Option<TurnSignIn> {
    match invocation.result.as_ref()? {
        Err(AgentError::AuthenticationRequired { .. }) => Some(TurnSignIn::Refused),
        Ok(ExecutionOutcome::Cancelled) | Err(_) => None,
        Ok(_) => Some(TurnSignIn::Worked),
    }
}
