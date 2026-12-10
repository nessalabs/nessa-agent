use crate::core::RunError;
use nessa_catalog::application::{CatalogPorts, CatalogService};
use nessa_catalog::infrastructure::{
    CompiledBaseline, DurableCatalogAudit, FileAcceptedOverride, FileOverride,
};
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
