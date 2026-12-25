use nessa_types::agents::AgentId;

use super::ShownAgents;
use crate::agents::application::{AgentReadinessCache, ReadingFailure};
use crate::agents::domain::Readiness;

impl ShownAgents {
    pub async fn readings(
        &self,
        readiness: &AgentReadinessCache,
    ) -> Result<Vec<(AgentId, &'static str)>, ReadingFailure> {
        let kept = readiness.kept().await?;
        let snapshot = self.gateway_catalog.current();
        let listed = snapshot.agents();
        Ok(kept
            .into_iter()
            .filter(|(agent, _)| listed.get(*agent).is_some())
            .map(|(agent, readiness)| (agent, name(readiness)))
            .collect())
    }

    /// Which of `readings`' agents are listed and ready to start.
    pub fn ready(&self, readings: Vec<(AgentId, Readiness)>) -> Vec<AgentId> {
        let snapshot = self.gateway_catalog.current();
        readings
            .into_iter()
            .filter(|(agent, readiness)| {
                *readiness == Readiness::Ready && snapshot.agents().get(*agent).is_some()
            })
            .map(|(agent, _)| agent)
            .collect()
    }
}

fn name(readiness: Readiness) -> &'static str {
    match readiness {
        Readiness::Ready => "ready",
        Readiness::NeedsAuthentication | Readiness::AuthenticationUnknown => "needs-authentication",
        Readiness::NotInstalled => "not-installed",
        Readiness::Unverified => "unverified",
        Readiness::NotConfigured => "not-configured",
    }
}

#[cfg(test)]
#[path = "../../tests/agent_programs/readings.rs"]
mod tests;
