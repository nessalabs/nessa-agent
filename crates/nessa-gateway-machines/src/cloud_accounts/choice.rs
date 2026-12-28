use async_trait::async_trait;
use nessa_contract_machines::methods::{BoxesGetProvider, BoxesSetProvider};
use nessa_contract_machines::methods::{BoxesGetProviderError, BoxesSetProviderError};
use nessa_contract_machines::shapes::{BoxesSetProviderParams, Cloud as WireCloud, CloudChoice};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::NoParams;

use super::CloudAccountsArea;
use crate::refusing::already_changed;
use crate::workspaces::domain::Cloud;

fn chosen(cloud: Cloud) -> CloudChoice {
    CloudChoice {
        cloud: match cloud {
            Cloud::Boat => WireCloud::Boat,
            Cloud::Agent37 => WireCloud::Agent37,
        },
    }
}

#[async_trait]
impl Handle<BoxesGetProvider> for CloudAccountsArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<CloudChoice, Refused<BoxesGetProviderError>> {
        Ok(chosen(self.workspaces.cloud().await?))
    }
}

#[async_trait]
impl Handle<BoxesSetProvider> for CloudAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BoxesSetProviderParams,
    ) -> Result<CloudChoice, Refused<BoxesSetProviderError>> {
        let cloud = match params.cloud {
            WireCloud::Boat => Cloud::Boat,
            WireCloud::Agent37 => Cloud::Agent37,
        };
        let by = caller.principal().as_str();
        let done = self.workspaces.choose(cloud, by).await;
        done.map_err(|failure| match (cloud, failure.into()) {
            (
                Cloud::Boat,
                not_connected @ Refused::Because(BoxesSetProviderError::BoxProviderNotConnected),
            ) => already_changed(not_connected),
            (_, refused) => refused,
        })?;
        let now = self.workspaces.cloud().await;
        now.map(chosen)
            .map_err(|failure| already_changed(failure.into()))
    }
}
