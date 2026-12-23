use async_trait::async_trait;
use nessa_contract_machines::methods::{Agent37Disconnect, Agent37Save, Agent37Status};
use nessa_contract_machines::methods::{
    Agent37DisconnectError, Agent37SaveError, Agent37StatusError,
};
use nessa_contract_machines::shapes::{Agent37SaveParams, Agent37Status as Status};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::NoParams;
use zeroize::Zeroizing;

use super::CloudAccountsArea;
use crate::refusing::already_changed;
use crate::workspaces::domain::{Cloud, CloudConnection, Failure};

impl CloudAccountsArea {
    async fn agent37(&self) -> Result<Status, Failure> {
        let bare = |state: &str| Status {
            state: state.to_owned(),
            template: None,
        };
        let settings = self.workspaces.settings(Cloud::Agent37);
        let settings = settings.ok_or(Failure::WorkerUnavailable)?;
        match settings.read().await {
            Ok(CloudConnection::Agent37(saved)) => Ok(Status {
                template: Some(saved.template),
                ..bare("connected")
            }),
            Ok(CloudConnection::Boat(_)) => Err(Failure::Storage),
            Err(Failure::Locked) => Ok(bare("locked")),
            Err(Failure::NotConfigured) => Ok(bare("disconnected")),
            Err(failure) => Err(failure),
        }
    }
}

#[async_trait]
impl Handle<Agent37Status> for CloudAccountsArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Status, Refused<Agent37StatusError>> {
        Ok(self.agent37().await?)
    }
}

#[async_trait]
impl Handle<Agent37Save> for CloudAccountsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: Agent37SaveParams,
    ) -> Result<Status, Refused<Agent37SaveError>> {
        let key = Zeroizing::new(params.key);
        self.workspaces.save_agent37_key(key).await?;
        let now = self.agent37().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}

#[async_trait]
impl Handle<Agent37Disconnect> for CloudAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<Status, Refused<Agent37DisconnectError>> {
        let by = caller.principal().as_str();
        self.workspaces.disconnect(Cloud::Agent37, by).await?;
        let now = self.agent37().await;
        now.map_err(|failure| already_changed(failure.into()))
    }
}
