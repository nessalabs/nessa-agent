use crate::application::{
    Environment, EnvironmentDeclaration, EnvironmentFuture, EnvironmentLease, GrantedTerms,
    LeaseHold, LeaseRelease, LeaseScope, OrgSandboxes, SandboxEnvironments, SandboxOpen,
    SandboxRun,
};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::agents::AgentError;
use nessa_sdk::application::agent_execution::providers::AgentProvider;
use nessa_sdk::domain::agent_execution::leases::{
    EnvironmentRef, LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal, LeaseTerms, LeaseWork,
    SandboxProfiles,
};
use std::sync::Arc;

pub struct OrgSandboxEnvironment {
    sandboxes: Arc<dyn OrgSandboxes>,
    conversation: String,
    initiator: Option<String>,
}

impl OrgSandboxEnvironment {
    pub fn new(
        sandboxes: Arc<dyn OrgSandboxes>,
        conversation: String,
        initiator: Option<String>,
    ) -> Self {
        Self {
            sandboxes,
            conversation,
            initiator,
        }
    }
}

pub struct OrgSandboxEnvironments {
    sandboxes: Arc<dyn OrgSandboxes>,
}

impl OrgSandboxEnvironments {
    pub fn new(sandboxes: Arc<dyn OrgSandboxes>) -> Self {
        Self { sandboxes }
    }
}

impl SandboxEnvironments for OrgSandboxEnvironments {
    fn environment(
        &self,
        conversation: &ConversationId,
        initiator: Option<&str>,
    ) -> Arc<dyn Environment> {
        Arc::new(OrgSandboxEnvironment::new(
            self.sandboxes.clone(),
            conversation.to_string(),
            initiator.map(str::to_owned),
        ))
    }
}

pub fn declaration() -> EnvironmentDeclaration {
    EnvironmentDeclaration {
        environment: EnvironmentRef::OrgSandbox,
        sandbox: SandboxProfiles::HARNESS_DEFAULT,
        lease_scope: LeaseScope::Turn,
    }
}

impl Environment for OrgSandboxEnvironment {
    fn declaration(&self) -> EnvironmentDeclaration {
        declaration()
    }

    fn open<'a>(
        &'a self,
        lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        binding: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        Box::pin(async move {
            let LeaseWork::Agent(work) = &grant.work;
            let run = self
                .sandboxes
                .open(SandboxOpen {
                    conversation: &self.conversation,
                    lease,
                    initiator: self.initiator.as_deref(),
                    agent: work.agent(),
                })
                .await?;
            let host = run.host();
            let provider = binding
                .on_host(host.clone())
                .map_err(|_| LeaseRefusal::AgentUnavailable)?;
            let workspace = host.workspace().to_string_lossy().into_owned();
            Ok(EnvironmentLease {
                provider,
                hold: Arc::new(SandboxHold { run }),
                granted: GrantedTerms {
                    sandbox: grant.sandbox,
                    timeout_ms: None,
                    lease_ms: None,
                },
                workspace: Some(workspace),
            })
        })
    }

    fn account<'a>(&'a self, lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        self.sandboxes.account(&self.conversation, lease)
    }
}

pub struct SandboxHold {
    run: Arc<dyn SandboxRun>,
}

impl LeaseHold for SandboxHold {
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        binding.on_host(self.run.host())
    }

    fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>> {
        Some(self.run.ends())
    }

    fn end(&self, cause: LeaseEndCause) -> EnvironmentFuture<'_, LeaseRelease> {
        self.run.end(cause)
    }

    fn accounted(&self) -> Option<EnvironmentFuture<'static, ()>> {
        Some(self.run.accounted())
    }

    fn turn_starting(&self, execution: &str) {
        self.run.turn_starting(execution);
    }
}
