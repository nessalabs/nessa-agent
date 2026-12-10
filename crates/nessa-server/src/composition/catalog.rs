use crate::core::RunError;
use nessa_agent_launch::protocol::TurnPrices;
use nessa_catalog::application::{CatalogPorts, CatalogService};
use nessa_catalog::infrastructure::{
    CompiledBaseline, DurableCatalogAudit, FileAcceptedOverride, FileOverride,
};
use nessa_gateway::conversation::application::{PricesUnwritten, TurnPriceStamp};
use std::path::Path;
use std::sync::Arc;

pub(super) fn start(auth_directory: &Path) -> Result<Arc<CatalogService>, RunError> {
    let namespace = auth_directory
        .parent()
        .ok_or_else(|| RunError::Agent("invalid data directory".into()))?;
    nessa_local_storage::create_private_directory_tree_beneath(namespace, Path::new("catalog"))
        .map_err(|error| RunError::Agent(format!("catalog directory: {error}")))?;
    let inputs = CompiledBaseline::load().map_err(|error| RunError::Agent(error.to_string()))?;
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(inputs),
        file: Arc::new(FileOverride::in_namespace(namespace)),
        accepted: Arc::new(FileAcceptedOverride::in_namespace(namespace)),
        audit: Arc::new(DurableCatalogAudit::in_namespace(namespace)),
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
    async fn stamp(&self) -> Result<TurnPrices, PricesUnwritten> {
        let stamps = Arc::clone(&self.0);
        match tokio::task::spawn_blocking(move || stamps.stamp()).await {
            Ok(Ok(prices)) => Ok(prices),
            Ok(Err(problem)) => {
                tracing::warn!(%problem, "the catalog's price table could not be written for a turn");
                Err(PricesUnwritten)
            }
            Err(_) => Err(PricesUnwritten),
        }
    }
}
