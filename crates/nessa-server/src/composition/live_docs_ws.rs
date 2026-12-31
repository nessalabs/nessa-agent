use async_trait::async_trait;
use nessa_auth::application::credential_admin::AuthRevisionSource;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway::product::{ProductRouteState, WhoseLibrary};
use nessa_gateway_cloud::live_docs::{BinaryLibraryDoor, BinaryWsAuth};
use nessa_product_values::SharedRefusal;
use std::sync::Arc;

struct BinaryLibrary(WhoseLibrary);

#[async_trait]
impl BinaryLibraryDoor for BinaryLibrary {
    async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal> {
        self.0.open(session).await
    }
}

pub(super) fn ws_auth(
    product: &ProductRouteState,
    revisions: Arc<dyn AuthRevisionSource>,
) -> BinaryWsAuth {
    BinaryWsAuth {
        verifier: product.verifier.clone(),
        access: product.access.clone(),
        policy: product.policy.clone(),
        clock: product.clock.clone(),
        audience: product.audience.clone(),
        gateway: product.gateway.clone(),
        library: Arc::new(BinaryLibrary(WhoseLibrary::new(product.clone()))),
        revisions: Some(revisions),
        closing: Some(product.closing.subscribe()),
        recheck_interval: product.settings.current_state_interval(),
    }
}
