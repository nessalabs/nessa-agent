mod auto_continue;
mod work;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::{
    GatewayDrain, GatewayGetActivity, GatewayGetHealth, GatewayGetReach, GatewayReopen,
};
use nessa_contract_desk::methods::{
    GatewayDrainError, GatewayGetActivityError, GatewayGetHealthError, GatewayGetReachError,
    GatewayReopenError,
};
use nessa_contract_desk::shapes::{
    GatewayDrainResult, GatewayGetActivityResult, GatewayGetReachResult, GatewayRuntimeStatus,
    ServerHealthResult, WebhookStatus,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::NoParams;

use crate::terminal::TerminalHub;
pub use auto_continue::{AutoContinue, AutoContinueArea, NotSet};
use work::GatewayWork;
pub use work::{ChatWork, RunningChats};

pub trait AboutThisGateway: Send + Sync {
    fn up_for_ms(&self) -> u64;
    fn webhooks(&self) -> Option<WebhookStatus>;
    fn tunnel(&self) -> Option<String>;
    fn relay(&self) -> Option<String>;
}

pub struct GatewayArea {
    about: Arc<dyn AboutThisGateway>,
    work: GatewayWork,
}

impl GatewayArea {
    pub fn new(
        about: Arc<dyn AboutThisGateway>,
        chats: Arc<dyn RunningChats>,
        terminals: Arc<TerminalHub>,
    ) -> Arc<Self> {
        Arc::new(Self {
            about,
            work: GatewayWork::new(chats, terminals),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<GatewayGetHealth, _>(self)
            .on::<GatewayGetReach, _>(self)
            .on::<GatewayGetActivity, _>(self)
            .on::<GatewayDrain, _>(self)
            .on::<GatewayReopen, _>(self)
    }

    async fn activity(&self) -> GatewayGetActivityResult {
        let open = self.work.open().await;
        GatewayGetActivityResult {
            busy: open.busy(),
            running_sessions: open.chats.running as u64,
            background_commands: open.chats.commands as u64,
            app_calls: open.chats.app_calls as u64,
            open_terminals: open.terminals as u64,
        }
    }
}

#[async_trait]
impl Handle<GatewayGetHealth> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<ServerHealthResult, Refused<GatewayGetHealthError>> {
        Ok(ServerHealthResult {
            ok: true,
            runtime_status: GatewayRuntimeStatus::Ready,
            uptime_ms: self.about.up_for_ms(),
            webhook: self.about.webhooks(),
        })
    }
}

#[async_trait]
impl Handle<GatewayGetReach> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayGetReachResult, Refused<GatewayGetReachError>> {
        Ok(GatewayGetReachResult {
            tunnel: self.about.tunnel(),
            relay: self.about.relay(),
        })
    }
}

#[async_trait]
impl Handle<GatewayGetActivity> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayGetActivityResult, Refused<GatewayGetActivityError>> {
        Ok(self.activity().await)
    }
}

#[async_trait]
impl Handle<GatewayDrain> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GatewayDrainResult, Refused<GatewayDrainError>> {
        Ok(GatewayDrainResult {
            drained: self.work.close_if_idle().await,
            activity: self.activity().await,
        })
    }
}

#[async_trait]
impl Handle<GatewayReopen> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<EmptyResult, Refused<GatewayReopenError>> {
        self.work.reopen().await;
        Ok(EmptyResult {})
    }
}
