use crate::agents::application::ports::{AgentProbe, ProbeFailure};
use crate::agents::domain::{HostAnswer, Readiness};
use nessa_types::agents::{AgentId, AgentRegistry};

pub struct ReadAgentReadiness<'a> {
    pub probe: &'a dyn AgentProbe,
}

impl ReadAgentReadiness<'_> {
    pub fn execute(&self, agent: AgentId) -> Readiness {
        Readiness::from_host(self.probe.evidence(agent).map(|evidence| {
            (
                answer(agent, "installed", evidence.installed),
                evidence
                    .authenticated
                    .map(|answer_| answer(agent, "authenticated", answer_)),
            )
        }))
    }

    pub fn all(&self, agents: &AgentRegistry) -> Vec<(AgentId, Readiness)> {
        agents
            .ids()
            .map(|agent| (agent, self.execute(agent)))
            .collect()
    }
}

fn answer(agent: AgentId, question: &str, result: Result<bool, ProbeFailure>) -> HostAnswer {
    match result {
        Ok(true) => HostAnswer::Yes,
        Ok(false) => HostAnswer::No,
        Err(ProbeFailure::Unusable) => HostAnswer::Unusable,
        Err(failure) => {
            tracing::debug!(
                ?agent,
                question,
                ?failure,
                "this machine could not answer about an agent"
            );
            HostAnswer::Undetermined
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/readiness.rs"]
mod tests;
