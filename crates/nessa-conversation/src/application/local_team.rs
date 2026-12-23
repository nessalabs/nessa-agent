use super::{SandboxFuture, SandboxRun};
use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use std::sync::Arc;

pub trait LocalTeamRuns: Send + Sync {
    fn open<'a>(
        &'a self,
        conversation: &'a str,
        agent: &'a str,
    ) -> SandboxFuture<'a, Result<Option<Arc<dyn SandboxRun>>, LeaseRefusal>>;
}
