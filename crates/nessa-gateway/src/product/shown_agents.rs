use async_trait::async_trait;
use nessa_contract_machines::shapes::{AgentsListDetailsResult, AgentsListResult};
use nessa_gateway_follows::Woken;
use nessa_types::agents::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotListed {
    NoneConfigured,
    NotNow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoReadings {
    Undetermined,
    Lost,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentReading {
    pub agent: AgentId,
    pub readiness: &'static str,
}

#[async_trait]
pub trait ShownAgents: Send + Sync {
    fn knows(&self, agent: AgentId) -> bool;
    fn listed(&self) -> Result<AgentsListResult, NotListed>;
    fn described(&self) -> AgentsListDetailsResult;
    async fn readings(&self) -> Result<Vec<AgentReading>, NoReadings>;
    fn changes(&self) -> Box<dyn AgentChanges>;
}

#[async_trait]
pub trait AgentChanges: Send {
    async fn changed(&mut self) -> Woken;
}

#[cfg(any(test, feature = "test-support"))]
pub mod stand_in {
    use super::*;
    use nessa_types::agents::AgentRegistry;

    #[derive(Default)]
    pub struct ListedAgents(Option<AgentsListResult>);

    impl ListedAgents {
        pub fn of(listed: AgentsListResult) -> Self {
            Self(Some(listed))
        }
    }

    #[async_trait]
    impl ShownAgents for ListedAgents {
        fn knows(&self, agent: AgentId) -> bool {
            AgentRegistry::compiled().get(agent).is_some()
        }

        fn listed(&self) -> Result<AgentsListResult, NotListed> {
            let listed = self.0.as_ref().ok_or(NotListed::NoneConfigured)?;
            let copied = serde_json::to_value(listed).and_then(serde_json::from_value);
            Ok(copied.expect("a generated shape reads back"))
        }

        fn described(&self) -> AgentsListDetailsResult {
            AgentsListDetailsResult {
                items: Vec::new(),
                snapshot_id: 1,
                gateway_epoch: "0123456789abcdef0123456789abcdef".into(),
            }
        }

        async fn readings(&self) -> Result<Vec<AgentReading>, NoReadings> {
            Err(NoReadings::Undetermined)
        }

        fn changes(&self) -> Box<dyn AgentChanges> {
            Box::new(Unchanging)
        }
    }

    struct Unchanging;

    #[async_trait]
    impl AgentChanges for Unchanging {
        async fn changed(&mut self) -> Woken {
            std::future::pending().await
        }
    }
}
