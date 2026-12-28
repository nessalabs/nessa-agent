use super::asker::Asker;
use crate::product::state::ProductRouteState;
use async_trait::async_trait;
use nessa_gateway_follows::{Access, Followed, NotRead, Place, Read, Woken};
use nessa_gateway_frame::{FollowCaller, FollowGuard, FollowSource};
use nessa_product_values::SharedRefusal;
use serde_json::Value;
use std::time::Duration;
use tokio::sync::SemaphorePermit;

pub(super) struct AreaFollowAccess {
    pub state: ProductRouteState,
    pub asker: Asker,
    pub method: &'static str,
    pub check: Option<FollowGuard>,
}

#[async_trait]
impl Access for AreaFollowAccess {
    type Caller = FollowCaller;

    async fn admit(&self) -> Result<FollowCaller, NotRead> {
        let _turn = request_turn(&self.state).await?;
        let session = self.asker.admit(&self.state, self.method).await?;
        match &self.check {
            Some(check) => check.admit(session).await,
            None => Ok(FollowCaller::unguarded(session)),
        }
    }
}

pub(in crate::product) struct MeteredFollowSource {
    pub(in crate::product) state: ProductRouteState,
    pub(in crate::product) source: FollowSource,
}

#[async_trait]
impl Followed for MeteredFollowSource {
    type Caller = FollowCaller;
    type Change = Value;

    async fn changed(&mut self) -> Woken {
        self.source.changed().await
    }

    async fn read(
        &mut self,
        caller: &FollowCaller,
        after: Option<&Place>,
    ) -> Result<Read<Value>, NotRead> {
        let _turn = request_turn(&self.state).await?;
        self.source.read(caller, after).await
    }

    fn gathers(&self) -> Duration {
        self.source.gathers()
    }
}

pub(super) async fn request_turn(
    state: &ProductRouteState,
) -> Result<SemaphorePermit<'_>, NotRead> {
    let requests = state.admission.requests().acquire().await;
    requests.map_err(|_| NotRead::Again(Some(SharedRefusal::Busy.into())))
}

pub(super) use nessa_gateway_frame::not_admitted;
