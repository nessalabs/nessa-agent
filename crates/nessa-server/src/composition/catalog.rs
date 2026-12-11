use crate::core::RunError;
use nessa_agent_launch::protocol::TurnPrices;
use nessa_agent_launch::spec::EgressProvider;
use nessa_catalog::application::{CatalogPorts, CatalogService, NoLayer, OverrideFile};
use nessa_catalog::infrastructure::StampRefused;
use nessa_catalog::infrastructure::{
    CompiledBaseline, DurableCatalogAudit, FileAcceptedOverride, FileEnablements, FileOverride,
};
use nessa_gateway::conversation::application::{StampRefusal, TurnPriceStamp};
use nessa_protocol::conversation::domain::ConversationModelId;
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
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(inputs),
        file: Arc::new(FileOverride::in_namespace(namespace)),
        accepted: Arc::new(FileAcceptedOverride::in_namespace(namespace)),
        audit: Arc::new(DurableCatalogAudit::in_namespace(namespace)),
        layer: nessa_eval_control::catalog_agents().map_or_else(
            || Arc::new(NoLayer) as Arc<dyn OverrideFile>,
            |path| Arc::new(FileOverride::at(path)),
        ),
        enablements: Arc::new(FileEnablements::in_namespace(namespace)),
    })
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
        match tokio::task::spawn_blocking(move || stamps.stamp(provider, &model)).await {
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
