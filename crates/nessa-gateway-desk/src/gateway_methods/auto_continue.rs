use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::GatewaySetAutoContinue;
use nessa_contract_desk::methods::GatewaySetAutoContinueError;
use nessa_contract_desk::shapes::{GatewaySetAutoContinueParams, GatewaySetAutoContinueResult};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSet {
    NoChatsHere,
    NotAllowed,
    Unreadable,
    RequestReused,
    NobodyAnswered,
    Unsure,
}

#[async_trait]
pub trait AutoContinue: Send + Sync {
    async fn set(&self, caller: &Caller, request_id: &str, on: bool) -> Result<bool, NotSet>;
}

pub struct AutoContinueArea(Arc<dyn AutoContinue>);

impl AutoContinueArea {
    pub fn new(auto_continue: Arc<dyn AutoContinue>) -> Arc<Self> {
        Arc::new(Self(auto_continue))
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new().on::<GatewaySetAutoContinue, _>(self)
    }
}

#[async_trait]
impl Handle<GatewaySetAutoContinue> for AutoContinueArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GatewaySetAutoContinueParams,
    ) -> Result<GatewaySetAutoContinueResult, Refused<GatewaySetAutoContinueError>> {
        let enabled = self
            .0
            .set(caller, &params.request_id, params.enabled)
            .await
            .map_err(|why| match why {
                NotSet::NoChatsHere => Refused::Shared(SharedRefusal::NotSupported),
                NotSet::NotAllowed => Refused::Shared(SharedRefusal::NotAllowed),
                NotSet::Unreadable => Refused::Shared(SharedRefusal::InvalidRequest),
                NotSet::RequestReused => Refused::Shared(SharedRefusal::RequestReused),
                NotSet::NobodyAnswered => Refused::Shared(SharedRefusal::Unavailable),
                NotSet::Unsure => Refused::UnknownShared(SharedRefusal::Unavailable),
            })?;
        Ok(GatewaySetAutoContinueResult {
            request_id: params.request_id,
            enabled,
        })
    }
}
