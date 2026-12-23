use crate::product::{socket::admit_now, state::ProductRouteState};
use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_follows::{Access, NotRead, Refusal};
use nessa_product_values::{ErrorCode, SharedRefusal};
use tokio::sync::SemaphorePermit;

pub(super) struct SessionAccess {
    pub state: ProductRouteState,
    pub session: AuthenticatedSession,
    pub method: &'static str,
}

#[async_trait]
impl Access for SessionAccess {
    type Caller = AuthenticatedSession;

    async fn admit(&self) -> Result<AuthenticatedSession, NotRead> {
        let _turn = request_turn(&self.state).await?;
        admit_now(&self.state, &self.session, self.method)
            .await
            .map_err(not_admitted)
    }
}

pub(super) async fn request_turn(
    state: &ProductRouteState,
) -> Result<SemaphorePermit<'_>, NotRead> {
    let requests = state.admission.requests().acquire().await;
    requests.map_err(|_| NotRead::Again(Some(SharedRefusal::Busy.into())))
}

fn not_admitted(code: &'static str) -> NotRead {
    let refusal = Refusal {
        code,
        details: None,
    };
    if code == SharedRefusal::Unavailable.code() {
        NotRead::Again(Some(refusal))
    } else {
        NotRead::Refused(refusal)
    }
}
