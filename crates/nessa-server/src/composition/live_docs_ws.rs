use super::leader::{Leader, SqlStoreSpec};
use super::stores::secrets::DeploymentSecrets;
use crate::core::RunError;
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway::product::{ProductRouteState, WhoseLibrary};
use nessa_gateway_cloud::live_docs::{
    resolve_tickets, BinaryDocTickets, BinaryLibraryDoor, BinaryWsAuth, TICKET_REDEMPTIONS_SCHEMA,
};
use nessa_product_values::SharedRefusal;
use nessa_secrets::{SecretRef, SecretScope};
use std::sync::Arc;
use zeroize::Zeroizing;

pub(crate) const LIVE_DOC_TICKETS: SqlStoreSpec = SqlStoreSpec {
    name: "livedoctickets",
    file: "live-doc-tickets.sqlite3",
    schema: TICKET_REDEMPTIONS_SCHEMA,
    opening: |p, e| RunError::Agent(format!("live-doc-tickets store at {}: {e}", p.display())),
};

struct BinaryLibrary(WhoseLibrary);

#[async_trait]
impl BinaryLibraryDoor for BinaryLibrary {
    async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal> {
        self.0.open(session).await
    }
}

pub(super) fn ws_auth(product: &ProductRouteState) -> BinaryWsAuth {
    BinaryWsAuth {
        verifier: product.verifier.clone(),
        access: product.access.clone(),
        policy: product.policy.clone(),
        clock: product.clock.clone(),
        audience: product.audience.clone(),
        gateway: product.gateway.clone(),
        library: Arc::new(BinaryLibrary(WhoseLibrary::new(product.clone()))),
        revisions: None,
        closing: Some(product.closing.subscribe()),
        recheck_interval: product.settings.current_state_interval(),
    }
}

pub(super) async fn tickets(
    leader: &Leader,
    secrets: Option<&DeploymentSecrets>,
) -> Result<Arc<BinaryDocTickets>, RunError> {
    let secrets = secrets.cloned();
    resolve_tickets(leader.sql(&LIVE_DOC_TICKETS).map(|o| o.store), move || {
        let Some(s) = secrets else { return Ok(None) };
        let at = SecretRef::new(SecretScope::Deployment, "live-docs-ticket-key")?;
        Ok(Some(Zeroizing::new(s.ensure_key(&at)?.expose().to_vec())))
    })
    .await
    .map_err(|e| RunError::Authentication(format!("live docs ticket key: {e}")))
}
