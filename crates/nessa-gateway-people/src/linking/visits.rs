use async_trait::async_trait;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{GuestDial, GuestHangUp, GuestKey};
use nessa_contract_people::methods::{GuestDialError, GuestHangUpError, GuestKeyError};
use nessa_contract_people::shapes::{
    GuestDialParams, GuestDialResult, GuestHangUpParams, GuestKeyResult,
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
impl Handle<GuestKey> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GuestKeyResult, Refused<GuestKeyError>> {
        let key = self.visits()?.key(caller.principal()).await?;
        Ok(GuestKeyResult {
            guest_key: key.hex(),
        })
    }
}

#[async_trait]
impl Handle<GuestDial> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GuestDialParams,
    ) -> Result<GuestDialResult, Refused<GuestDialError>> {
        let gateway = well_formed(DeviceKey::from_hex(&params.gateway_key))?;
        let visits = self.visits().map_err(not_dialed)?;
        let dialed = visits
            .dial(caller.principal(), gateway, params.statement)
            .await;
        Ok(GuestDialResult {
            path: dialed.map_err(not_dialed)?,
        })
    }
}

#[async_trait]
impl Handle<GuestHangUp> for LinkingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GuestHangUpParams,
    ) -> Result<EmptyResult, Refused<GuestHangUpError>> {
        let gateway = well_formed(DeviceKey::from_hex(&params.gateway_key))?;
        self.visits()?.hang_up(caller.principal(), &gateway).await?;
        Ok(EmptyResult {})
    }
}
