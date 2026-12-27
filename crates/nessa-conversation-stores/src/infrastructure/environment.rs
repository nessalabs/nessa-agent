use crate::application::{
    Environment, EnvironmentDeclaration, EnvironmentFuture, EnvironmentLease, GrantedTerms,
    LeaseHold, LeaseRelease, LeaseScope,
};
use nessa_agent_domain::agent_execution::leases::{
    EnvironmentRef, LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal, LeaseTerms, SandboxProfiles,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::AgentProvider;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct InProcessEnvironment;

impl Environment for InProcessEnvironment {
    fn declaration(&self) -> EnvironmentDeclaration {
        EnvironmentDeclaration {
            environment: EnvironmentRef::Here,
            sandbox: SandboxProfiles::HARNESS_DEFAULT,
            lease_scope: LeaseScope::Conversation,
        }
    }

    fn open<'a>(
        &'a self,
        _lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        binding: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        Box::pin(async move {
            Ok(EnvironmentLease {
                provider: binding,
                hold: Arc::new(InProcessHold),
                granted: GrantedTerms {
                    sandbox: grant.sandbox,
                    timeout_ms: None,
                    lease_ms: None,
                },
                workspace: None,
            })
        })
    }

    fn account<'a>(&'a self, _lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        Box::pin(async { Some(LeaseCleanup::NotHeld) })
    }
}

struct InProcessHold;

impl LeaseHold for InProcessHold {
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(binding)
    }

    fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>> {
        None
    }

    fn end(&self, _cause: LeaseEndCause) -> EnvironmentFuture<'_, LeaseRelease> {
        Box::pin(async { LeaseRelease::ByAgentClose })
    }
}

pub fn in_process() -> Arc<dyn Environment> {
    Arc::new(InProcessEnvironment)
}
