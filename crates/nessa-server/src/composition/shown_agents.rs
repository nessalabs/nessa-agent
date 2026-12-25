use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::shapes::AgentOption;
use nessa_contract_machines::shapes::{AgentsListDetailsResult, AgentsListResult};
use nessa_conversation::application::{ConversationError, ConversationFuture, StartableAgents};
use nessa_conversation::domain::{StartableAgent, StartableModel};
use nessa_gateway::product::shown_agents::{
    AgentChanges, AgentReading, NoReadings, NotListed, ShownAgents,
};
use nessa_gateway_follows::Woken;
use nessa_gateway_machines::agent_programs::{self, describe, ListingChanges};
use nessa_gateway_machines::agents::application::{AgentReadinessCache, ReadingFailure};
use nessa_gateway_machines::agents::domain::Readiness;
use nessa_product_values::shapes::ApprovalMode;
use nessa_sdk::EffortLevel;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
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

impl GatewayAgents {
    fn startable_of(
        &self,
        readings: Vec<(AgentId, Readiness)>,
    ) -> Result<Option<Vec<StartableAgent>>, ConversationError> {
        let ready = self.shown.ready(readings);
        let Ok(listed) = self.shown.now() else {
            return Ok(None);
        };
        listed
            .items
            .iter()
            .filter_map(|option| {
                let agent = AgentId::parse(&option.agent)?;
                ready
                    .contains(&agent)
                    .then(|| startable_agent(agent, option))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }
}

impl StartableAgents for GatewayAgents {
    fn startable(&self) -> ConversationFuture<'_, Option<Vec<StartableAgent>>> {
        Box::pin(async move {
            match self.readiness.kept().await {
                Ok(readings) => self.startable_of(readings),
                Err(ReadingFailure::Undetermined | ReadingFailure::Lost) => Ok(None),
            }
        })
    }

    fn known(&self) -> Option<Vec<StartableAgent>> {
        self.startable_of(self.readiness.last()?).ok().flatten()
    }
}

fn startable_agent(
    agent: AgentId,
    option: &AgentOption,
) -> Result<StartableAgent, ConversationError> {
    let unreadable = |_| ConversationError::Unavailable;
    Ok(StartableAgent {
        agent,
        default_model: ConversationModelId::new(&option.default_model).map_err(unreadable)?,
        models: option
            .models
            .iter()
            .map(|model| {
                Ok(StartableModel {
                    model: ConversationModelId::new(&model.model_id).map_err(unreadable)?,
                    name: model.display_name.clone(),
                    modes: model
                        .approval_modes
                        .iter()
                        .map(|choice| match choice.id {
                            ApprovalMode::Ask => ConversationApprovalMode::Ask,
                            ApprovalMode::Auto => ConversationApprovalMode::Auto,
                            ApprovalMode::Full => ConversationApprovalMode::Full,
                        })
                        .collect(),
                    efforts: model
                        .effort_levels
                        .iter()
                        .filter_map(|level| EffortLevel::new(level.clone()).ok())
                        .filter(EffortLevel::starts)
                        .collect(),
                })
            })
            .collect::<Result<_, ConversationError>>()?,
    })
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
