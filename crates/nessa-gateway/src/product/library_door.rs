use nessa_auth::application::session::AuthenticatedSession;
use nessa_product_values::{ErrorCode, SharedRefusal};

use super::{read_access::library_reader, state::ProductRouteState};

pub struct WhoseLibrary(ProductRouteState);

impl WhoseLibrary {
    pub fn new(state: ProductRouteState) -> Self {
        Self(state)
    }

    pub async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal> {
        library_reader(&self.0, session).await.map_err(shared)
    }
}

fn shared(code: &str) -> SharedRefusal {
    [SharedRefusal::NotAllowed, SharedRefusal::NotSignedIn]
        .into_iter()
        .find(|refusal| refusal.code() == code)
        .unwrap_or(SharedRefusal::Unavailable)
}

#[cfg(test)]
#[path = "../../tests/product/library_door.rs"]
pub(super) mod tests;
