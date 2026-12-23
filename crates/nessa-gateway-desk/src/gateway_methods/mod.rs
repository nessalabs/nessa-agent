mod auto_continue;
mod work;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_desk::methods::{
    ServerActivity, ServerDrain, ServerHealth, ServerReach, ServerReopen,
};
use nessa_contract_desk::methods::{
    ServerActivityError, ServerDrainError, ServerHealthError, ServerReachError, ServerReopenError,
};
use nessa_contract_desk::shapes::{ServerActivityResult, ServerDrainResult, ServerReachResult};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::NoParams;
use nessa_protocol::protocol::{HealthResult, RuntimeStatus, WebhookStatus};
use serde_json::Value;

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
            .on::<ServerHealth, _>(self)
            .on::<ServerReach, _>(self)
            .on::<ServerActivity, _>(self)
            .on::<ServerDrain, _>(self)
            .on::<ServerReopen, _>(self)
    }

    async fn activity(&self) -> ServerActivityResult {
        let open = self.work.open().await;
        ServerActivityResult {
            busy: open.busy(),
            running_conversations: open.chats.running as u64,
            background_commands: open.chats.commands as u64,
            app_calls: open.chats.app_calls as u64,
            open_terminals: open.terminals as u64,
        }
    }
}

#[async_trait]
impl Handle<ServerHealth> for GatewayArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Value, Refused<ServerHealthError>> {
        let health = HealthResult {
            ok: true,
            runtime_status: RuntimeStatus::Ready,
            uptime_ms: i64::try_from(self.about.up_for_ms()).unwrap_or(i64::MAX),
            webhook: self.about.webhooks(),
        };
        Ok(serde_json::to_value(health).expect("health is plain JSON"))
    }
}

#[async_trait]
impl Handle<ServerReach> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<ServerReachResult, Refused<ServerReachError>> {
        Ok(ServerReachResult {
            tunnel: self.about.tunnel(),
            relay: self.about.relay(),
        })
    }
}

#[async_trait]
impl Handle<ServerActivity> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<ServerActivityResult, Refused<ServerActivityError>> {
        Ok(self.activity().await)
    }
}

#[async_trait]
impl Handle<ServerDrain> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<ServerDrainResult, Refused<ServerDrainError>> {
        Ok(ServerDrainResult {
            drained: self.work.close_if_idle().await,
            activity: self.activity().await,
        })
    }
}

#[async_trait]
impl Handle<ServerReopen> for GatewayArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<EmptyResult, Refused<ServerReopenError>> {
        self.work.reopen().await;
        Ok(EmptyResult {})
    }
}
