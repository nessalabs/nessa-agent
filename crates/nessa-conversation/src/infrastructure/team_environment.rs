use crate::application::{
    Environment, EnvironmentDeclaration, EnvironmentFuture, EnvironmentLease, GrantedTerms,
    LeaseHold, LeaseRelease, LocalTeamRuns, SandboxEnvironments, SandboxRun,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::agents::AgentError;
use nessa_sdk::application::agent_execution::providers::AgentProvider;
use nessa_sdk::domain::agent_execution::leases::{
    LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal, LeaseTerms, LeaseWork,
};
use std::sync::Arc;

use super::environment::InProcessEnvironment;

pub struct LocalTeamEnvironments {
    runs: Arc<dyn LocalTeamRuns>,
}

impl LocalTeamEnvironments {
    pub fn new(runs: Arc<dyn LocalTeamRuns>) -> Self {
        Self { runs }
    }
}

impl SandboxEnvironments for LocalTeamEnvironments {
    fn environment(
        &self,
        conversation: &ConversationId,
        _initiator: Option<&str>,
    ) -> Arc<dyn Environment> {
        Arc::new(LocalTeamEnvironment {
            runs: self.runs.clone(),
            conversation: conversation.to_string(),
        })
    }
}

pub struct LocalTeamEnvironment {
    runs: Arc<dyn LocalTeamRuns>,
    conversation: String,
}

impl Environment for LocalTeamEnvironment {
    fn declaration(&self) -> EnvironmentDeclaration {
        InProcessEnvironment.declaration()
    }

    fn open<'a>(
        &'a self,
        lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        binding: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        Box::pin(async move {
            let LeaseWork::Agent(work) = &grant.work;
            let Some(run) = self.runs.open(&self.conversation, work.agent()).await? else {
                return InProcessEnvironment.open(lease, grant, binding).await;
            };
            let provider = binding
                .on_host(run.host())
                .map_err(|_| LeaseRefusal::AgentUnavailable)?;
            Ok(EnvironmentLease {
                provider,
                hold: Arc::new(LocalTeamHold { run }),
                granted: GrantedTerms {
                    sandbox: grant.sandbox,
                    timeout_ms: None,
                    lease_ms: None,
                },
                workspace: None,
            })
        })
    }

    fn account<'a>(&'a self, lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        InProcessEnvironment.account(lease)
    }
}

struct LocalTeamHold {
    run: Arc<dyn SandboxRun>,
}

impl LeaseHold for LocalTeamHold {
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        binding.on_host(self.run.host())
    }

    fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>> {
        None
    }

    fn end(&self, cause: LeaseEndCause) -> EnvironmentFuture<'_, LeaseRelease> {
        self.run.end(cause)
    }

    fn turn_starting(&self, execution: &str) {
        self.run.turn_starting(execution);
    }
}
