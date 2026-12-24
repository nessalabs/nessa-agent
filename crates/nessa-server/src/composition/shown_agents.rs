use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::shapes::{AgentsListDetailsResult, AgentsListResult};
use nessa_gateway::product::shown_agents::{
    AgentChanges, AgentReading, NoReadings, NotListed, ShownAgents,
};
use nessa_gateway_follows::Woken;
use nessa_gateway_machines::agent_programs::{self, describe, ListingChanges};
use nessa_gateway_machines::agents::application::{AgentReadinessCache, ReadingFailure};
use nessa_types::agents::AgentId;

#[derive(Clone)]
pub(super) struct GatewayAgents {
    pub(super) shown: agent_programs::ShownAgents,
    pub(super) readiness: Arc<AgentReadinessCache>,
}

impl GatewayAgents {
    pub(super) fn served(&self) -> Arc<dyn ShownAgents> {
        Arc::new(self.clone())
    }
}

#[async_trait]
impl ShownAgents for GatewayAgents {
    fn knows(&self, agent: AgentId) -> bool {
        let snapshot = self.shown.gateway_catalog.current();
        snapshot.agents().get(agent).is_some()
    }

    fn listed(&self) -> Result<AgentsListResult, NotListed> {
        self.shown.now().map_err(|refused| match refused {
            agent_programs::NotListed::NoneConfigured => NotListed::NoneConfigured,
            agent_programs::NotListed::NotNow => NotListed::NotNow,
        })
    }

    fn described(&self) -> AgentsListDetailsResult {
        describe(&self.shown.gateway_catalog)
    }

    async fn readings(&self) -> Result<Vec<AgentReading>, NoReadings> {
        match self.shown.readings(&self.readiness).await {
            Ok(readings) => Ok(readings
                .into_iter()
                .map(|(agent, readiness)| AgentReading { agent, readiness })
                .collect()),
            Err(ReadingFailure::Undetermined) => Err(NoReadings::Undetermined),
            Err(ReadingFailure::Lost) => Err(NoReadings::Lost),
        }
    }

    fn changes(&self) -> Box<dyn AgentChanges> {
        Box::new(Listing(self.shown.changes()))
    }
}

struct Listing(ListingChanges);

#[async_trait]
impl AgentChanges for Listing {
    async fn changed(&mut self) -> Woken {
        match self.0.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/composition/shown_agents.rs"]
mod tests;
