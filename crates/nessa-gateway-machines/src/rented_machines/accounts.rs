use async_trait::async_trait;
use nessa_compute::domain::ComputeCloud as Cloud;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::NoParams;
use nessa_protocol::product::generated::{
    ComputeAccounts as Accounts, ComputeConnectParams, ComputeDisconnectParams,
};
use nessa_protocol::product::methods::{
    ComputeAccounts, ComputeAccountsError, ComputeConnect, ComputeConnectError, ComputeDisconnect,
    ComputeDisconnectError,
};

use crate::compute::application::{DeskError, OfferedKey};
use crate::refusing::already_changed;

use super::params::{cloud_of, token, Odd};
use super::told::wire_account;
use super::RentedMachinesArea;

impl RentedMachinesArea {
    async fn accounts(&self) -> Result<Accounts, DeskError> {
        let accounts = self.desk.accounts().await?;
        Ok(Accounts {
            accounts: accounts.into_iter().map(wire_account).collect(),
            complete: true,
        })
    }
}

#[async_trait]
impl Handle<ComputeAccounts> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<Accounts, Refused<ComputeAccountsError>> {
        Ok(self.accounts().await?)
    }
}

#[async_trait]
impl Handle<ComputeConnect> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeConnectParams,
    ) -> Result<Accounts, Refused<ComputeConnectError>> {
        let offered = OfferedKey {
            id: params.key_id.map(token).transpose()?,
            key: token(params.key)?,
        };
        let cloud = cloud_of(params.cloud);
        if offered.id.is_some() != (cloud == Cloud::Modal) {
            return Err(Odd.into());
        }
        let by = caller.principal().as_str();
        let connected = self.desk.connect(cloud, offered, by).await;
        connected.map_err(|error| match error {
            DeskError::VaultLocked | DeskError::StorageUnavailable => already_changed(error.into()),
            error => error.into(),
        })?;
        let now = self.accounts().await;
        now.map_err(|error| already_changed(error.into()))
    }
}

#[async_trait]
impl Handle<ComputeDisconnect> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeDisconnectParams,
    ) -> Result<Accounts, Refused<ComputeDisconnectError>> {
        let leave_machines = params.leave_machines.unwrap_or(false);
        let by = caller.principal().as_str();
        let left = self
            .desk
            .disconnect(cloud_of(params.cloud), leave_machines, by)
            .await;
        left.map_err(|error| match error {
            DeskError::VaultLocked | DeskError::StorageUnavailable => already_changed(error.into()),
            error => error.into(),
        })?;
        let now = self.accounts().await;
        now.map_err(|error| already_changed(error.into()))
    }
}
