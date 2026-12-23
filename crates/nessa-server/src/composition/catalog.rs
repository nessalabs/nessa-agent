use crate::core::RunError;
use nessa_agent_launch::protocol::TurnPrices;
use nessa_agent_launch::spec::EgressProvider;
use nessa_catalog::application::{CatalogPorts, CatalogService, NoLayer, OverrideFile};
use nessa_catalog::infrastructure::StampRefused;
use nessa_catalog::infrastructure::{
    CompiledBaseline, DurableCatalogAudit, FileAcceptedOverride, FileEnablements, FileOverride,
};
use nessa_gateway::conversation::application::{StampRefusal, TurnPriceStamp};
use nessa_session_view::domain::ConversationModelId;
use nessa_telemetry::Run;
use std::path::Path;
use std::sync::Arc;

pub(super) fn namespace(auth_directory: &Path) -> Result<&Path, RunError> {
    auth_directory
        .parent()
        .ok_or_else(|| RunError::Agent("invalid data directory".into()))
}

pub(super) fn start(auth_directory: &Path) -> Result<Arc<CatalogService>, RunError> {
    let namespace = namespace(auth_directory)?;
    nessa_local_storage::create_private_directory_tree_beneath(namespace, Path::new("catalog"))
        .map_err(|error| RunError::Agent(format!("catalog directory: {error}")))?;
    let inputs = CompiledBaseline::load().map_err(|error| RunError::Agent(error.to_string()))?;
    let ports = CatalogPorts {
        inputs: Arc::new(inputs),
        file: Arc::new(FileOverride::in_namespace(namespace)),
        accepted: Arc::new(FileAcceptedOverride::in_namespace(namespace)),
        audit: Arc::new(DurableCatalogAudit::in_namespace(namespace)),
        layer: nessa_eval_control::catalog_agents().map_or_else(
            || Arc::new(NoLayer) as Arc<dyn OverrideFile>,
            |path| Arc::new(FileOverride::at(path)),
        ),
        enablements: Arc::new(FileEnablements::in_namespace(namespace)),
    };
    let service = Run::of_work("catalog_start")
        .within(|| CatalogService::start(ports))
        .map_err(|error| RunError::Agent(error.to_string()))?;
    if let Some(problem) = nessa_catalog::application::CatalogReader::current(service.catalog())
        .override_state()
        .problem()
    {
        tracing::warn!(%problem, "the catalog override is not applied");
    }
    Ok(Arc::new(service))
}

pub(super) struct CatalogTurnPrices(Arc<nessa_catalog::infrastructure::TurnPriceStamps>);

impl CatalogTurnPrices {
    pub(super) fn new(namespace: &Path, service: &CatalogService) -> Self {
        Self(Arc::new(
            nessa_catalog::infrastructure::TurnPriceStamps::new(
                Arc::new(service.catalog().clone()),
                nessa_catalog::infrastructure::PriceFiles::in_namespace(namespace),
            ),
        ))
    }
}

#[async_trait::async_trait]
impl TurnPriceStamp for CatalogTurnPrices {
    async fn stamp(
        &self,
        provider: EgressProvider,
        model: &ConversationModelId,
    ) -> Result<TurnPrices, StampRefusal> {
        let stamps = Arc::clone(&self.0);
        let model_name = model.as_str().to_owned();
        let model = model_name.clone();
        match nessa_telemetry::blocking(move || stamps.stamp(provider, &model)).await {
            Ok(Ok(prices)) => Ok(prices),
            Ok(Err(StampRefused::ModelUnpriced)) => {
                tracing::warn!(?provider, model = %model_name, "a team turn's model has no price in the catalog; the turn is refused");
                Err(StampRefusal::ModelUnpriced)
            }
            Ok(Err(StampRefused::Unwritten(problem))) => {
                tracing::warn!(%problem, "the catalog's price table could not be written for a turn");
                Err(StampRefusal::Unwritten)
            }
            Err(error) => {
                tracing::warn!(%error, "writing a turn's price table stopped");
                Err(StampRefusal::Unwritten)
            }
        }
    }
}

pub(super) struct CatalogEnabler(pub(super) Arc<CatalogService>);

impl nessa_gateway_machines::agents::application::AgentEnabler for CatalogEnabler {
    fn state(
        &self,
        agent: nessa_types::agents::AgentId,
    ) -> Option<nessa_gateway_machines::agents::application::EnablementState> {
        self.0.enablement(agent).map(|view| {
            nessa_gateway_machines::agents::application::EnablementState {
                launch_digest: view.launch_digest,
                enabled_digest: view.enabled_digest,
            }
        })
    }

    fn set_enabled(
        &self,
        command: &nessa_gateway_machines::agents::application::EnablementCommand,
    ) -> Result<
        nessa_gateway_machines::agents::application::EnablementOutcome,
        nessa_gateway_machines::agents::application::EnablerRefusal,
    > {
        use nessa_catalog::application::{EnablementRefusal as Refused, EnablementRequest};
        use nessa_gateway_machines::agents::application::EnablerRefusal;
        let agent = command.agent;
        let request = match (command.enabled, &command.launch_digest) {
            (true, Some(launch_digest)) => EnablementRequest::Enable {
                launch_digest: launch_digest.clone(),
            },
            (true, None) => return Err(EnablerRefusal::Invalid),
            (false, _) => EnablementRequest::Disable,
        };
        match self.0.set_enabled(agent, &request, &command.correlation()) {
            Ok(change) => Ok(
                nessa_gateway_machines::agents::application::EnablementOutcome {
                    agent: change.agent,
                    enabled: change.enabled,
                    launch_digest: change.launch_digest,
                    previous_digest: change.previous.map(|previous| previous.launch_digest),
                    snapshot: change.snapshot.get(),
                    gateway_epoch: command.gateway_epoch.clone(),
                },
            ),
            Err(Refused::NotCatalogAgent) => Err(EnablerRefusal::NotCatalogAgent),
            Err(Refused::LaunchChanged { .. }) => Err(EnablerRefusal::LaunchChanged),
            Err(Refused::Invalid(problem)) => {
                tracing::warn!(%problem, agent = agent.name(), "the catalog could not be built with this enablement");
                Err(EnablerRefusal::Invalid)
            }
            Err(Refused::Storage(problem)) => {
                tracing::warn!(%problem, agent = agent.name(), "an agent's enablement could not be stored");
                Err(EnablerRefusal::Storage)
            }
            Err(Refused::Unaudited(problem)) => {
                tracing::warn!(%problem, agent = agent.name(), "an agent's enablement could not be audited");
                Err(EnablerRefusal::Unaudited)
            }
            Err(Refused::Stale(problem)) => {
                tracing::warn!(%problem, agent = agent.name(), "an agent's enablement found the catalog moved");
                Err(EnablerRefusal::Stale)
            }
        }
    }
}
