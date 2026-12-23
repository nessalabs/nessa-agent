use super::{discovery::ModelDiscovery, Capture, HostAdapter, HostLaunch};
use crate::agents::{application::AgentCredentialSource, infrastructure::current_credentials};
use crate::composition::agent::{discovery_config, AgentsConfig};
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_sdk::infrastructure::acp::vendors::discovery::LocalDiscovery;
use nessa_types::agents::{launch::OpeningGate, AgentId};
use std::{path::Path, sync::Arc};

pub(in crate::composition) struct InstalledModels {
    pub config: AgentsConfig,
    pub credentials: Arc<dyn AgentCredentialSource>,
    pub host: HostLaunch,
    pub gate: Arc<dyn OpeningGate>,
}

#[async_trait::async_trait]
impl ModelDiscovery for InstalledModels {
    async fn choices(&self, agent: AgentId, cli: &Path, capture: &Capture) -> Option<ModelChoices> {
        let adapter = HostAdapter::new(
            agent,
            self.config.runtime(agent)?,
            cli.to_owned(),
            &self.host,
            capture,
        )
        .ok()?;
        let cli = self
            .host
            .use_of(agent, cli.to_owned(), cli.to_owned(), capture, None);
        let mut config = discovery_config(agent, capture, &self.config, adapter);
        config.credential_environment = current_credentials(
            agent,
            config.credential_environment,
            self.credentials.clone(),
        )
        .await?;
        LocalDiscovery {
            agent,
            config,
            cli: &cli,
            gate: self.gate.as_ref(),
        }
        .probe()
        .await
    }
}
