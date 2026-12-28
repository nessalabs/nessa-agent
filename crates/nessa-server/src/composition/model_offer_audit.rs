use nessa_catalog::application::CatalogSnapshot;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_sdk::permissions::ActionContext;
use nessa_session_view::domain::ConversationId;
use nessa_types::agents::AgentId;
use serde_json::json;
use std::{io::Write, path::Path};

pub(super) const DIRECTORY: &str = "model-offer";

#[derive(Clone, Default)]
pub(super) struct Requester {
    pub(super) initiator: Option<ActionContext>,
    pub(super) conversation: Option<ConversationId>,
    pub(super) payer: Option<PayingKey>,
}

#[derive(Clone)]
pub(super) struct PayingKey {
    pub(super) organization: String,
    pub(super) group: String,
}

#[cfg(unix)]
impl Requester {
    pub(super) fn of(brief: &crate::conversation::application::AgentBrief) -> Self {
        Self {
            initiator: brief.initiator.clone(),
            conversation: brief.conversation.clone(),
            payer: None,
        }
    }
}

#[cfg(unix)]
pub(super) fn not_offered(snapshot: &CatalogSnapshot, agent: AgentId, model: &str) -> bool {
    let provider = super::agent::catalog_provider(agent, snapshot);
    !snapshot.offered(provider, model)
}

pub(super) fn record_refusal(
    directory: &Path,
    snapshot: &CatalogSnapshot,
    agent: AgentId,
    model: &str,
    requester: &Requester,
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
            "conversationId": requester.conversation.as_ref().map(ToString::to_string),
        },
        "payer": requester.payer.as_ref().map(|payer| json!({
            "organizationId": payer.organization,
            "groupId": payer.group,
        })),
        "catalog": {
            "snapshotId": snapshot.id().get(),
            "revision": snapshot.revision().get(),
        },
        "initiator": requester.initiator.as_ref().map(|actor| json!({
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
