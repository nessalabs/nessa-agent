use nessa_catalog::application::CatalogSnapshot;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_types::agents::AgentId;
use serde_json::json;
use std::{io::Write, path::Path};

pub(super) const DIRECTORY: &str = "model-offer";

pub(super) fn not_offered(snapshot: &CatalogSnapshot, agent: AgentId, model: &str) -> bool {
    let provider = super::agent::catalog_provider(agent, snapshot);
    !snapshot.offered(provider, model)
}

pub(super) fn record_refusal(
    directory: &Path,
    snapshot: &CatalogSnapshot,
    agent: AgentId,
    model: &str,
    initiator: Option<&ActionContext>,
    observed_at_ms: u64,
) -> std::io::Result<()> {
    let id = uuid::Uuid::new_v4().to_string();
    let value = json!({
        "recordId": id,
        "kind": "model_not_offered_by_provider",
        "target": {
            "agent": agent.name(),
            "provider": super::agent::catalog_provider(agent, snapshot),
            "model": model,
        },
        "catalog": {
            "snapshotId": snapshot.id().get(),
            "revision": snapshot.revision().get(),
        },
        "initiator": initiator.map(|actor| json!({
            "principalId": actor.principal_id(),
            "surfaceId": actor.surface_id(),
            "requestId": actor.request_id(),
        })),
        "outcome": "refused",
        "observedAtMs": observed_at_ms,
    });
    create_directory(directory)?;
    let mut file = PrivateTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file_mut(), &value)?;
    file.as_file_mut().write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist(&directory.join(format!("{id}.json")))?;
    sync_directory(directory)
}
