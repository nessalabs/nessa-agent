use async_trait::async_trait;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{GuestsDial, GuestsGetKey, GuestsHangUp};
use nessa_contract_people::methods::{GuestsDialError, GuestsGetKeyError, GuestsHangUpError};
use nessa_contract_people::shapes::{
    GuestsDialParams, GuestsDialResult, GuestsGetKeyResult, GuestsHangUpParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::NoParams;

use super::refusals::not_dialed;
use super::{well_formed, GuestVisits, LinkingArea, VisitRefusal};

impl LinkingArea {
    fn visits(&self) -> Result<&dyn GuestVisits, VisitRefusal> {
        self.visits.as_deref().ok_or(VisitRefusal::Unavailable)
    }
}

#[async_trait]
impl Handle<GuestsGetKey> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GuestsGetKeyResult, Refused<GuestsGetKeyError>> {
        let key = self.visits()?.key(caller.principal()).await?;
        Ok(GuestsGetKeyResult {
            guest_key: key.hex(),
        })
    }
}

#[async_trait]
impl Handle<GuestsDial> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GuestsDialParams,
    ) -> Result<GuestsDialResult, Refused<GuestsDialError>> {
        let gateway = well_formed(DeviceKey::from_hex(&params.gateway_key))?;
        let visits = self.visits().map_err(not_dialed)?;
        let dialed = visits
            .dial(caller.principal(), gateway, params.statement)
            .await;
        Ok(GuestsDialResult {
            path: dialed.map_err(not_dialed)?,
        })
    }
}

#[async_trait]
impl Handle<GuestsHangUp> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GuestsHangUpParams,
    ) -> Result<EmptyResult, Refused<GuestsHangUpError>> {
        let gateway = well_formed(DeviceKey::from_hex(&params.gateway_key))?;
        self.visits()?.hang_up(caller.principal(), &gateway).await?;
        Ok(EmptyResult {})
    }
}
